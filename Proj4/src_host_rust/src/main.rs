//! host_rust - loads proj4.dll from its own directory, waits for Ctrl+C.
//! no_std, no external crates, only kernel32.dll imports.

#![no_std]
#![no_main]
#![allow(non_snake_case)]

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

static CTRL_C: AtomicBool = AtomicBool::new(false);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleFileNameW(
        hModule: *mut c_void,
        lpFilename: *mut u16,
        nSize: u32,
    ) -> u32;
    fn LoadLibraryW(lpLibFileName: *const u16) -> *mut c_void;
    fn Sleep(dwMilliseconds: u32);
    fn ExitProcess(uExitCode: u32) -> !;
    fn SetConsoleCtrlHandler(
        lpHandlerProc: Option<unsafe extern "system" fn(u32) -> i32>,
        bAdd: i32,
    ) -> i32;
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(1) }
}

#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}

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
    pub unsafe extern "C" fn memset(
        dest: *mut c_void,
        value: i32,
        count: usize,
    ) -> *mut c_void {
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

/// Build `<exe-dir>\proj4.dll\0` into `out`, returns length in u16 (including NUL).
fn build_dll_path(out: &mut [u16]) -> usize {
    let mut exe_path = [0u16; 260];
    let len = unsafe {
        GetModuleFileNameW(ptr::null_mut(), exe_path.as_mut_ptr(), exe_path.len() as u32)
    } as usize;

    // Find directory end (after last backslash)
    let mut dir_end = 0usize;
    let mut i = 0usize;
    while i < len {
        let ch = exe_path[i];
        if ch == b'\\' as u16 || ch == b'/' as u16 {
            dir_end = i + 1;
        }
        i += 1;
    }

    // Copy directory
    let mut j = 0usize;
    while j < dir_end {
        out[j] = exe_path[j];
        j += 1;
    }

    // Append proj4.dll\0
    const DLL_NAME: &[u16] = &[112, 114, 111, 106, 52, 46, 100, 108, 108, 0]; // "proj4.dll\0"
    let mut k = 0usize;
    while k < DLL_NAME.len() {
        out[j + k] = DLL_NAME[k];
        k += 1;
    }

    dir_end + DLL_NAME.len()
}

unsafe extern "system" fn ctrl_handler(dwCtrlType: u32) -> i32 {
    if dwCtrlType == 0 || dwCtrlType == 1 {
        // CTRL_C_EVENT or CTRL_BREAK_EVENT
        CTRL_C.store(true, Ordering::SeqCst);
    }
    1 // TRUE = handled
}

/// Entry point for the host executable (no CRT startup).
#[unsafe(no_mangle)]
pub extern "system" fn mainCRTStartup() -> ! {
    unsafe {
        SetConsoleCtrlHandler(Some(ctrl_handler), 1);

        let mut dll_path = [0u16; 260];
        let _path_len = build_dll_path(&mut dll_path);

        let hmod = LoadLibraryW(dll_path.as_ptr());
        if hmod.is_null() {
            ExitProcess(1);
        }

        while !CTRL_C.load(Ordering::SeqCst) {
            Sleep(100);
        }

        ExitProcess(0);
    }
}
