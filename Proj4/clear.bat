@echo off
rem ============================================================
rem  clear.bat - remove build artifacts and any other files that
rem  are not required source code or configuration.
rem
rem  Usage:
rem    clear.bat        ask for confirmation
rem    clear.bat /y     clear without confirmation
rem ============================================================
setlocal EnableExtensions EnableDelayedExpansion
pushd "%~dp0"

set "ASSUME_YES=0"
if /I "%~1"=="/y"    set "ASSUME_YES=1"
if /I "%~1"=="-y"    set "ASSUME_YES=1"
if /I "%~1"=="--yes" set "ASSUME_YES=1"
if /I "%~1"=="yes"   set "ASSUME_YES=1"

echo [clear] Project: %CD%
echo [clear] Keeps only source and configuration:
echo          dirs : src, tests, examples, benches, .cargo, .git, .vscode
echo          files: Cargo.toml, Cargo.lock, build.rs, *.bat, .gitignore, README.md,
echo                 rust-toolchain.toml, rustfmt.toml, clippy.toml
echo.

if "%ASSUME_YES%"=="1" goto :do_clear
set "ANSWER="
set /p "ANSWER=Delete everything else? [y/N] "
if /I not "%ANSWER%"=="y" goto :cancelled

:do_clear
set "REMOVED=0"
for /f "delims=" %%E in ('dir /a /b') do (
    set "NAME=%%E"
    set "KEEP=0"
    for %%D in (src tests examples benches .cargo .git .vscode) do (
        if /I "!NAME!"=="%%D" set "KEEP=1"
    )
    for %%F in (Cargo.toml Cargo.lock build.rs build.bat env.bat env.local.bat clear.bat .gitignore README.md rust-toolchain.toml rustfmt.toml clippy.toml) do (
        if /I "!NAME!"=="%%F" set "KEEP=1"
    )
    if "!KEEP!"=="0" (
        if exist "%%E\" (
            echo   removing dir  %%E
            rmdir /s /q "%%E"
        ) else (
            echo   removing file %%E
            del /f /q "%%E" 2>nul
        )
        set /a REMOVED+=1
    )
)

echo.
echo [clear] Removed entries: !REMOVED!
popd
endlocal & exit /b 0

:cancelled
echo [clear] Cancelled, nothing removed.
popd
endlocal & exit /b 1
