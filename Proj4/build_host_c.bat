@echo off
setlocal EnableExtensions
pushd "%~dp0"

call "%~dp0env.bat"
if errorlevel 1 goto :env_fail

set "ACTION=%~1"
if "%ACTION%"==" " set "ACTION=build"

if /I "%ACTION%"=="debug" set "ACTION=build"
if /I "%ACTION%"=="build" goto :build
if /I "%ACTION%"=="release" goto :release
if /I "%ACTION%"=="clean" goto :clean
if /I "%ACTION%"=="help" goto :help
if /I "%ACTION%"=="--help" goto :help
if /I "%ACTION%"=="-h" goto :help

echo [host_c] Unknown command: %ACTION%
echo.
goto :help

:build
echo [host_c] Debug build...
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O0 -g -s -nostdlib -Wl,--entry,mainCRTStartup -o "%~dp0bin\host_c.exe" "%~dp0src_host_c\main.c" -lkernel32
if errorlevel 1 goto :finish
copy /y "%~dp0target\x86_64-pc-windows-gnu\debug\proj4.dll" "%~dp0bin\proj4.dll" >nul
goto :finish

:release
echo [host_c] Release build...
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O2 -s -nostdlib -Wl,--entry,mainCRTStartup -o "%~dp0bin\host_c.exe" "%~dp0src_host_c\main.c" -lkernel32
if errorlevel 1 goto :finish
copy /y "%~dp0target\x86_64-pc-windows-gnu\release\proj4.dll" "%~dp0bin\proj4.dll" >nul
goto :finish

:clean
echo [host_c] Cleaning...
if exist "%~dp0bin\host_c.exe" del "%~dp0bin\host_c.exe"
goto :finish

:help
echo Usage: build_host_c.bat [command]
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build
echo   clean     Remove bin\host_c.exe
echo   help      Show this help
echo.
goto :finish

:finish
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" (
    echo.
    echo [host_c] OK
) else (
    echo.
    echo [host_c] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1
