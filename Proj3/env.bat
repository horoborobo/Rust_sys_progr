@echo off
rem ============================================================
rem  env.bat - configure Rust + MinGW for this project
rem  Usage: call env.bat
rem
rem  Toolchain paths are resolved in this order:
rem    1. RUST_HOME / MINGW_HOME already set in the environment
rem    2. optional env.local.bat next to this file
rem    3. defaults below
rem
rem  Project paths are not hardcoded: build.bat and clear.bat use
rem  %~dp0, so the project can be moved or copied anywhere.
rem ============================================================

if exist "%~dp0env.local.bat" call "%~dp0env.local.bat"

if not defined RUST_HOME  set "RUST_HOME=C:\tools\rust"
if not defined MINGW_HOME set "MINGW_HOME=C:\tools\MinGW"

if not exist "%RUST_HOME%\bin\cargo.exe" (
    echo [env] ERROR: cargo.exe not found in "%RUST_HOME%\bin"
    exit /b 1
)

if not exist "%RUST_HOME%\bin\rustc.exe" (
    echo [env] ERROR: rustc.exe not found in "%RUST_HOME%\bin"
    exit /b 1
)

if not exist "%MINGW_HOME%\bin\gcc.exe" (
    echo [env] ERROR: gcc.exe not found in "%MINGW_HOME%\bin"
    exit /b 1
)

set "PATH=%RUST_HOME%\bin;%MINGW_HOME%\bin;%PATH%"

rem Make the linker explicit for Cargo even if PATH changes later.
set "CC=%MINGW_HOME%\bin\gcc.exe"
set "CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=%MINGW_HOME%\bin\gcc.exe"

rem Helpful defaults.
set "RUST_BACKTRACE=1"

exit /b 0
