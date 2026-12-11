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
if /I "%ACTION%"=="clean"   goto :clean
if /I "%ACTION%"=="dll"     goto :dll
if /I "%ACTION%"=="help"    goto :help
if /I "%ACTION%"=="--help"  goto :help
if /I "%ACTION%"=="-h"      goto :help

echo [hook_out] Unknown command: %ACTION%
echo.
goto :help

:build
echo [hook_out] Debug build^ (verbatim verbose cargo output follows):
cargo build --verbose --manifest-path "%~dp0src_hook\Cargo.toml"
goto :finish

:release
echo [hook_out] Release build^ (verbatim verbose cargo output follows):
cargo build --release --verbose --manifest-path "%~dp0src_hook\Cargo.toml"
goto :finish

:test
echo [hook_out] Running tests^ (verbatim verbose cargo output follows):
cargo test --verbose --manifest-path "%~dp0src_hook\Cargo.toml"
goto :finish

:fmt
echo [hook_out] Formatting sources^ (verbatim cargo output follows):
cargo fmt --all --manifest-path "%~dp0src_hook\Cargo.toml"
goto :finish

:clean
echo [hook_out] Cleaning target directory^ (verbatim verbose cargo output follows):
cargo clean --verbose --manifest-path "%~dp0src_hook\Cargo.toml"
goto :finish

:dll
set "DLL=%~dp0src_hook\target\x86_64-pc-windows-gnu\release\proj5_hook.dll"
if exist "%DLL%" (
    echo [dll] %DLL%
    for %%F in ("%DLL%") do echo [dll] size: %%~zF bytes
) else (
    echo [dll] not built yet, run: build_hook_out.bat release
)
goto :finish

:help
echo Usage: build_hook_out.bat [command]
echo.
echo Verbose wrapper: shows all cargo output verbatim.
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build (proj5_hook.dll)
echo   test      Run tests
echo   fmt       Format sources with rustfmt
echo   clean     Remove target directory
echo   dll       Show the built proj5_hook.dll path and size
echo   help      Show this help
echo.
goto :finish

:finish
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" (
    echo.
    echo [hook_out] OK
) else (
    echo.
    echo [hook_out] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1
