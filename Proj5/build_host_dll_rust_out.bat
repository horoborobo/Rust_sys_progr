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
if /I "%ACTION%"=="help"    goto :help
if /I "%ACTION%"=="--help"  goto :help
if /I "%ACTION%"=="-h"      goto :help

echo [host_dll_rust_out] Unknown command: %ACTION%
echo.
goto :help

:build
echo [host_dll_rust_out] Debug build^ (verbatim cargo output follows):
cargo build --manifest-path "%~dp0src_host_dll_rust\Cargo.toml"
goto :finish

:release
echo [host_dll_rust_out] Release build^ (verbatim cargo output follows):
cargo build --release --manifest-path "%~dp0src_host_dll_rust\Cargo.toml"
if errorlevel 1 goto :finish
if not exist "%~dp0bin" mkdir "%~dp0bin"
copy /y "%~dp0src_host_dll_rust\target\x86_64-pc-windows-gnu\release\host_dll_rust.dll" "%~dp0bin\host_dll_rust.dll"
if errorlevel 1 goto :finish
echo [host_dll_rust_out] Written: bin\host_dll_rust.dll
goto :finish

:test
echo [host_dll_rust_out] Running tests^ (verbatim cargo output follows):
cargo test --manifest-path "%~dp0src_host_dll_rust\Cargo.toml"
goto :finish

:clean
echo [host_dll_rust_out] Cleaning...
cargo clean --manifest-path "%~dp0src_host_dll_rust\Cargo.toml"
if exist "%~dp0bin\host_dll_rust.dll" del "%~dp0bin\host_dll_rust.dll"
goto :finish

:help
echo Usage: build_host_dll_rust_out.bat [command]
echo.
echo Verbose wrapper: shows all cargo and copy output.
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build and copy host_dll_rust.dll to bin\
echo   test      Run tests
echo   clean     Remove target and bin\host_dll_rust.dll
echo   help      Show this help
echo.
goto :finish

:finish
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" (
    echo.
    echo [host_dll_rust_out] OK
) else (
    echo.
    echo [host_dll_rust_out] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1