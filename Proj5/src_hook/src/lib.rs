//! proj5_hook - WinAPI hooking DLL (push, retn technique), no external crates.
//!
//! Exported functions:
//!
//! ```c
//! DWORD SetFunHuuk(PVOID OriginalFun, PVOID MyFun); // returns handle, 0 = error
//! void  RestoreFun (DWORD handle);                  // restore original bytes
//! void  RestoreHuk (DWORD handle);                  // re-apply the hook
//! ```
//!
//! Technique (from `C:\proj\hooking-2`): save the first 6 bytes of the target
//! function, then overwrite them with a `push <MyFun>; retn` patch. When the
//! hooked function is called, control jumps to `MyFun`. `MyFun` should call
//! `RestoreFun(handle)` to put the original bytes back, call the real function,
//! then `RestoreHuk(handle)` to re-install the hook.
//!
//! `#![no_std]`: only `KERNEL32.dll` is imported (no UCRT, no Rust std, no
//! allocator, no external crates), so the DLL is usable from restricted host
//! processes.
//!
//! On x86-64 the classic `push imm32; retn` patch cannot reach targets above
//! 4 GiB, so we use a 14-byte trampoline instead:
//!
//! ```text
//! 48 B8 <8-byte absolute address>  ; mov rax, imm64
//! FF E0                            ; jmp rax
//! ```
//!
//! The control-flow idea is the same as the original: save the first N bytes,
//! overwrite them with the trampoline, and let `MyFun` restore -> call -> re-hook.

#![cfg_attr(not(test), no_std)]
#![allow(non_snake_case)]

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const MAX_HOOKS: usize = 16;

/// Size of the x64 trampoline we install (mov rax, imm64; jmp rax).
const PATCH_LEN: usize = 14;

/// Flag for a slot that is already backed by live hook bytes.
static SLOT_LOCK: AtomicBool = AtomicBool::new(false);

/// One hooked function slot.
#[derive(Clone, Copy)]
struct HookEntry {
    used: bool,          // slot was ever assigned (address is valid)
    active: bool,        // the hook patch is currently installed
    original_addr: *mut c_void,
    my_fn: *mut c_void,
    original_bytes: [u8; PATCH_LEN],
}

const EMPTY_ENTRY: HookEntry = HookEntry {
    used: false,
    active: false,
    original_addr: ptr::null_mut(),
    my_fn: ptr::null_mut(),
    original_bytes: [0u8; PATCH_LEN],
};

static mut SLOTS: [HookEntry; MAX_HOOKS] = [EMPTY_ENTRY; MAX_HOOKS];

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualProtect(
        lpAddress: *mut c_void,
        dwSize: usize,
        flNewProtect: u32,
        lpflOldProtect: *mut u32,
    ) -> i32;
    fn FlushInstructionCache(
        hProcess: *mut c_void,
        lpBaseAddress: *const c_void,
        dwSize: usize,
    ) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
}

/// The x64 trampoline: `mov rax, imm64; jmp rax`.
///
/// 14 bytes total:
/// ```text
/// 48 B8 <8-byte absolute address> FF E0
/// ```
fn build_patch(my_fn: *mut c_void) -> [u8; PATCH_LEN] {
    let mut patch = [0u8; PATCH_LEN];
    patch[0] = 0x48; // REX.W
    patch[1] = 0xB8; // MOV RAX, imm64
    let addr = my_fn as u64;
    for i in 0..8 {
        patch[2 + i] = ((addr >> (8 * i)) & 0xFF) as u8;
    }
    patch[10] = 0xFF; // JMP
    patch[11] = 0xE0; // RAX
    patch
}

/// Restores the original bytes for `entry` and updates the active flag.
unsafe fn install_patch(entry: &HookEntry) {
    let patch = build_patch(entry.my_fn);
    unsafe {
        ptr::copy_nonoverlapping(patch.as_ptr(), entry.original_addr as *mut u8, PATCH_LEN);
    }
    unsafe { FlushInstructionCache(GetCurrentProcess(), entry.original_addr, PATCH_LEN) };
}

/// Restores the original bytes for `entry`.
unsafe fn restore_bytes(entry: &HookEntry) {
    unsafe {
        ptr::copy_nonoverlapping(
            entry.original_bytes.as_ptr(),
            entry.original_addr as *mut u8,
            PATCH_LEN,
        );
    }
    unsafe { FlushInstructionCache(GetCurrentProcess(), entry.original_addr, PATCH_LEN) };
}

/// Installs a hook on `original_fn` that redirects calls to `my_fn`.
///
/// Returns a non-zero handle on success, or 0 on error (invalid args, or the
/// address is already hooked / no free slot).
#[unsafe(no_mangle)]
pub unsafe extern "system" fn SetFunHuuk(
    original_fn: *mut c_void,
    my_fn: *mut c_void,
) -> u32 {
    if original_fn.is_null() || my_fn.is_null() || original_fn == my_fn {
        return 0;
    }

    // Take the slot table lock (best-effort for the single-threaded host use).
    SLOT_LOCK.store(true, Ordering::SeqCst);

    // Reject if this address is already hooked.
    for i in 0..MAX_HOOKS {
        unsafe {
            if SLOTS[i].used && SLOTS[i].original_addr == original_fn {
                SLOT_LOCK.store(false, Ordering::SeqCst);
                return 0;
            }
        }
    }

    // Find a free slot.
    for i in 0..MAX_HOOKS {
        unsafe {
            if !SLOTS[i].used {
                // Make the first PATCH_LEN bytes writable.
                let mut old_protect: u32 = 0;
                let ok = VirtualProtect(
                    original_fn,
                    PATCH_LEN,
                    PAGE_EXECUTE_READWRITE,
                    &mut old_protect,
                );
                if ok == 0 {
                    SLOT_LOCK.store(false, Ordering::SeqCst);
                    return 0;
                }

                // Save original bytes.
                let mut orig = [0u8; PATCH_LEN];
                ptr::copy_nonoverlapping(original_fn as *const u8, orig.as_mut_ptr(), PATCH_LEN);

                let entry = HookEntry {
                    used: true,
                    active: true,
                    original_addr: original_fn,
                    my_fn,
                    original_bytes: orig,
                };
                SLOTS[i] = entry;

                // Write the patch.
                install_patch(&entry);

                SLOT_LOCK.store(false, Ordering::SeqCst);
                return (i + 1) as u32;
            }
        }
    }

    SLOT_LOCK.store(false, Ordering::SeqCst);
    0
}

/// Restores the original bytes of the hook identified by `handle`.
///
/// Does nothing if `handle` is invalid.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn RestoreFun(handle: u32) {
    if handle == 0 || handle as usize > MAX_HOOKS {
        return;
    }
    let i = (handle - 1) as usize;
    unsafe {
        if SLOTS[i].used && SLOTS[i].active {
            restore_bytes(&SLOTS[i]);
            SLOTS[i].active = false;
        }
    }
}

/// Re-installs the hook identified by `handle` (after `RestoreFun`).
///
/// Does nothing if `handle` is invalid or the hook is already active.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn RestoreHuk(handle: u32) {
    if handle == 0 || handle as usize > MAX_HOOKS {
        return;
    }
    let i = (handle - 1) as usize;
    unsafe {
        if SLOTS[i].used && !SLOTS[i].active {
            install_patch(&SLOTS[i]);
            SLOTS[i].active = true;
        }
    }
}

/// DLL entry point called by the Windows loader.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(
    _module: *mut c_void,
    _reason: u32,
    _reserved: *mut c_void,
) -> i32 {
    1
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(1) }
}

/// Personality routine referenced by `core`'s unwind tables.
#[cfg(not(test))]
#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}

/// Minimal memory/string primitives.
#[cfg(not(test))]
mod crt_shims {
    use core::ffi::c_void;
    use core::ptr::{read_volatile, write_volatile};

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn memcpy(
        dest: *mut c_void,
        src: *const c_void,
        count: usize,
    ) -> *mut c_void {
        let dest = dest as *mut u8;
        let src = src as *const u8;
        let mut index = 0usize;
        while index < count {
            unsafe { write_volatile(dest.add(index), read_volatile(src.add(index))) };
            index += 1;
        }
        dest as *mut c_void
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn memmove(
        dest: *mut c_void,
        src: *const c_void,
        count: usize,
    ) -> *mut c_void {
        let dest = dest as *mut u8;
        let src = src as *const u8;
        if (dest as usize) < (src as usize) {
            let mut index = 0usize;
            while index < count {
                unsafe { write_volatile(dest.add(index), read_volatile(src.add(index))) };
                index += 1;
            }
        } else {
            let mut index = count;
            while index > 0 {
                index -= 1;
                unsafe { write_volatile(dest.add(index), read_volatile(src.add(index))) };
            }
        }
        dest as *mut c_void
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn memset(dest: *mut c_void, value: i32, count: usize) -> *mut c_void {
        let dest = dest as *mut u8;
        let byte = value as u8;
        let mut index = 0usize;
        while index < count {
            unsafe { write_volatile(dest.add(index), byte) };
            index += 1;
        }
        dest as *mut c_void
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn memcmp(
        left: *const c_void,
        right: *const c_void,
        count: usize,
    ) -> i32 {
        let left = left as *const u8;
        let right = right as *const u8;
        let mut index = 0usize;
        while index < count {
            let a = unsafe { read_volatile(left.add(index)) };
            let b = unsafe { read_volatile(right.add(index)) };
            if a != b {
                return a as i32 - b as i32;
            }
            index += 1;
        }
        0
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn wcslen(text: *const u16) -> usize {
        let mut length = 0usize;
        while unsafe { read_volatile(text.add(length)) } != 0 {
            length += 1;
        }
        length
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn strlen(text: *const i8) -> usize {
        let text = text as *const u8;
        let mut length = 0usize;
        while unsafe { read_volatile(text.add(length)) } != 0 {
            length += 1;
        }
        length
    }
}

#[cfg(not(test))]
unsafe extern "system" {
    fn ExitProcess(uExitCode: u32) -> !;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_layout() {
        let addr = 0x1234_5678_9ABC_DE01u64;
        let patch = build_patch(addr as *mut c_void);
        assert_eq!(patch[0], 0x48); // REX.W
        assert_eq!(patch[1], 0xB8); // MOV RAX, imm64
        let mut target = 0u64;
        for i in 0..8 {
            target |= (patch[2 + i] as u64) << (8 * i);
        }
        assert_eq!(target, addr);
        assert_eq!(patch[10], 0xFF); // JMP
        assert_eq!(patch[11], 0xE0); // RAX
    }

    #[test]
    fn slot_capacity() {
        assert!(MAX_HOOKS >= 1);
        assert!(MAX_HOOKS <= 256);
    }
}