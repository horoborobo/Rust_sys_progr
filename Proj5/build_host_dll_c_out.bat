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
if /I "%ACTION%"=="help"    goto :help
if /I "%ACTION%"=="--help"  goto :help
if /I "%ACTION%"=="-h"      goto :help

echo [host_dll_c_out] Unknown command: %ACTION%
echo.
goto :help

:build
echo [host_dll_c_out] Debug build^ (verbatim gcc output follows):
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O0 -g -s -nostdlib -Wl,--entry,DllMain -shared -o "%~dp0bin\host_dll_c.dll" "%~dp0src_host_dll_c\main.c" -lkernel32
if errorlevel 1 goto :finish
echo [host_dll_c_out] Written: bin\host_dll_c.dll
goto :finish

:release
echo [host_dll_c_out] Release build^ (verbatim gcc output follows):
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O2 -s -nostdlib -Wl,--entry,DllMain -shared -o "%~dp0bin\host_dll_c.dll" "%~dp0src_host_dll_c\main.c" -lkernel32
if errorlevel 1 goto :finish
echo [host_dll_c_out] Written: bin\host_dll_c.dll
goto :finish

:clean
echo [host_dll_c_out] Cleaning...
if exist "%~dp0bin\host_dll_c.dll" del "%~dp0bin\host_dll_c.dll"
goto :finish

:help
echo Usage: build_host_dll_c_out.bat [command]
echo.
echo Verbose wrapper: shows all gcc output.
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build and copy host_dll_c.dll to bin\
echo   clean     Remove bin\host_dll_c.dll
echo   help      Show this help
echo.
goto :finish

:finish
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" (
    echo.
    echo [host_dll_c_out] OK
) else (
    echo.
    echo [host_dll_c_out] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1