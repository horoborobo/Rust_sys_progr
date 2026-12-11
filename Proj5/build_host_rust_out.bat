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

echo [host_rust_out] Unknown command: %ACTION%
echo.
goto :help

:build
echo [host_rust_out] Debug build (showing all cargo output)...
cargo build --release --verbose --manifest-path "%~dp0src_host_rust\Cargo.toml"
goto :copy

:release
echo [host_rust_out] Release build (showing all cargo output)...
cargo build --release --verbose --manifest-path "%~dp0src_host_rust\Cargo.toml"
goto :copy

:copy
if errorlevel 1 goto :finish
set "BUILD_CODE=%ERRORLEVEL%"
if not exist "%~dp0bin" mkdir "%~dp0bin"
echo [host_rust_out] Copying host_rust.exe and proj5.dll to bin\...
copy /y "%~dp0src_host_rust\target\x86_64-pc-windows-gnu\release\host_rust.exe" "%~dp0bin\host_rust.exe"
if exist "%~dp0target\x86_64-pc-windows-gnu\release\proj5.dll" (
    copy /y "%~dp0target\x86_64-pc-windows-gnu\release\proj5.dll" "%~dp0bin\proj5.dll"
) else (
    echo [host_rust_out] WARNING: release proj5.dll not built; build it first with: build_out.bat release
)
goto :finish

:clean
echo [host_rust_out] Cleaning...
cargo clean --manifest-path "%~dp0src_host_rust\Cargo.toml"
if exist "%~dp0bin\host_rust.exe" del "%~dp0bin\host_rust.exe"
goto :finish

:help
echo Usage: build_host_rust_out.bat [command]
echo.
echo Verbose wrapper: shows all cargo and copy output.
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build
echo   clean     Remove target and bin\host_rust.exe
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
    echo [host_rust_out] OK
) else (
    echo.
    echo [host_rust_out] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1