//! host_dll_rust - host DLL (Rust, no_std, only WinAPI).
//!
//! On `DLL_PROCESS_ATTACH` this DLL starts a background thread. That thread:
//! 1. loads `proj5.dll` and resolves its `GetInterface` -> `ILogger`;
//! 2. loads `proj5_hook.dll` and resolves its hooking exports;
//! 3. hooks `WinExec` so that the replacement logs the parameters via
//!    `ILogger`, calls the original, then re-installs the hook.
//!
//! The thread lives until `DLL_PROCESS_DETACH` (a stop flag gate).
//!
//! No std, no allocator, no external crates, no UCRT: release imports only
//! `KERNEL32.dll`.

#![cfg_attr(not(test), no_std)]
#![allow(non_snake_case)]

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

const DLL_PROCESS_ATTACH: u32 = 1;
const DLL_PROCESS_DETACH: u32 = 0;

/// Name of the log text-field suffix used to tag the params line.
static STOP: AtomicBool = AtomicBool::new(false);

/// Handle of the background thread (kept open so DLL_PROCESS_DETACH can wait
/// for it to exit before the DLL image is unmapped).
static mut G_THREAD: *mut c_void = ptr::null_mut();

// ---------------------------------------------------------------------------
// proj5.dll interface (mirror of the ILogger struct it exports via GetInterface)
// ---------------------------------------------------------------------------
#[repr(C)]
struct ILogger {
    fn_write_to_log: Option<unsafe extern "system" fn(*const u16, i64)>,
    fn_write_to_log_buf: Option<unsafe extern "system" fn(*const c_void, u32)>,
}

type GetInterfaceFn = unsafe extern "system" fn() -> *mut c_void;

// ---------------------------------------------------------------------------
// proj5_hook.dll exports
// ---------------------------------------------------------------------------
type SetFunHuukFn = unsafe extern "system" fn(*mut c_void, *mut c_void) -> u32;
type RestoreFn = unsafe extern "system" fn(u32);

// Original WinExec signature.
type WinExecFn = unsafe extern "system" fn(lp: *const u8, show: u32) -> u32;

// ---------------------------------------------------------------------------
// Resolved runtime pointers (populated once in the background thread)
// ---------------------------------------------------------------------------
static mut G_LOGGER: Option<&ILogger> = None;
static mut G_ORIG_WINEXEC: Option<WinExecFn> = None;
static mut G_RESTORE_FUN: Option<RestoreFn> = None;
static mut G_RESTORE_HUK: Option<RestoreFn> = None;
static mut G_HANDLE: u32 = 0;

// Guard against recursion while we are inside the replacement.
static IN_PROGRESS: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------------------
// kernel32 FFI
// ---------------------------------------------------------------------------
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateThread(
        lpThreadAttributes: *mut c_void,
        dwStackSize: usize,
        lpStartAddress: Option<unsafe extern "system" fn(*mut c_void) -> u32>,
        lpParameter: *mut c_void,
        dwCreationFlags: u32,
        lpThreadId: *mut u32,
    ) -> *mut c_void;
    fn CloseHandle(hObject: *mut c_void) -> i32;
    fn Sleep(dwMilliseconds: u32);
    fn GetModuleFileNameW(hModule: *mut c_void, lpFilename: *mut u16, nSize: u32) -> u32;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(hModule: *mut c_void, lpProcName: *const u8) -> *mut c_void;
    fn GetModuleHandleA(name: *const u8) -> *mut c_void;
}

// ---------------------------------------------------------------------------
// The replacement for WinExec: restore -> log params -> call original -> re-hook
// ---------------------------------------------------------------------------
unsafe extern "system" fn my_win_exec(lp: *const u8, show: u32) -> u32 {
    if IN_PROGRESS.load(Ordering::SeqCst) {
        // Reentrancy fallback: avoid touching the hook state while it is on.
        return unsafe { G_ORIG_WINEXEC.unwrap()(lp, show) };
    }
    IN_PROGRESS.store(true, Ordering::SeqCst);

    let handle = unsafe { G_HANDLE };
    let restore_fun = unsafe { G_RESTORE_FUN.unwrap() };
    let restore_huk = unsafe { G_RESTORE_HUK.unwrap() };

    unsafe { restore_fun(handle) };

    // Log the parameters via proj5.dll's interface.
    unsafe { log_params(lp, show) };

    // Call the real WinExec.
    let r = unsafe { G_ORIG_WINEXEC.unwrap()(lp, show) };

    unsafe { restore_huk(handle) };
    IN_PROGRESS.store(false, Ordering::SeqCst);
    r
}

/// Logs the `cmd` string (bytes) and the numeric `show` flag through `ILogger`.
unsafe fn log_params(lp: *const u8, show: u32) {
    let logger = unsafe { G_LOGGER.unwrap() };

    // Log the command string as bytes (only WriteToLogBuf is signature-fit; we
    // can also render text via WriteToLog, but bytes are simplest).
    if !lp.is_null() {
        let mut len = 0usize;
        while unsafe { *lp.add(len) } != 0 {
            len += 1;
            if len >= 4096 {
                break;
            }
        }
        if len > 0 {
            let bytes = unsafe { core::slice::from_raw_parts(lp, len) };
            if let Some(f) = logger.fn_write_to_log_buf {
                unsafe { f(bytes.as_ptr() as *const c_void, bytes.len() as u32) };
            }
        }
    }

    // Log the `show` flag as a number via WriteToLog.
    let show_text = b"wShow \0"; // trailing space then value appended below
    let mut wide: [u16; 16] = [0; 16];
    let mut n = 0usize;
    for &c in show_text {
        if c == 0 {
            break;
        }
        wide[n] = c as u16;
        n += 1;
    }
    if let Some(f) = logger.fn_write_to_log {
        unsafe { f(wide.as_ptr(), show as i64) };
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------
/// Builds `<self-dir>\<file>\0` into `out`, where `self` is this host DLL's
/// own HMODULE. Returns the used length. The sibling DLLs (proj5.dll,
/// proj5_hook.dll) are looked up next to the host-DLL, not next to the exe.
fn build_dll_path(self_mod: *mut c_void, file: &[u8], out: &mut [u16]) -> usize {
    let mut self_path = [0u16; 320];
    let len = unsafe {
        GetModuleFileNameW(self_mod as *mut c_void, self_path.as_mut_ptr(), self_path.len() as u32)
    } as usize;

    // Directory of this DLL: everything before the last slash/backslash.
    let mut dir_end = 0usize;
    let mut i = 0usize;
    while i < len {
        let ch = self_path[i];
        if ch == b'\\' as u16 || ch == b'/' as u16 {
            dir_end = i + 1;
        }
        i += 1;
    }

    let mut k = 0usize;
    while k < dir_end && k < out.len() {
        out[k] = self_path[k];
        k += 1;
    }
    let mut j = 0usize;
    while file[j] != 0 && k < out.len() {
        out[k] = file[j] as u16;
        k += 1;
        j += 1;
    }
    if k < out.len() {
        out[k] = 0;
    }
    k
}

// ---------------------------------------------------------------------------
// Background thread: loads proj5 + proj5_hook, installs hook, then Sleep loop.
// ---------------------------------------------------------------------------
unsafe extern "system" fn thread_proc(param: *mut c_void) -> u32 {
    // Resolve the sibling DLLs relative to THIS host-DLL's directory, not the
    // importing exe's directory. `param` carries this module's own HMODULE,
    // passed from DllMain via CreateThread.
    let self_mod = param; // HMODULE of our host DLL

    // Load proj5.dll and resolve its GetInterface -> ILogger.
    let mut p5 = [0u16; 384];
    build_dll_path(self_mod, b"proj5.dll\0", &mut p5);
    let hmod_log = unsafe { LoadLibraryW(p5.as_ptr()) };
    if !hmod_log.is_null() {
        let get_if = unsafe { GetProcAddress(hmod_log, b"GetInterface\0".as_ptr()) };
        if !get_if.is_null() {
            let get_interface: GetInterfaceFn = unsafe { core::mem::transmute(get_if) };
            let raw = unsafe { get_interface() };
            if !raw.is_null() {
                unsafe {
                    G_LOGGER = Some(&*(raw as *const ILogger));
                }
            }
        }
    }

    // 2. Load proj5_hook.dll
    let mut phook = [0u16; 384];
    build_dll_path(self_mod, b"proj5_hook.dll\0", &mut phook);
    let hmod_hook = unsafe { LoadLibraryW(phook.as_ptr()) };
    let (set_fun, restore_fun, restore_huk) = if hmod_hook.is_null() {
        (ptr::null_mut(), ptr::null_mut(), ptr::null_mut())
    } else {
        unsafe {
            (
                GetProcAddress(hmod_hook, b"SetFunHuuk\0".as_ptr()),
                GetProcAddress(hmod_hook, b"RestoreFun\0".as_ptr()),
                GetProcAddress(hmod_hook, b"RestoreHuk\0".as_ptr()),
            )
        }
    };

    if !set_fun.is_null() && !restore_fun.is_null() && !restore_huk.is_null() {
        let set_fun: SetFunHuukFn = unsafe { core::mem::transmute(set_fun) };
        unsafe {
            G_RESTORE_FUN = Some(core::mem::transmute(restore_fun));
            G_RESTORE_HUK = Some(core::mem::transmute(restore_huk));

            let k32 = GetModuleHandleA(b"kernel32.dll\0".as_ptr());
            let winexec = GetProcAddress(k32, b"WinExec\0".as_ptr()) as *mut c_void;
            if !winexec.is_null() {
                G_ORIG_WINEXEC = Some(core::mem::transmute(winexec));
                let handle = set_fun(winexec, my_win_exec as *mut c_void);
                if handle != 0 {
                    G_HANDLE = handle;
                }
            }
        }
    }

    // 3. The DLL installs the hook here; it does NOT invoke the hooked
    //    function itself. Triggers come from the caller (e.g. the demo exe
    //    calling WinExec), which then flows through my_win_exec and is logged.

    // 4. Live until DETACH.
    while !STOP.load(Ordering::SeqCst) {
        unsafe { Sleep(100) };
    }

    0
}

// ---------------------------------------------------------------------------
// DllMain + support
// ---------------------------------------------------------------------------
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(
    module: *mut c_void,
    reason: u32,
    _reserved: *mut c_void,
) -> i32 {
    match reason {
        DLL_PROCESS_ATTACH => unsafe {
            STOP.store(false, Ordering::SeqCst);
            let mut tid: u32 = 0;
            // `module` is this DLL's HMODULE; pass it to the thread so it
            // resolves sibling DLLs next to THIS DLL.
            let h = CreateThread(ptr::null_mut(), 0, Some(thread_proc), module, 0, &mut tid);
            if h.is_null() {
                return 0;
            }
            // Keep the handle so DETACH can close it (we do not block on it).
            G_THREAD = h;
        },
        DLL_PROCESS_DETACH => {
            STOP.store(true, Ordering::SeqCst);
            unsafe {
                // Remove the hook: its trampoline points at my_win_exec, which
                // lives in this DLL image. Leaving it installed would make
                // later WinExec calls jump into unmapped memory after unload.
                if let Some(restore) = G_RESTORE_FUN {
                    if G_HANDLE != 0 {
                        restore(G_HANDLE);
                        G_HANDLE = 0;
                    }
                }
                // We do NOT wait for the background thread here: DllMain(DETACH)
                // runs under the loader lock, and the thread's OS teardown needs
                // that very lock, so a WaitForSingleObject would self-deadlock
                // until timeout. The thread only Sleep()s in its loop, so it
                // notices STOP and exits on its own shortly after.
                if !G_THREAD.is_null() {
                    CloseHandle(G_THREAD);
                    G_THREAD = ptr::null_mut();
                }
            }
        }
        _ => {}
    }
    1
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(1) }
}

#[cfg(not(test))]
#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}

#[cfg(not(test))]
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
    pub unsafe extern "C" fn memmove(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void {
        let d = d as *mut u8;
        let s = s as *const u8;
        if (d as usize) < (s as usize) {
            for i in 0..n {
                unsafe { write_volatile(d.add(i), read_volatile(s.add(i))) };
            }
        } else {
            let mut i = n;
            while i > 0 {
                i -= 1;
                unsafe { write_volatile(d.add(i), read_volatile(s.add(i))) };
            }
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

#[cfg(not(test))]
unsafe extern "system" {
    fn ExitProcess(uExitCode: u32) -> !;
}