@echo off
rem ==========================================================================
rem  KiCad Engineering Desktop - Setup bauen
rem  1. baut das Programm (src-tauri, ohne es zu installieren)
rem  2. baut setup\KiCadEngineeringDesktop_Setup_<Version>_windows-x64.exe, in die das Programm eingebettet ist
rem  Voraussetzungen wie fuer build\build.cmd (Rust, C++ Build Tools).
rem ==========================================================================
setlocal
cd /d "%~dp0.."
set "P=pause"
if /I "%~1"=="/ohnepause" set "P=rem"

where cargo >nul 2>nul
if errorlevel 1 set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

rem Version aus src-tauri\tauri.conf.json
for /f "usebackq delims=" %%V in (`powershell -NoLogo -NoProfile -Command "(Get-Content -Raw 'src-tauri\tauri.conf.json' | ConvertFrom-Json).version"`) do set "VER=%%V"
if "%VER%"=="" (
    echo Die Version konnte nicht gelesen werden.
    %P%
    exit /b 1
)

rem gleiche Einstellungen wie build.cmd (C-Laufzeit fest eingebunden), gemeinsamer target-Ordner
set "RUSTFLAGS=-C target-feature=+crt-static"
set "CARGO_TARGET_DIR=%CD%\src-tauri\target"

echo Baue das Programm %VER% ...
pushd src-tauri
cargo build --release
if errorlevel 1 (
    popd
    echo FEHLER beim Bauen des Programms.
    %P%
    exit /b 1
)
popd

set "KED_APP_EXE=%CD%\src-tauri\target\release\kicad-engineering-desktop.exe"
set "KED_APP_VERSION=%VER%"
echo Baue das Setup ...
pushd setup
cargo build --release
if errorlevel 1 (
    popd
    echo FEHLER beim Bauen des Setups.
    %P%
    exit /b 1
)
popd

rem Dateiname mit Plattform: 64-Bit-Windows (Rust-Ziel x86_64-pc-windows-msvc)
rem fruehere Setups entfernen, damit im Ordner setup immer nur das neueste liegt
del /Q "setup\KiCadEngineeringDesktop_Setup_*.exe" >nul 2>nul
set "OUT=setup\KiCadEngineeringDesktop_Setup_%VER%_windows-x64.exe"
copy /Y "src-tauri\target\release\kicad-engineering-desktop-setup.exe" "%OUT%" >nul
if errorlevel 1 (
    echo Das Setup konnte nicht nach %OUT% kopiert werden.
    %P%
    exit /b 1
)
echo.
echo Fertig: %CD%\%OUT%
%P%
