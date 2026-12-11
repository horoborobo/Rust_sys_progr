/*
 * src_demo_c - minimal demo exe (C) that loads host_dll_c.dll, keeps it
 * loaded for a few seconds (so its background thread hooks WinExec and logs
 * via proj5.dll), invokes WinExec to demonstrate the logging, then unloads it.
 *
 * Build: gcc -O2 -s -nostdlib -Wl,--entry,mainCRTStartup ... -lkernel32
 * Imports only KERNEL32.dll.
 */

#include <windows.h>

typedef UINT (WINAPI *WinExecFn)(LPCSTR, UINT);

static HMODULE load_peer(const WCHAR *name) {
    WCHAR exe[MAX_PATH];
    WCHAR path[MAX_PATH];
    DWORD len = GetModuleFileNameW(NULL, exe, MAX_PATH);
    DWORD i, k = 0, dir_end = 0;

    for (i = 0; i < len; i++) {
        if (exe[i] == L'\\' || exe[i] == L'/') dir_end = i + 1;
    }
    for (i = 0; i < dir_end; i++) path[k++] = exe[i];
    for (i = 0; name[i]; i++) path[k++] = name[i];
    path[k] = L'\0';

    return LoadLibraryW(path);
}

extern void __stdcall mainCRTStartup(void);
void __stdcall mainCRTStartup(void) {
    HMODULE hmod = load_peer(L"host_dll_c.dll");
    if (!hmod) ExitProcess(2);

    /* Give the DLL's background thread time to install the hook. */
    Sleep(1500);

    /* This WinExec goes through host_dll_c's replacement, which logs cmd +
     * show via proj5.dll, calls the original, then re-hooks. */
    WinExecFn we = (WinExecFn)GetProcAddress(GetModuleHandleA("kernel32.dll"), "WinExec");
    if (we) {
        we("notepad", SW_SHOWDEFAULT);
        we("mspaint", SW_SHOWDEFAULT);
    }

    Sleep(500);
    FreeLibrary(hmod); /* host_dll_c removes its hook on DLL_PROCESS_DETACH */
    ExitProcess(0);
}