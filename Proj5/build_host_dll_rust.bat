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
if /I "%ACTION%"=="test"    goto :test
if /I "%ACTION%"=="clean"   goto :clean
if /I "%ACTION%"=="dll"     goto :dll
if /I "%ACTION%"=="help"    goto :help
if /I "%ACTION%"=="--help"  goto :help
if /I "%ACTION%"=="-h"      goto :help

echo [host_dll_rust] Unknown command: %ACTION%
echo.
goto :help

:build
echo [host_dll_rust] Debug build...
cargo build --manifest-path "%~dp0src_host_dll_rust\Cargo.toml"
goto :skipcopy

:release
echo [host_dll_rust] Release build...
cargo build --release --manifest-path "%~dp0src_host_dll_rust\Cargo.toml"
if errorlevel 1 goto :finish
if not exist "%~dp0bin" mkdir "%~dp0bin"
copy /y "%~dp0src_host_dll_rust\target\x86_64-pc-windows-gnu\release\host_dll_rust.dll" "%~dp0bin\host_dll_rust.dll" >nul
if errorlevel 1 goto :finish
echo [host_dll_rust] Written: bin\host_dll_rust.dll
goto :finish

:skipcopy
if errorlevel 1 goto :finish
echo [host_dll_rust] Note: debug build does not copy DLL; use 'release'.
goto :finish

:test
echo [host_dll_rust] Running tests...
cargo test --manifest-path "%~dp0src_host_dll_rust\Cargo.toml"
goto :finish

:clean
echo [host_dll_rust] Cleaning...
cargo clean --manifest-path "%~dp0src_host_dll_rust\Cargo.toml"
if exist "%~dp0bin\host_dll_rust.dll" del "%~dp0bin\host_dll_rust.dll"
goto :finish

:dll
set "DLL=%~dp0bin\host_dll_rust.dll"
if exist "%DLL%" (
    echo [host_dll_rust] %DLL%
    for %%F in ("%DLL%") do echo [host_dll_rust] size: %%~zF bytes
) else (
    echo [host_dll_rust] not built yet, run: build_host_dll_rust.bat release
)
goto :finish

:help
echo Usage: build_host_dll_rust.bat [command]
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build and copy host_dll_rust.dll to bin\
echo   test      Run tests
echo   clean     Remove target and bin\host_dll_rust.dll
echo   dll       Show the built host_dll_rust.dll path and size
echo   help      Show this help
echo.
goto :finish

:finish
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" (
    echo.
    echo [host_dll_rust] OK
) else (
    echo.
    echo [host_dll_rust] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1