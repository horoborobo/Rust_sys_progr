/*
 * src_hook_host_c - minimal host that uses proj5_hook.dll to hook WinExec.
 *
 * Style mirrors C:\proj\hooking-2 (push, retn technique) but the hook engine
 * lives in proj5_hook.dll. Only kernel32.dll is imported.
 *
 * Build: gcc -O2 -s -nostdlib -Wl,--entry,mainCRTStartup ...
 */

#include <windows.h>

typedef UINT (WINAPI *WinExecFn)(LPCSTR, UINT);
typedef HMODULE (WINAPI *LoadLibraryW_Fn)(LPCWSTR);
typedef FARPROC (WINAPI *GetProcAddress_Fn)(HMODULE, LPCSTR);
typedef DWORD (WINAPI *SetFunHuuk_Fn)(PVOID, PVOID);
typedef void (WINAPI *RestoreFun_Fn)(DWORD);
typedef void (WINAPI *RestoreHuk_Fn)(DWORD);

static WinExecFn g_original;
static DWORD g_handle = 0;
static LoadLibraryW_Fn g_LoadLibraryW;
static GetProcAddress_Fn g_GetProcAddress;
static SetFunHuuk_Fn g_SetFunHuuk;
static RestoreFun_Fn g_RestoreFun;
static RestoreHuk_Fn g_RestoreHuk;

/* Replacement for WinExec: restore, call original, re-hook. */
static UINT WINAPI MyWinExec(LPCSTR cmd, UINT show) {
    UINT r;
    if (g_RestoreFun && g_handle) g_RestoreFun(g_handle);
    r = g_original(cmd, show);
    if (g_RestoreHuk && g_handle) g_RestoreHuk(g_handle);
    return r;
}

static void build_dll_path(WCHAR *out) {
    WCHAR exe[MAX_PATH];
    DWORD len = GetModuleFileNameW(NULL, exe, MAX_PATH);
    size_t dir_end = 0;
    DWORD i;
    for (i = 0; i < len; i++) {
        if (exe[i] == L'\\' || exe[i] == L'/') dir_end = (size_t)(i + 1);
    }
    for (i = 0; i < (DWORD)dir_end; i++) out[i] = exe[i];
    /* proj5_hook.dll = 103 114 111 106 53 95 104 111 111 107 46 100 108 108 0 */
    const WCHAR dll[] = L"proj5_hook.dll";
    size_t k = 0;
    while (dll[k]) { out[dir_end + k] = dll[k]; k++; }
    out[dir_end + k] = L'\0';
}

extern void __stdcall mainCRTStartup(void);

void __stdcall mainCRTStartup(void) {
    HMODULE k32, hook;
    FARPROC orig;
    WCHAR dll_path[MAX_PATH];

    /* Resolve WinExec in kernel32. */
    k32 = GetModuleHandleA("kernel32.dll");
    orig = GetProcAddress(k32, "WinExec");
    g_original = (WinExecFn)orig;

    /* Load proj5_hook.dll next to this exe. */
    build_dll_path(dll_path);
    hook = LoadLibraryW(dll_path);
    if (!hook) ExitProcess(1);

    g_LoadLibraryW = (LoadLibraryW_Fn)GetProcAddress(hook, "LoadLibraryW");
    g_SetFunHuuk = (SetFunHuuk_Fn)GetProcAddress(hook, "SetFunHuuk");
    g_RestoreFun = (RestoreFun_Fn)GetProcAddress(hook, "RestoreFun");
    g_RestoreHuk = (RestoreHuk_Fn)GetProcAddress(hook, "RestoreHuk");
    (void)g_LoadLibraryW;

    if (!g_SetFunHuuk || !g_RestoreFun || !g_RestoreHuk) ExitProcess(1);

    /* Install hook and trigger it. */
    g_handle = g_SetFunHuuk(g_original, (PVOID)MyWinExec);
    if (!g_handle) ExitProcess(1);

    /* This call goes through MyWinExec: restore -> original -> re-hook. */
    g_original("mspaint", SW_SHOWDEFAULT);

    /* Second call still hits the (re-installed) hook. */
    g_original("notepad", SW_SHOWDEFAULT);

    ExitProcess(0);
}