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

echo [host_rust] Unknown command: %ACTION%
echo.
goto :help

:build
echo [host_rust] Debug build...
cargo build --release --manifest-path "%~dp0src_host_rust\Cargo.toml"
goto :copy

:release
echo [host_rust] Release build...
cargo build --release --manifest-path "%~dp0src_host_rust\Cargo.toml"
goto :copy

:copy
if errorlevel 1 goto :finish
if not exist "%~dp0bin" mkdir "%~dp0bin"
copy /y "%~dp0src_host_rust\target\x86_64-pc-windows-gnu\release\host_rust.exe" "%~dp0bin\host_rust.exe" >nul
copy /y "%~dp0target\x86_64-pc-windows-gnu\release\proj4.dll" "%~dp0bin\proj4.dll" >nul
goto :finish

:clean
echo [host_rust] Cleaning...
cargo clean --manifest-path "%~dp0src_host_rust\Cargo.toml"
if exist "%~dp0bin\host_rust.exe" del "%~dp0bin\host_rust.exe"
goto :finish

:help
echo Usage: build_host_rust.bat [command]
echo.
echo Commands:
echo   build     Debug build (default)
echo   release   Release build
echo   clean     Remove target and bin\host_rust.exe
echo   help      Show this help
echo.
goto :finish

:finish
set "CODE=%ERRORLEVEL%"
if "%CODE%""=="0" (
    echo.
    echo [host_rust] OK
) else (
    echo.
    echo [host_rust] FAILED, exit code %CODE%
)
popd
endlocal & exit /b %CODE%

:env_fail
popd
endlocal & exit /b 1
