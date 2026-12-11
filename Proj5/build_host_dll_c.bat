@echo off
setlocal EnableExtensions
pushd "%~dp0"

call "%~dp0env.bat"
if errorlevel 1 goto :env_fail

set "ACTION=%~1"
if "%ACTION%"=="" set "ACTION=build"

if /I "%ACTION%"=="debug"   set "ACTION=build"
if /I "%ACTION%"=="build"   goto :build
if /I "%ACTION%"=="release" goto :release
if /I "%ACTION%"=="clean"   goto :clean
if /I "%ACTION%"=="dll"     goto :dll
if /I "%ACTION%"=="help"    goto :help
if /I "%ACTION%"=="--help"  goto :help
if /I "%ACTION%"=="-h"      goto :help

echo [host_dll_c] Unknown command: %ACTION%
echo.
goto :help

:build
echo [host_dll_c] Debug build...
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O0 -g -s -nostdlib -Wl,--entry,DllMain -shared -o "%~dp0bin\host_dll_c.dll" "%~dp0src_host_dll_c\main.c" -lkernel32
if errorlevel 1 goto :finish
echo [host_dll_c] Written: bin\host_dll_c.dll
goto :finish

:release
echo [host_dll_c] Release build...
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O2 -s -nostdlib -Wl,--entry,DllMain -shared -o "%~dp0bin\host_dll_c.dll" "%~dp0src_host_dll_c\main.c" -lkernel32
if errorlevel 1 goto :finish
echo [host_dll_c] Written: bin\host_dll_c.dll
goto :finish

:clean
echo [host_dll_c] Cleaning...
if exist "%~dp0bin\host_dll_c.dll" del "%~dp0bin\host_dll_c.dll"
goto :finish

:dll
set "DLL=%~dp0bin\host_dll_c.dll"
if exist "%DLL%" (
    echo [host_dll_c] %DLL%
    for %%F in ("%DLL%") do echo [host_dll_c] size: %%~zF bytes
) else (
    echo [host_dll_c] not built yet, run: build_host_dll_c.bat release
)
goto :finish

:help
echo Usage: build_host_dll_c.bat [command]
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build and copy host_dll_c.dll to bin\
echo   clean     Remove bin\host_dll_c.dll
echo   dll       Show the built host_dll_c.dll path and size
echo   help      Show this help
echo.
goto :finish

:finish
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" (
    echo.
    echo [host_dll_c] OK
) else (
    echo.
    echo [host_dll_c] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1