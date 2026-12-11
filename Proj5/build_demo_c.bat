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

echo [demo_c] Unknown command: %ACTION%
echo.
goto :help

:build
echo [demo_c] Debug build...
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O0 -g -s -nostdlib -Wl,--entry,mainCRTStartup -o "%~dp0bin\demo_c.exe" "%~dp0src_demo_c\main.c" -lkernel32
if errorlevel 1 goto :finish
echo [demo_c] Written: bin\demo_c.exe
goto :finish

:release
echo [demo_c] Release build...
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O2 -s -nostdlib -Wl,--entry,mainCRTStartup -o "%~dp0bin\demo_c.exe" "%~dp0src_demo_c\main.c" -lkernel32
if errorlevel 1 goto :finish
echo [demo_c] Written: bin\demo_c.exe
goto :finish

:clean
echo [demo_c] Cleaning...
if exist "%~dp0bin\demo_c.exe" del "%~dp0bin\demo_c.exe"
goto :finish

:help
echo Usage: build_demo_c.bat [command]
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build
echo   clean     Remove bin\demo_c.exe
echo   help      Show this help
echo.
goto :finish

:finish
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" (
    echo.
    echo [demo_c] OK
) else (
    echo.
    echo [demo_c] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1