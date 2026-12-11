//! host_rust - loads proj5.dll from its own directory, resolves GetInterface(),
//! calls the logging functions through the returned ILogger struct, then
//! waits for Ctrl+C.
//! no_std, no external crates, only kernel32.dll imports.

#![no_std]
#![no_main]
#![allow(non_snake_case)]

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

static CTRL_C: AtomicBool = AtomicBool::new(false);

/// Mirror of the DLL's ILogger struct. Layout: two 8-byte function pointers
/// (16 bytes total on x64). Must match #[repr(C)] in src/lib.rs exactly.
#[repr(C)]
struct ILogger {
    fn_write_to_log: unsafe extern "system" fn(*const u16, i64),
    fn_write_to_log_buf: unsafe extern "system" fn(*const c_void, u32),
}

type GetInterfaceFn = unsafe extern "system" fn() -> *mut ILogger;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleFileNameW(
        hModule: *mut c_void,
        lpFilename: *mut u16,
        nSize: u32,
    ) -> u32;
    fn LoadLibraryW(lpLibFileName: *const u16) -> *mut c_void;
    fn GetProcAddress(hModule: *mut c_void, lpProcName: *const u8) -> *mut c_void;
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

/// Build `<exe-dir>\proj5.dll\0` into `out`, returns length in u16 (including NUL).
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

    // Append proj5.dll\0
    const DLL_NAME: &[u16] = &[112, 114, 111, 106, 53, 46, 100, 108, 108, 0]; // "proj5.dll\0"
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

        // Resolve GetInterface() by name.
        let raw = GetProcAddress(hmod, b"GetInterface\0".as_ptr());
        if raw.is_null() {
            ExitProcess(1);
        }
        let get_interface: GetInterfaceFn = core::mem::transmute(raw);

        let iface = get_interface();
        if iface.is_null() {
            ExitProcess(1);
        }

        // Call the logging functions through the interface pointers.
        let hello: &[u16] = &[104, 101, 108, 108, 111, 32, 102, 114, 111, 109, 32, 114, 117, 115, 116, 0]; // "hello from rust\0"
        ((*iface).fn_write_to_log)(hello.as_ptr(), 0xBE);

        let bytes: [u8; 4] = [0x05, 0x06, 0x07, 0x08];
        ((*iface).fn_write_to_log_buf)(bytes.as_ptr() as *const c_void, bytes.len() as u32);

        // Stay alive so DllMain keeps the background "tick" thread running
        // until the user presses Ctrl+C.
        while !CTRL_C.load(Ordering::SeqCst) {
            Sleep(100);
        }

        ExitProcess(0);
    }
}