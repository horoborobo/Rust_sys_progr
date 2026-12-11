//! Console "Hello, World!" implemented with the Win32 API only.
//!
//! There are no external crates: the program uses `std` plus direct FFI
//! declarations for `kernel32.dll` (`GetStdHandle`, `WriteConsoleW`,
//! `WriteFile`, `SetConsoleTitleW`).

#![allow(non_snake_case)]

use std::ffi::c_void;

type Handle = *mut c_void;

const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5; // (DWORD)-11

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(nStdHandle: u32) -> Handle;
    fn SetConsoleTitleW(lpConsoleTitle: *const u16) -> i32;
    fn WriteConsoleW(
        hConsoleOutput: Handle,
        lpBuffer: *const u16,
        nNumberOfCharsToWrite: u32,
        lpNumberOfCharsWritten: *mut u32,
        lpReserved: *mut c_void,
    ) -> i32;
    fn WriteFile(
        hFile: Handle,
        lpBuffer: *const u8,
        nNumberOfBytesToWrite: u32,
        lpNumberOfBytesWritten: *mut u32,
        lpOverlapped: *mut c_void,
    ) -> i32;
}

/// Encodes a string as a NUL-terminated UTF-16 buffer.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Writes `text` to standard output using Win32 calls.
///
/// `WriteConsoleW` is the primary path. When stdout is redirected to a pipe
/// or a file it fails, so the function falls back to `WriteFile`.
fn write_stdout(text: &str) -> bool {
    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        if handle.is_null() || handle as isize == -1 {
            return false;
        }

        let utf16: Vec<u16> = text.encode_utf16().collect();
        let mut chars_written: u32 = 0;
        let ok = WriteConsoleW(
            handle,
            utf16.as_ptr(),
            utf16.len() as u32,
            &mut chars_written,
            std::ptr::null_mut(),
        );
        if ok != 0 {
            return true;
        }

        let utf8 = text.as_bytes();
        let mut bytes_written: u32 = 0;
        let ok = WriteFile(
            handle,
            utf8.as_ptr(),
            utf8.len() as u32,
            &mut bytes_written,
            std::ptr::null_mut(),
        );
        ok != 0 && bytes_written == utf8.len() as u32
    }
}

fn main() {
    let title = wide("Proj3 - WinAPI Hello");

    let ok = unsafe {
        SetConsoleTitleW(title.as_ptr());
        write_stdout("Hello, World!\r\n")
    };

    if ok {
        std::process::exit(0);
    }

    eprintln!("proj3: failed to write to stdout");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_is_nul_terminated() {
        assert_eq!(wide("Hi"), vec![b'H' as u16, b'i' as u16, 0]);
    }
}
