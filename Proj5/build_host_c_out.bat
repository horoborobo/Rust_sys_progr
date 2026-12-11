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

echo [host_c_out] Unknown command: %ACTION%
echo.
goto :help

:build
echo [host_c_out] Debug build (showing all gcc/compiler output)...
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O0 -g -s -nostdlib -Wl,--entry,mainCRTStartup -o "%~dp0bin\host_c.exe" "%~dp0src_host_c\main.c" -lkernel32
if errorlevel 1 goto :finish
rem Save the gcc result BEFORE copying, so a missing DLL config does not
rem turn a successful compile into a failure.
set "BUILD_CODE=%ERRORLEVEL%"
echo [host_c_out] Copying proj5.dll to bin\...
if exist "%~dp0target\x86_64-pc-windows-gnu\debug\proj5.dll" (
    copy /y "%~dp0target\x86_64-pc-windows-gnu\debug\proj5.dll" "%~dp0bin\proj5.dll"
) else if exist "%~dp0target\x86_64-pc-windows-gnu\release\proj5.dll" (
    copy /y "%~dp0target\x86_64-pc-windows-gnu\release\proj5.dll" "%~dp0bin\proj5.dll"
) else (
    echo [host_c_out] WARNING: proj5.dll not built; build it first with: build_out.bat release
)
goto :finish

:release
echo [host_c_out] Release build (showing all gcc/compiler output)...
if not exist "%~dp0bin" mkdir "%~dp0bin"
gcc -O2 -s -nostdlib -Wl,--entry,mainCRTStartup -o "%~dp0bin\host_c.exe" "%~dp0src_host_c\main.c" -lkernel32
if errorlevel 1 goto :finish
rem Save the gcc result BEFORE copying, so a missing DLL config does not
rem turn a successful compile into a failure.
set "BUILD_CODE=%ERRORLEVEL%"
echo [host_c_out] Copying proj5.dll to bin\...
if exist "%~dp0target\x86_64-pc-windows-gnu\release\proj5.dll" (
    copy /y "%~dp0target\x86_64-pc-windows-gnu\release\proj5.dll" "%~dp0bin\proj5.dll"
) else (
    echo [host_c_out] WARNING: release proj5.dll not built; build it first with: build_out.bat release
)
goto :finish

:clean
echo [host_c_out] Cleaning...
if exist "%~dp0bin\host_c.exe" del "%~dp0bin\host_c.exe"
goto :finish

:help
echo Usage: build_host_c_out.bat [command]
echo.
echo Verbose wrapper: shows all gcc/compiler and copy output.
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build
echo   clean     Remove bin\host_c.exe
echo   help      Show this help
echo.
echo Note: build proj5.dll first with: build_out.bat release
echo.
goto :finish

:finish
if not defined BUILD_CODE set "BUILD_CODE=%ERRORLEVEL%"
set "CODE=%BUILD_CODE%"
if "%CODE%"=="0" (
    echo.
    echo [host_c_out] OK
) else (
    echo.
    echo [host_c_out] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1