//! src_demo_rust - minimal no_std demo exe that loads host_dll_rust.dll, keeps
//! it loaded for a few seconds so its background thread hooks WinExec and logs
//! via proj5.dll, invokes WinExec to demonstrate the logging, then unloads it.
//!
//! no_std, no external crates, only KERNEL32.dll imports.

#![no_std]
#![no_main]
#![allow(non_snake_case)]

use core::ffi::c_void;
use core::ptr;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleFileNameW(hModule: *mut c_void, lpFilename: *mut u16, nSize: u32) -> u32;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn FreeLibrary(hModule: *mut c_void) -> i32;
    fn GetModuleHandleA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(hModule: *mut c_void, lpProcName: *const u8) -> *mut c_void;
    fn Sleep(dwMilliseconds: u32);
    fn ExitProcess(code: u32) -> !;
}

type WinExecFn = unsafe extern "system" fn(lp: *const u8, show: u32) -> u32;

/// Builds `<exe-dir>\<file>\0` into `out`, returns the filled UTF-16 slice.
fn peer_path<'a>(out: &'a mut [u16], file: &[u16]) -> usize {
    let mut exe = [0u16; 260];
    let len = unsafe { GetModuleFileNameW(ptr::null_mut(), exe.as_mut_ptr(), exe.len() as u32) } as usize;

    let mut dir_end = 0usize;
    let mut i = 0usize;
    while i < len {
        let ch = exe[i];
        if ch == b'\\' as u16 || ch == b'/' as u16 {
            dir_end = i + 1;
        }
        i += 1;
    }

    let mut k = 0usize;
    while k < dir_end {
        out[k] = exe[k];
        k += 1;
    }
    for &c in file {
        out[k] = c;
        k += 1;
    }
    out[k] = 0;
    k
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

#[unsafe(no_mangle)]
pub unsafe extern "system" fn mainCRTStartup() -> ! {
    const DLL_NAME: &[u16] = &[
        'h' as u16, 'o' as u16, 's' as u16, 't' as u16, '_' as u16, 'd' as u16,
        'l' as u16, 'l' as u16, '_' as u16, 'r' as u16, 'u' as u16, 's' as u16,
        't' as u16, '.' as u16, 'd' as u16, 'l' as u16, 'l' as u16, 0,
    ];

    unsafe {
        let mut path = [0u16; 300];
        peer_path(&mut path, DLL_NAME);
        let hmod = LoadLibraryW(path.as_ptr());
        if hmod.is_null() {
            ExitProcess(2);
        }

        // Give the DLL's background thread time to install the hook.
        Sleep(1500);

        // This WinExec goes through host_dll_rust's replacement, which logs
        // cmd + show via proj5.dll, calls the original, then re-hooks.
        let k32 = GetModuleHandleA(b"kernel32.dll\0".as_ptr());
        let we = GetProcAddress(k32, b"WinExec\0".as_ptr());
        if !we.is_null() {
            let win: WinExecFn = core::mem::transmute(we);
            win(b"notepad\0".as_ptr(), 1);
            win(b"mspaint\0".as_ptr(), 1);
        }

        Sleep(500);
        FreeLibrary(hmod); // host_dll_rust removes its hook on DLL_PROCESS_DETACH
        ExitProcess(0);
    }
}