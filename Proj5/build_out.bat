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
if /I "%ACTION%"=="fmt"     goto :fmt
if /I "%ACTION%"=="clippy"  goto :clippy
if /I "%ACTION%"=="clean"   goto :clean
if /I "%ACTION%"=="doctor"  goto :doctor
if /I "%ACTION%"=="dll"     goto :dll
if /I "%ACTION%"=="help"    goto :help
if /I "%ACTION%"=="--help"  goto :help
if /I "%ACTION%"=="-h"      goto :help

echo [build_out] Unknown command: %ACTION%
echo.
goto :help

:build
echo [build_out] Debug build... (note: release-only artifact is clean WinAPI)
cargo build --verbose
goto :finish

:release
echo [build_out] Release build...
cargo build --release --verbose
goto :finish

:test
echo [build_out] Running tests (verbose)...
cargo test --verbose
goto :finish

:fmt
echo [build_out] Formatting sources...
cargo fmt --all
goto :finish

:clippy
echo [build_out] Running clippy (verbose)...
cargo clippy --all-targets --verbose
goto :finish

:clean
echo [build_out] Cleaning target directory...
cargo clean --verbose
goto :finish

:dll
set "DLL=target\x86_64-pc-windows-gnu\release\proj5.dll"
if exist "%DLL%" (
    echo [dll] %CD%\%DLL%
    for %%F in ("%DLL%") do echo [dll] size: %%~zF bytes
) else (
    echo [dll] not built yet, run: build_out.bat release
)
goto :finish

:doctor
echo [doctor] Rust + MinGW toolchain
echo.
where cargo
where rustc
where gcc
echo.
cargo --version
rustc --version
gcc --version | findstr /I "gcc"
echo.
echo [doctor] sysroot:
rustc --print sysroot
goto :finish

:help
echo Usage: build_out.bat [command]
echo.
echo Verbose build wrapper: shows all tool output.
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build
echo   test      Run tests
echo   fmt       Format sources with rustfmt
echo   clippy    Run clippy lints
echo   clean     Remove target directory
echo   dll       Show the built proj5.dll path and size
echo   doctor    Show toolchain paths and versions
echo   help      Show this help
echo.
echo This is a DLL project: there is no executable "run" command.
echo Use build_host_c_out.bat / build_host_rust_out.bat for the host EXEs.
echo.
goto :finish

:finish
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" (
    echo.
    echo [build_out] OK
) else (
    echo.
    echo [build_out] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1