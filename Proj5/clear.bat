@echo off
setlocal EnableExtensions EnableDelayedExpansion
pushd "%~dp0"

rem ============================================================
rem  clear.bat - safe cleanup of build artifacts only.
rem
rem  This version NEVER deletes source or configuration files,
rem  and it does NOT touch bin\ (built outputs are left as-is).
rem  It removes only:
rem    - <crate>\target\   (Cargo build + test output)
rem    - out_*.txt,        (diagnostics / debug artifacts)
rem      *.pdb, *.stackdump
rem
rem  Kept untouched: all src_*, src, bin, Cargo.* , build.rs,
rem  *.bat, README.md, .gitignore, env.* and any other
rem  source/config.
rem
rem  Usage:
rem    clear.bat        ask for confirmation
rem    clear.bat /y     clear without confirmation
rem ============================================================

set "ASSUME_YES=0"
if /I "%~1"=="/y"    set "ASSUME_YES=1"
if /I "%~1"=="-y"    set "ASSUME_YES=1"
if /I "%~1"=="--yes" set "ASSUME_YES=1"
if /I "%~1"=="yes"   set "ASSUME_YES=1"

echo [clear] Project: %CD%
echo [clear] Safe mode - removes ONLY build artifacts:
echo          - every Cargo target\ directory
echo          - out_*.txt, *.pdb, *.stackdump
echo [clear] bin\ and source/config files are never removed.
echo.

if "%ASSUME_YES%"=="1" goto :do_clear
set "ANSWER="
set /p "ANSWER=Delete build artifacts? [y/N] "
if /I not "%ANSWER%"=="y" goto :cancelled

:do_clear
set "REMOVED=0"

rem --- every Cargo target\ directory (top-level and inside each crate) ---
rem Note: for /d /r needs an explicit, non-empty root. We are already inside
rem %~dp0 after pushd, so recurse from ".". A bare ("") root is not handled
rem reliably by cmd and aborts with a parse error.
for /d /r "." %%T in (target) do (
    if exist "%%T" (
        echo   removing dir  %%T
        rmdir /s /q "%%T"
        set /a REMOVED+=1
    )
)

rem --- diagnostic / debug files anywhere below the project ---
rem for /r handles exactly one name set reliably, so use a loop per pattern.
for /r "." %%F in (out_*.txt) do if exist "%%F" ( del /f /q "%%F" & set /a REMOVED+=1 )
for /r "." %%F in (*.pdb)      do if exist "%%F" ( del /f /q "%%F" & set /a REMOVED+=1 )
for /r "." %%F in (*.stackdump) do if exist "%%F" ( del /f /q "%%F" & set /a REMOVED+=1 )

echo.
if not "!REMOVED!"=="0" echo [clear] Removed %REMOVED% build artifact(s).
if "!REMOVED!"=="0" echo [clear] Nothing to remove - already clean.
popd
endlocal & exit /b 0

:cancelled
echo [clear] Cancelled, nothing removed.
popd
endlocal & exit /b 1