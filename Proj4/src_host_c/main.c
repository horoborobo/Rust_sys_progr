/* host_c - loads proj4.dll from its own directory, waits for Ctrl+C.
 *
 * Only <windows.h> headers are used; linking is restricted to kernel32.dll.
 * Compile with: gcc -O2 -s -nostdlib -Wl,--entry,mainCRTStartup ...
 */

#include <windows.h>

static volatile BOOL g_ctrl_c = FALSE;

static BOOL WINAPI ctrl_handler(DWORD dwCtrlType) {
    if (dwCtrlType == CTRL_C_EVENT || dwCtrlType == CTRL_BREAK_EVENT) {
        g_ctrl_c = TRUE;
    }
    return TRUE; /* handled */
}

/* Build "<exe-dir>\proj4.dll\0" into out (WCHAR array).
   Returns number of WCHAR written including the terminating NUL. */
static size_t build_dll_path(WCHAR *out, size_t out_cap) {
    WCHAR exe_path[MAX_PATH];
    DWORD len = GetModuleFileNameW(NULL, exe_path, MAX_PATH);

    /* Find directory end (after last backslash or slash) */
    size_t dir_end = 0;
    DWORD i;
    for (i = 0; i < len; i++) {
        if (exe_path[i] == L'\\' || exe_path[i] == L'/') {
            dir_end = (size_t)(i + 1);
        }
    }

    /* Copy directory */
    if (dir_end >= out_cap) {
        dir_end = out_cap - 1;
    }
    for (i = 0; i < (DWORD)dir_end; i++) {
        out[i] = exe_path[i];
    }

    /* Append proj4.dll\0 */
    const WCHAR dll_name[] = L"proj4.dll";
    size_t name_len = 0;
    while (dll_name[name_len] != L'\0') name_len++;

    if (dir_end + name_len + 1 >= out_cap) {
        return 0;
    }
    for (i = 0; i < (DWORD)name_len; i++) {
        out[dir_end + i] = dll_name[i];
    }
    out[dir_end + name_len] = L'\0';
    return dir_end + name_len + 1;
}

void __stdcall mainCRTStartup(void) {
    WCHAR dll_path[MAX_PATH];
    HMODULE hmod;

    if (build_dll_path(dll_path, MAX_PATH) == 0) {
        ExitProcess(1);
    }

    SetConsoleCtrlHandler(ctrl_handler, TRUE);

    hmod = LoadLibraryW(dll_path);
    if (hmod == NULL) {
        ExitProcess(1);
    }

    while (!g_ctrl_c) {
        Sleep(100);
    }

    ExitProcess(0);
}
