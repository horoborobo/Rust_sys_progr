//! proj5 - logging DLL implemented with the Win32 API only.
//!
//! Exported interface (`GetInterface`):
//!
//! ```text
//! PVOID GetInterface(void);
//! ```
//!
//! returns a pointer to an `ILogger` structure holding two function pointers:
//!
//! ```c
//! typedef struct ILogger {
//!     void (*WriteToLog)(const wchar_t* text, long long param);
//!     void (*WriteToLogBuf)(const void* buffer, unsigned int size);
//! } ILogger;
//! ```
//!
//! Hosts resolve `GetInterface` (via `GetProcAddress`) and call the logging
//! functions through these pointers.
//!
//! Additionally, while the DLL is loaded (from `DllMain` on load) a background
//! thread writes a "tick" line to `C:\tmp\log.txt` every 5 seconds.
//!
//! The module is `no_std`: it does not use the Rust standard library, the
//! UCRT, the Rust allocator or any external crate. Everything is done with
//! direct `kernel32.dll` FFI, which keeps the DLL usable from a credential
//! provider loaded into a restricted host process (e.g. LogonUI).

#![cfg_attr(not(test), no_std)]
#![allow(non_snake_case)]

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

const DLL_PROCESS_DETACH: u32 = 0;
const DLL_PROCESS_ATTACH: u32 = 1;

const CP_UTF8: u32 = 65001;

const FILE_APPEND_DATA: u32 = 0x0000_0004;
const FILE_SHARE_READ: u32 = 0x0000_0001;
const FILE_SHARE_WRITE: u32 = 0x0000_0002;
const OPEN_ALWAYS: u32 = 4;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x0000_0080;

const LOG_DIR: [u16; 7] = wide(b"C:\\tmp\0");
const LOG_FILE: [u16; 15] = wide(b"C:\\tmp\\log.txt\0");

/// Interval of the self-logging background thread, in milliseconds.
const TICK_MS: u32 = 5_000;

/// Repeatedly written by the background thread.
const TICK_TEXT: [u16; 6] = wide(b"tick \0");

static STOP: AtomicBool = AtomicBool::new(false);

/// SRWLOCK is a pointer-sized value initialized to zero; see `kernel32` docs.
static mut WRITE_LOCK: usize = 0;

/// Public logging interface returned by `GetInterface`.
///
/// `#[repr(C)]` keeps the layout identical to its C counterpart so a C host
/// can call the functions through these pointers.
#[repr(C)]
struct ILogger {
    fn_write_to_log: Option<unsafe extern "system" fn(*const u16, i64)>,
    fn_write_to_log_buf: Option<unsafe extern "system" fn(*const c_void, u32)>,
}

/// Stationary instance of the interface. Its address (returned by
/// `GetInterface`) is valid for the whole lifetime of the DLL image.
static LOGGER: ILogger = ILogger {
    fn_write_to_log: Some(write_to_log),
    fn_write_to_log_buf: Some(write_to_log_buf),
};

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
    fn DisableThreadLibraryCalls(hLibModule: *mut c_void) -> i32;
    fn Sleep(dwMilliseconds: u32);

    fn GetProcessHeap() -> *mut c_void;
    fn HeapAlloc(hHeap: *mut c_void, dwFlags: u32, dwBytes: usize) -> *mut c_void;
    fn HeapFree(hHeap: *mut c_void, dwFlags: u32, lpMem: *mut c_void) -> i32;

    fn CreateDirectoryW(lpPathName: *const u16, lpSecurityAttributes: *mut c_void) -> i32;
    fn CreateFileW(
        lpFileName: *const u16,
        dwDesiredAccess: u32,
        dwShareMode: u32,
        lpSecurityAttributes: *mut c_void,
        dwCreationDisposition: u32,
        dwFlagsAndAttributes: u32,
        hTemplateFile: *mut c_void,
    ) -> *mut c_void;
    fn WriteFile(
        hFile: *mut c_void,
        lpBuffer: *const u8,
        nNumberOfBytesToWrite: u32,
        lpNumberOfBytesWritten: *mut u32,
        lpOverlapped: *mut c_void,
    ) -> i32;

    fn WideCharToMultiByte(
        CodePage: u32,
        dwFlags: u32,
        lpWideCharStr: *const u16,
        cchWideChar: i32,
        lpMultiByteStr: *mut u8,
        cbMultiByte: i32,
        lpDefaultChar: *const u8,
        lpUsedDefaultChar: *mut i32,
    ) -> i32;

    fn AcquireSRWLockExclusive(Lock: *mut usize);
    fn ReleaseSRWLockExclusive(Lock: *mut usize);

    fn GetModuleFileNameW(hModule: *mut c_void, lpFilename: *mut u16, nSize: u32) -> u32;
    fn GetLocalTime(lpSystemTime: *mut SystemTime);
}

/// `SYSTEMTIME` layout used by `GetLocalTime`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SystemTime {
    wYear: u16,
    wMonth: u16,
    wDayOfWeek: u16,
    wDay: u16,
    wHour: u16,
    wMinute: u16,
    wSecond: u16,
    wMilliseconds: u16,
}

/// Compile-time ASCII -> UTF-16 conversion, keeping path literals readable.
const fn wide<const N: usize>(bytes: &[u8; N]) -> [u16; N] {
    let mut out = [0u16; N];
    let mut index = 0;
    while index < N {
        out[index] = bytes[index] as u16;
        index += 1;
    }
    out
}

const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;

/// Writes `value` as uppercase hex (no `0x`, at least one digit) into `out`.
fn hex_u64(value: u64, out: &mut [u8]) -> usize {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut tmp = [0u8; 16];
    let mut length = 0usize;
    let mut rest = value;

    loop {
        tmp[length] = DIGITS[(rest & 0xF) as usize];
        length += 1;
        rest >>= 4;
        if rest == 0 {
            break;
        }
    }

    let count = length.min(out.len());
    for index in 0..count {
        out[index] = tmp[length - 1 - index];
    }
    count
}

/// Formats `bytes` as `0xXX 0xXX ...` into `out`, returns the used length.
fn hex_bytes(bytes: &[u8], out: &mut [u8]) -> usize {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut position = 0usize;

    for (index, byte) in bytes.iter().enumerate() {
        if index > 0 && position < out.len() {
            out[position] = b' ';
            position += 1;
        }
        if position + 4 <= out.len() {
            out[position] = b'0';
            out[position + 1] = b'x';
            out[position + 2] = DIGITS[(byte >> 4) as usize];
            out[position + 3] = DIGITS[(byte & 0xF) as usize];
            position += 4;
        }
    }

    position
}

/// Returns `(start, length)` of the file-name part of a Windows path.
fn base_name_range(path: &[u16], length: usize) -> (usize, usize) {
    let end = length.min(path.len());
    let mut start = 0usize;
    let mut index = 0usize;
    while index < end {
        let ch = path[index];
        if ch == b'\\' as u16 || ch == b'/' as u16 {
            start = index + 1;
        }
        index += 1;
    }
    (start, end - start)
}

/// Writes `value` zero-padded to `width` decimal digits into `out`.
fn push_padded(out: &mut [u8], position: &mut usize, value: u16, width: usize) {
    let mut digit = width;
    let mut rest = value as u32;
    while digit > 0 {
        digit -= 1;
        if *position + digit < out.len() {
            out[*position + digit] = b'0' + (rest % 10) as u8;
        }
        rest /= 10;
    }
    *position += width;
}

/// Formats local time as `YYYY-MM-DD HH:MM:SS.mmm` (23 bytes).
fn format_local_time(time: &SystemTime, out: &mut [u8; 23]) {
    let mut position = 0usize;
    push_padded(out, &mut position, time.wYear, 4);
    out[position] = b'-';
    position += 1;
    push_padded(out, &mut position, time.wMonth, 2);
    out[position] = b'-';
    position += 1;
    push_padded(out, &mut position, time.wDay, 2);
    out[position] = b' ';
    position += 1;
    push_padded(out, &mut position, time.wHour, 2);
    out[position] = b':';
    position += 1;
    push_padded(out, &mut position, time.wMinute, 2);
    out[position] = b':';
    position += 1;
    push_padded(out, &mut position, time.wSecond, 2);
    out[position] = b'.';
    position += 1;
    push_padded(out, &mut position, time.wMilliseconds, 3);
}

/// Appends `length` bytes from `data` to the log file as one line (adds CRLF).
///
/// The file is opened and closed per call so that the DLL never holds a handle
/// across process teardown. Errors are ignored: logging must not crash a host
/// process such as a credential provider.
unsafe fn append_line(data: *const u8, length: usize) {
    let lock = ptr::addr_of_mut!(WRITE_LOCK);
    unsafe {
        AcquireSRWLockExclusive(lock);

        CreateDirectoryW(LOG_DIR.as_ptr(), ptr::null_mut());

        let file = CreateFileW(
            LOG_FILE.as_ptr(),
            FILE_APPEND_DATA,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null_mut(),
            OPEN_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            ptr::null_mut(),
        );

        if file != INVALID_HANDLE_VALUE && !file.is_null() {
            let mut offset = 0usize;
            while offset < length {
                let chunk = (length - offset).min(u32::MAX as usize) as u32;
                let mut written: u32 = 0;
                let ok = WriteFile(file, data.add(offset), chunk, &mut written, ptr::null_mut());
                if ok == 0 || written == 0 {
                    break;
                }
                offset += written as usize;
            }

            let crlf = *b"\r\n";
            let mut written: u32 = 0;
            WriteFile(file, crlf.as_ptr(), 2, &mut written, ptr::null_mut());

            CloseHandle(file);
        }

        ReleaseSRWLockExclusive(lock);
    }
}

/// Appends `<process exe> <local time> <str>0x<param in HEX>` to
/// `C:\tmp\log.txt`.
///
/// `text` must be a NUL-terminated UTF-16 string.
unsafe extern "system" fn write_to_log(text: *const u16, param: i64) {
    if text.is_null() {
        return;
    }

    let mut wide_len = 0usize;
    unsafe {
        while *text.add(wide_len) != 0 {
            wide_len += 1;
        }
    }
    if wide_len > 1_000_000 {
        return;
    }

    // Name of the host executable the DLL is loaded into.
    let mut module_path = [0u16; 260];
    let (name_start, name_len) = unsafe {
        let copied = GetModuleFileNameW(
            ptr::null_mut(),
            module_path.as_mut_ptr(),
            module_path.len() as u32,
        ) as usize;
        base_name_range(&module_path, copied)
    };

    let name_utf8_len = if name_len == 0 {
        0
    } else {
        let size = unsafe {
            WideCharToMultiByte(
                CP_UTF8,
                0,
                module_path.as_ptr().add(name_start),
                name_len as i32,
                ptr::null_mut(),
                0,
                ptr::null(),
                ptr::null_mut(),
            )
        };
        if size <= 0 { 0 } else { size as usize }
    };

    const TIME_LEN: usize = 23;
    // name + space + time + space + text (3 bytes/unit) + "0x" + 16 hex + slack
    let capacity = name_utf8_len + 1 + TIME_LEN + 1 + wide_len * 3 + 2 + 16 + 1;
    let buffer = unsafe { HeapAlloc(GetProcessHeap(), 0, capacity) as *mut u8 };
    if buffer.is_null() {
        return;
    }

    let mut length = 0usize;

    if name_utf8_len > 0 {
        let written = unsafe {
            WideCharToMultiByte(
                CP_UTF8,
                0,
                module_path.as_ptr().add(name_start),
                name_len as i32,
                buffer,
                name_utf8_len as i32,
                ptr::null(),
                ptr::null_mut(),
            )
        };
        if written > 0 {
            length = written as usize;
        }
    }

    unsafe {
        *buffer.add(length) = b' ';
        length += 1;
    }

    let mut time = SystemTime::default();
    unsafe { GetLocalTime(&mut time) };
    let mut stamp = [0u8; TIME_LEN];
    format_local_time(&time, &mut stamp);

    unsafe {
        ptr::copy_nonoverlapping(stamp.as_ptr(), buffer.add(length), TIME_LEN);
        length += TIME_LEN;
        *buffer.add(length) = b' ';
        length += 1;
    }

    if wide_len > 0 {
        // Reserve room for "0x", 16 hex digits and one slack byte.
        let room = capacity - length - 19;
        let written = unsafe {
            WideCharToMultiByte(
                CP_UTF8,
                0,
                text,
                wide_len as i32,
                buffer.add(length),
                room as i32,
                ptr::null(),
                ptr::null_mut(),
            )
        };
        if written > 0 {
            length += written as usize;
        }
    }

    unsafe {
        *buffer.add(length) = b'0';
        *buffer.add(length + 1) = b'x';
        length += 2;

        let mut digits = [0u8; 16];
        let count = hex_u64(param as u64, &mut digits);
        ptr::copy_nonoverlapping(digits.as_ptr(), buffer.add(length), count);
        length += count;

        append_line(buffer, length);
        HeapFree(GetProcessHeap(), 0, buffer as *mut c_void);
    }
}

/// Appends the buffer contents as space-separated `0xXX` bytes.
unsafe extern "system" fn write_to_log_buf(buffer: *const c_void, size: u32) {
    if size == 0 || size > 100_000 {
        unsafe { append_line(ptr::null(), 0) };
        return;
    }
    if buffer.is_null() {
        unsafe { append_line(ptr::null(), 0) };
        return;
    }

    let bytes = unsafe { core::slice::from_raw_parts(buffer as *const u8, size as usize) };
    let capacity = size as usize * 5 + 2;
    let out = unsafe {
        let heap = GetProcessHeap();
        HeapAlloc(heap, 0, capacity) as *mut u8
    };
    if out.is_null() {
        return;
    }

    let length = hex_bytes(bytes, unsafe {
        core::slice::from_raw_parts_mut(out, capacity)
    });

    unsafe {
        append_line(out, length);
        HeapFree(GetProcessHeap(), 0, out as *mut c_void);
    }
}

unsafe extern "system" fn logger_thread(_param: *mut c_void) -> u32 {
    let sample = [0xDEu8, 0xAD, 0xBE, 0xEF];
    let mut counter: i64 = 0;

    while !STOP.load(Ordering::SeqCst) {
        unsafe {
            write_to_log(TICK_TEXT.as_ptr(), counter);
            write_to_log_buf(sample.as_ptr() as *const c_void, sample.len() as u32);
        }
        counter = counter.wrapping_add(1);

        // Sleep in small increments so the stop flag is honored promptly.
        let mut slept = 0u32;
        while slept < TICK_MS {
            if STOP.load(Ordering::SeqCst) {
                return 0;
            }
            unsafe {
                Sleep(100);
            }
            slept += 100;
        }
    }

    0
}

/// Returns a pointer to the `ILogger` interface (see module docs), as a
/// `PVOID` matching the exported C signature.
///
/// The returned pointer is a reference to a static that lives for the whole
/// lifetime of the DLL image; no allocation or cleanup is required.
#[unsafe(no_mangle)]
pub extern "system" fn GetInterface() -> *mut c_void {
    &LOGGER as *const ILogger as *mut c_void
}

/// DLL entry point called by the Windows loader.
///
/// # Safety
///
/// Invoked by the OS with valid loader arguments; never call it directly.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(
    module: *mut c_void,
    reason: u32,
    _reserved: *mut c_void,
) -> i32 {
    match reason {
        DLL_PROCESS_ATTACH => unsafe {
            STOP.store(false, Ordering::SeqCst);
            DisableThreadLibraryCalls(module);

            let mut thread_id: u32 = 0;
            let handle = CreateThread(
                ptr::null_mut(),
                0,
                Some(logger_thread),
                ptr::null_mut(),
                0,
                &mut thread_id,
            );
            if handle.is_null() {
                return 0;
            }
            CloseHandle(handle);
        },
        DLL_PROCESS_DETACH => STOP.store(true, Ordering::SeqCst),
        _ => {}
    }
    1
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(1) }
}

/// Personality routine referenced by `core`'s unwind tables.
///
/// Panics are aborted, so this is never actually used, but the linker still
/// needs the symbol for non-LTO builds.
#[cfg(not(test))]
#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}

/// Minimal memory/string primitives.
///
/// `no_std` code built for `x86_64-pc-windows-gnu` otherwise pulls these from
/// the UCRT via `compiler_builtins`. Volatile accesses keep the compiler from
/// turning the loops back into calls to themselves.
#[cfg(not(test))]
mod crt_shims {
    use core::ffi::c_void;
    use core::ptr::{read_volatile, write_volatile};

    /// # Safety
    ///
    /// `dest` and `src` must be valid for `count` bytes and must not overlap.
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

    /// # Safety
    ///
    /// `dest` and `src` must be valid for `count` bytes; they may overlap.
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

    /// # Safety
    ///
    /// `dest` must be valid for `count` bytes.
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

    /// # Safety
    ///
    /// Both pointers must be valid for `count` bytes.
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

    /// # Safety
    ///
    /// `text` must be a NUL-terminated wide string.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn wcslen(text: *const u16) -> usize {
        let mut length = 0usize;
        while unsafe { read_volatile(text.add(length)) } != 0 {
            length += 1;
        }
        length
    }

    /// # Safety
    ///
    /// `text` must be a NUL-terminated string.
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
    fn formats_single_value() {
        let mut out = [0u8; 16];
        let len = hex_u64(0x1A, &mut out);
        assert_eq!(&out[..len], b"1A");

        let len = hex_u64(0, &mut out);
        assert_eq!(&out[..len], b"0");
    }

    #[test]
    fn formats_bytes() {
        let mut out = [0u8; 64];
        assert_eq!(hex_bytes(&[], &mut out), 0);

        let len = hex_bytes(&[0xDE, 0xAD, 0xBE, 0xEF], &mut out);
        assert_eq!(&out[..len], b"0xDE 0xAD 0xBE 0xEF");

        let len = hex_bytes(&[0x00, 0x0A, 0xFF], &mut out);
        assert_eq!(&out[..len], b"0x00 0x0A 0xFF");
    }

    #[test]
    fn extracts_process_base_name() {
        let path = wide(b"C:\\Windows\\System32\\LogonUI.exe\0");
        let (start, len) = base_name_range(&path, path.len() - 1);
        let name = String::from_utf16(&path[start..start + len]).unwrap();
        assert_eq!(name, "LogonUI.exe");

        let plain = wide(b"proj5.exe\0");
        let (start, len) = base_name_range(&plain, plain.len() - 1);
        assert_eq!(&plain[start..start + len], &plain[..plain.len() - 1]);
    }

    #[test]
    fn formats_local_time() {
        let time = SystemTime {
            wYear: 2026,
            wMonth: 12,
            wDay: 10,
            wHour: 9,
            wMinute: 5,
            wSecond: 7,
            wMilliseconds: 42,
            ..SystemTime::default()
        };
        let mut out = [0u8; 23];
        format_local_time(&time, &mut out);
        assert_eq!(
            core::str::from_utf8(&out).unwrap(),
            "2026-12-10 09:05:07.042"
        );
    }

    #[test]
    fn interface_layout_matches_c_contract() {
        // Two 8-byte function pointers on x64: total size 16, align 8.
        assert_eq!(core::mem::size_of::<ILogger>(), 16);
        assert_eq!(core::mem::align_of::<ILogger>(), 8);

        // Both slots are populated.
        assert!(LOGGER.fn_write_to_log.is_some());
        assert!(LOGGER.fn_write_to_log_buf.is_some());
    }

    #[test]
    fn tick_interval_is_five_seconds() {
        assert_eq!(TICK_MS, 5_000);
    }
}