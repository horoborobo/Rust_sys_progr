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

echo [demo_rust_out] Unknown command: %ACTION%
echo.
goto :help

:build
echo [demo_rust_out] Debug build^ (verbatim cargo output follows):
cargo build --release --manifest-path "%~dp0src_demo_rust\Cargo.toml"
goto :copy

:release
echo [demo_rust_out] Release build^ (verbatim cargo output follows):
cargo build --release --manifest-path "%~dp0src_demo_rust\Cargo.toml"
goto :copy

:copy
if errorlevel 1 goto :finish
if not exist "%~dp0bin" mkdir "%~dp0bin"
copy /y "%~dp0src_demo_rust\target\x86_64-pc-windows-gnu\release\demo_rust.exe" "%~dp0bin\demo_rust.exe"
if errorlevel 1 goto :finish
echo [demo_rust_out] Written: bin\demo_rust.exe
goto :finish

:clean
echo [demo_rust_out] Cleaning...
cargo clean --manifest-path "%~dp0src_demo_rust\Cargo.toml"
if exist "%~dp0bin\demo_rust.exe" del "%~dp0bin\demo_rust.exe"
goto :finish

:help
echo Usage: build_demo_rust_out.bat [command]
echo.
echo Verbose wrapper: shows all cargo and copy output.
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build
echo   clean     Remove target and bin\demo_rust.exe
echo   help      Show this help
echo.
goto :finish

:finish
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" (
    echo.
    echo [demo_rust_out] OK
) else (
    echo.
    echo [demo_rust_out] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1