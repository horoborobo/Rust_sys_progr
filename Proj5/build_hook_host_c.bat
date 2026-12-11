@echo off
setlocal EnableExtensions
pushd "%~dp0"

call "%~dp0env.bat"
if errorlevel 1 goto :env_fail

set "ACTION=%~1"
if "%ACTION%"=="" set "ACTION=build"

if /I "%ACTION%"=="debug" set "ACTION=build"
if /I "%ACTION%"=="build" goto :build
if /I "%ACTION%"=="release" goto :release
if /I "%ACTION%"=="clean" goto :clean
if /I "%ACTION%"=="help" goto :help
if /I "%ACTION%"=="--help" goto :help
if /I "%ACTION%"=="-h" goto :help

echo [hook_c] Unknown command: %ACTION%
echo.
goto :help

:build
echo [hook_c] Debug build...
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O0 -g -s -nostdlib -Wl,--entry,mainCRTStartup -o "%~dp0bin\src_hook_host_c.exe" "%~dp0src_hook_host_c\main.c" -lkernel32
if errorlevel 1 goto :finish
set "BUILD_CODE=%ERRORLEVEL%"
if exist "%~dp0src_hook\target\x86_64-pc-windows-gnu\release\proj5_hook.dll" (
    copy /y "%~dp0src_hook\target\x86_64-pc-windows-gnu\release\proj5_hook.dll" "%~dp0bin\proj5_hook.dll" >nul
) else (
    echo [hook_c] WARNING: proj5_hook.dll not built; build it first with: build_hook.bat release
)
goto :finish

:release
echo [hook_c] Release build...
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O2 -s -nostdlib -Wl,--entry,mainCRTStartup -o "%~dp0bin\src_hook_host_c.exe" "%~dp0src_hook_host_c\main.c" -lkernel32
if errorlevel 1 goto :finish
set "BUILD_CODE=%ERRORLEVEL%"
if exist "%~dp0src_hook\target\x86_64-pc-windows-gnu\release\proj5_hook.dll" (
    copy /y "%~dp0src_hook\target\x86_64-pc-windows-gnu\release\proj5_hook.dll" "%~dp0bin\proj5_hook.dll" >nul
) else (
    echo [hook_c] WARNING: proj5_hook.dll not built; build it first with: build_hook.bat release
)
goto :finish

:clean
echo [hook_c] Cleaning...
if exist "%~dp0bin\src_hook_host_c.exe" del "%~dp0bin\src_hook_host_c.exe"
goto :finish

:help
echo Usage: build_hook_host_c.bat [command]
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build
echo   clean     Remove bin\src_hook_host_c.exe
echo   help      Show this help
echo.
goto :finish

:finish
if not defined BUILD_CODE set "BUILD_CODE=%ERRORLEVEL%"
set "CODE=%BUILD_CODE%"
if "%CODE%"=="0" (
    echo.
    echo [hook_c] OK
) else (
    echo.
    echo [hook_c] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1