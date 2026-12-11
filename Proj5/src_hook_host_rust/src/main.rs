//! src_hook_host_rust - minimal no_std host that uses proj5_hook.dll to hook
//! WinExec. no_std, no external crates, only kernel32.dll imports.
//!
//! Flow: resolve WinExec -> SetFunHuuk(WinExec, MyWinExec). When the hooked
//! function is called, MyWinExec runs: RestoreFun, call the original, and
//! RestoreHuk (re-install).

#![no_std]
#![no_main]
#![allow(non_snake_case)]

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

// ---------------------------------------------------------------------------
// Function pointer types for the exports of proj5_hook.dll
// ---------------------------------------------------------------------------
type WinExecFn = unsafe extern "system" fn(lp: *const u8, show: u32) -> u32;
type GetInterfaceSetHook = unsafe extern "system" fn(*mut c_void, *mut c_void) -> u32;
type RestoreFn = unsafe extern "system" fn(u32);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(hmod: *mut c_void, lpProcName: *const u8) -> *mut c_void;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetModuleFileNameW(h: *mut c_void, buf: *mut u16, size: u32) -> u32;
    fn ExitProcess(code: u32) -> !;
}

// ---------------------------------------------------------------------------
// Resolved hook API and the WinExec that we replace
// ---------------------------------------------------------------------------
static ORIGINAL: AtomicBool = AtomicBool::new(false);
static mut G_HANDLE: u32 = 0;
static mut G_FN_WINEXEC: Option<WinExecFn> = None;
static mut G_RESTORE_FUN: Option<RestoreFn> = None;
static mut G_RESTORE_HUK: Option<RestoreFn> = None;

/// Our replacement for WinExec: restore original, call it, re-hook.
unsafe extern "system" fn my_win_exec(lp: *const u8, show: u32) -> u32 {
    let handle = unsafe { G_HANDLE };
    let orig = unsafe { G_FN_WINEXEC.unwrap() };
    let restore_fun = unsafe { G_RESTORE_FUN.unwrap() };
    let restore_huk = unsafe { G_RESTORE_HUK.unwrap() };

    // Guard against recursion while ORIGINAL is set.
    if ORIGINAL.load(Ordering::SeqCst) {
        // fallback: call directly without touching hook state
        return unsafe { orig(lp, show) };
    }
    ORIGINAL.store(true, Ordering::SeqCst);

    unsafe {
        restore_fun(handle);
    }
    let r = unsafe { orig(lp, show) };
    unsafe {
        restore_huk(handle);
    }

    ORIGINAL.store(false, Ordering::SeqCst);
    r
}

/// Build `<exe-dir>\proj5_hook.dll\0` into `out`.
fn build_dll_path<'a>(out: &'a mut [u16]) -> &'a [u16] {
    let mut exe = [0u16; 260];
    let len = unsafe {
        GetModuleFileNameW(ptr::null_mut(), exe.as_mut_ptr(), exe.len() as u32)
    } as usize;

    // find directory end
    let mut dir_end = 0usize;
    let mut i = 0usize;
    while i < len {
        let ch = exe[i];
        if ch == b'\\' as u16 || ch == b'/' as u16 {
            dir_end = i + 1;
        }
        i += 1;
    }

    // copy dir
    let mut j = 0usize;
    while j < dir_end {
        out[j] = exe[j];
        j += 1;
    }
    // append "proj5_hook.dll\0"
    const DLL: &[u16] = &[
        'p' as u16, 'r' as u16, 'o' as u16, 'j' as u16, '5' as u16, '_' as u16,
        'h' as u16, 'o' as u16, 'o' as u16, 'k' as u16, '.' as u16, 'd' as u16,
        'l' as u16, 'l' as u16, 0,
    ];
    let mut k = 0usize;
    while k < DLL.len() {
        out[j + k] = DLL[k];
        k += 1;
    }
    &out[..j + DLL.len()]
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(1) }
}

#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}

mod crt_shims {
    use core::ffi::c_void;
    use core::ptr::{read_volatile, write_volatile};

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn memcpy(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void {
        let d = d as *mut u8;
        let s = s as *const u8;
        for i in 0..n {
            unsafe { write_volatile(d.add(i), read_volatile(s.add(i))) };
        }
        d as *mut c_void
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn memset(d: *mut c_void, v: i32, n: usize) -> *mut c_void {
        let d = d as *mut u8;
        for i in 0..n {
            unsafe { write_volatile(d.add(i), v as u8) };
        }
        d as *mut c_void
    }
}

/// Entry point (no CRT startup).
#[unsafe(no_mangle)]
pub unsafe extern "system" fn mainCRTStartup() -> ! {
    unsafe {
        // Resolve original WinExec from kernel32.
        let k32 = GetModuleHandleA(b"kernel32.dll\0".as_ptr());
        let winexec = GetProcAddress(k32, b"WinExec\0".as_ptr()) as *mut c_void;
        if winexec.is_null() {
            ExitProcess(1);
        }

        // Load proj5_hook.dll from the same directory as this exe.
        let mut path = [0u16; 300];
        let _full = build_dll_path(&mut path);
        let hmod = LoadLibraryW(path.as_ptr());
        if hmod.is_null() {
            ExitProcess(1);
        }

        let get_set = GetProcAddress(hmod, b"SetFunHuuk\0".as_ptr());
        let get_restore_fun = GetProcAddress(hmod, b"RestoreFun\0".as_ptr());
        let get_restore_huk = GetProcAddress(hmod, b"RestoreHuk\0".as_ptr());
        if get_set.is_null() || get_restore_fun.is_null() || get_restore_huk.is_null() {
            ExitProcess(1);
        }

        let set_hook: GetInterfaceSetHook = core::mem::transmute(get_set);
        let restore_fun: RestoreFn = core::mem::transmute(get_restore_fun);
        let restore_huk: RestoreFn = core::mem::transmute(get_restore_huk);

        G_FN_WINEXEC = Some(core::mem::transmute(winexec));
        G_RESTORE_FUN = Some(restore_fun);
        G_RESTORE_HUK = Some(restore_huk);

        let handle = set_hook(winexec as *mut c_void, my_win_exec as *mut c_void);
        if handle == 0 {
            ExitProcess(1);
        }
        G_HANDLE = handle;

        // First call: goes through my_win_exec (restore -> original -> re-hook).
        (G_FN_WINEXEC.unwrap())(b"mspaint\0".as_ptr(), 1);

        // Second call: hook is re-installed, so it hits my_win_exec again.
        (G_FN_WINEXEC.unwrap())(b"notepad\0".as_ptr(), 1);

        ExitProcess(0);
    }
}