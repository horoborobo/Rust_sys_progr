/*
 * src_host_dll_c - host DLL (C) that on DLL_PROCESS_ATTACH starts a background
 * thread. That thread:
 *   1. loads proj5.dll and resolves GetInterface -> ILogger;
 *   2. loads proj5_hook.dll and resolves SetFunHuuk / RestoreFun / RestoreHuk;
 *   3. hooks WinExec so the replacement logs the parameters via proj5.dll's
 *      ILogger, calls the original WinExec, then re-installs the hook.
 *
 * The thread lives until DLL_PROCESS_DETACH (a stop flag gate).
 *
 * Build: gcc -O2 -s -nostdlib -Wl,--entry,DllMain ... -lkernel32
 * Imports only KERNEL32.dll. proj5.dll / proj5_hook.dll are loaded at runtime
 * via LoadLibraryW + GetProcAddress (no static link).
 */

#include <windows.h>

/* ------------------------------------------------------------------ */
/* proj5.dll ILogger contract (mirror of the Rust struct in src/lib.rs) */
/* ------------------------------------------------------------------ */
typedef void (WINAPI *WriteToLogFn)(const WCHAR *text, LONGLONG param);
typedef void (WINAPI *WriteToLogBufFn)(const void *buffer, unsigned int size);
typedef struct ILogger {
    WriteToLogFn    WriteToLog;
    WriteToLogBufFn WriteToLogBuf;
} ILogger;
typedef PVOID (WINAPI *GetInterfaceFn)(void);

/* proj5_hook.dll exports */
typedef DWORD (WINAPI *SetFunHuukFn)(PVOID original, PVOID my_fn);
typedef void  (WINAPI *RestoreFn)(DWORD handle);

typedef UINT (WINAPI *WinExecFn)(LPCSTR lpCmdLine, UINT uCmdShow);

/* ------------------------------------------------------------------ */
/* State resolved once in the background thread                         */
/* ------------------------------------------------------------------ */
static ILogger    *g_logger      = NULL;
static WinExecFn   g_orig_win    = NULL;
static RestoreFn   g_restore_fun = NULL;
static RestoreFn   g_restore_huk = NULL;
static DWORD       g_handle      = 0;

static volatile LONG g_stop      = 0;
static volatile LONG g_in_prog   = 0;
static HANDLE      g_thread      = NULL;

/* ------------------------------------------------------------------ */
/* Replacement for WinExec: restore -> log params -> original -> re-hook */
/* ------------------------------------------------------------------ */
static UINT WINAPI my_win_exec(LPCSTR cmd, UINT show) {
    UINT r;

    if (InterlockedCompareExchange(&g_in_prog, 1, 0) != 0) {
        /* Reentrancy: the hook is currently off, so calling the same address
         * reaches the original bytes directly. */
        if (g_orig_win) return g_orig_win(cmd, show);
        return 0;
    }

    if (g_restore_fun && g_handle) g_restore_fun(g_handle);

    /* Log the parameters via proj5.dll. */
    if (g_logger) {
        /* The command string as bytes (WriteToLogBuf prints 0xXX ...). */
        if (cmd && g_logger->WriteToLogBuf) {
            size_t len = 0;
            while (cmd[len] && len < 4096) len++;
            if (len) g_logger->WriteToLogBuf(cmd, (unsigned int)len);
        }
        /* The numeric window-show flag. */
        if (g_logger->WriteToLog) {
            static const WCHAR tag[] = L"wShow ";
            g_logger->WriteToLog(tag, (LONGLONG)show);
        }
    }

    r = g_orig_win ? g_orig_win(cmd, show) : 0;

    if (g_restore_huk && g_handle) g_restore_huk(g_handle);

    InterlockedExchange(&g_in_prog, 0);
    return r;
}

/* ------------------------------------------------------------------ */
/* Build "<host-dll dir>\\file.dll\\0" into path (caller-supplied buffer). */
/* ------------------------------------------------------------------ */
static void build_dll_path(HMODULE self, WCHAR *path, const WCHAR *file) {
    WCHAR self_path[MAX_PATH];
    DWORD len = GetModuleFileNameW(self, self_path, MAX_PATH);
    DWORD i, k = 0, dir_end = 0;

    for (i = 0; i < len; i++) {
        if (self_path[i] == L'\\' || self_path[i] == L'/') dir_end = i + 1;
    }
    for (i = 0; i < dir_end; i++) path[k++] = self_path[i];
    for (i = 0; file[i]; i++) path[k++] = file[i];
    path[k] = L'\0';
}

/* ------------------------------------------------------------------ */
/* Background thread                                                   */
/* ------------------------------------------------------------------ */
static DWORD WINAPI thread_proc(LPVOID param) {
    HMODULE hlog, hhook, k32;
    FARPROC pf;
    WCHAR path[MAX_PATH];
    HMODULE self = (HMODULE)param;

    /* 1. proj5.dll -> GetInterface -> ILogger. */
    build_dll_path(self, path, L"proj5.dll");
    hlog = LoadLibraryW(path);
    if (hlog) {
        pf = GetProcAddress(hlog, "GetInterface");
        if (pf) g_logger = ((GetInterfaceFn)pf)();
    }

    /* 2. proj5_hook.dll -> hook exports. */
    build_dll_path(self, path, L"proj5_hook.dll");
    hhook = LoadLibraryW(path);
    if (hhook) {
        FARPROC s = GetProcAddress(hhook, "SetFunHuuk");
        FARPROC f = GetProcAddress(hhook, "RestoreFun");
        FARPROC h = GetProcAddress(hhook, "RestoreHuk");
        if (s && f && h) {
            SetFunHuukFn set_fun = (SetFunHuukFn)s;
            g_restore_fun = (RestoreFn)f;
            g_restore_huk = (RestoreFn)h;

            k32 = GetModuleHandleA("kernel32.dll");
            g_orig_win = (WinExecFn)GetProcAddress(k32, "WinExec");
            if (g_orig_win) {
                g_handle = set_fun((PVOID)g_orig_win, (PVOID)my_win_exec);
            }
        }
    }

    /* 3. The DLL installs the hook here; it does NOT invoke the hooked
     *    function itself. Triggers come from the caller (e.g. the demo exe
     *    calling WinExec), which then flows through my_win_exec and is logged.
     */

    /* 4. Live until DLL_PROCESS_DETACH. */
    while (!InterlockedCompareExchange(&g_stop, 0, 0)) Sleep(100);

    return 0;
}

/* ------------------------------------------------------------------ */
/* DLL entry point                                                     */
/* ------------------------------------------------------------------ */
__attribute__((dllexport))
BOOL WINAPI DllMain(HINSTANCE hDll, DWORD reason, LPVOID reserved) {
    (void)reserved;
    (void)hDll;
    switch (reason) {
    case DLL_PROCESS_ATTACH: {
        DWORD tid = 0;
        g_thread = CreateThread(NULL, 0, thread_proc, (LPVOID)hDll, 0, &tid);
        if (g_thread == NULL) return FALSE;
        break;
    }
    case DLL_PROCESS_DETACH:
        /* Signal the background thread to exit. We do NOT block on it here:
         * DllMain(DETACH) runs under the loader lock, and the thread's OS
         * teardown needs that very lock, so a wait would deadlock until
         * timeout. The thread only Sleep()s in its loop (kernel32), so it
         * notices the flag and exits on its own shortly after.
         *
         * Note: for a mid-process FreeLibrary and an eventually-natural process
         * exit the thread is expected to leave its loop; on a hard process exit
         * the OS reclaims it regardless. */
        InterlockedExchange(&g_stop, 1);

        /* Remove the hook: its trampoline points at my_win_exec, which lives
         * in this DLL image. Leaving it installed would make later WinExec
         * calls jump into unmapped memory after unload. This is safe to run
         * while the (sleeping) thread is away from the hook. */
        if (g_restore_fun && g_handle) {
            g_restore_fun(g_handle);
            g_handle = 0;
        }

        if (g_thread) {
            CloseHandle(g_thread);
            g_thread = NULL;
        }
        break;
    default:
        break;
    }
    return TRUE;
}