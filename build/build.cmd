@echo off
rem ==========================================================================
rem  KiCad Engineering Desktop (Tauri) - Programm bauen
rem  Erzeugt "KiCad Engineering Desktop.exe" im Ordner darueber (Repository-Ordner).
rem
rem  Einmalig vorher installieren (siehe README, Abschnitt "Tauri-Oberflaeche"):
rem   1. Microsoft C++ Build Tools ("Desktopentwicklung mit C++")
rem   2. Rust (rustup-init.exe von https://rustup.rs)
rem  Beim ersten Bau werden die Rust-Pakete aus dem Internet geladen (einige Minuten).
rem  Danach laeuft die .exe auf jedem Windows 10/11 ohne weitere Installation.
rem ==========================================================================
setlocal
rem Arbeitsordner: Repository-Ordner (eine Ebene ueber diesem build-Ordner)
cd /d "%~dp0.."

rem Optionen:
rem  /warten       wartet bis zu 60 s, bis das Programm beendet ist (Einstellungen -> im eigenen Fenster bauen)
rem  /neustart     startet nach erfolgreichem Bau die neue Version
rem  /imlaufenden  Bau aus dem laufenden Programm heraus: die laufende .exe wird umbenannt und ersetzt,
rem                die neue Version gilt nach dem naechsten Start
rem  /ohnepause    keine Pause am Ende/bei Fehlern (Ausgabe erscheint im Programm)
set "WAIT=0"
set "RESTART=0"
set "RUNNING_OK=0"
set "P=pause"
for %%A in (%*) do (
    if /I "%%~A"=="/warten" set "WAIT=1"
    if /I "%%~A"=="/neustart" set "RESTART=1"
    if /I "%%~A"=="/imlaufenden" set "RUNNING_OK=1"
    if /I "%%~A"=="/ohnepause" set "P=rem"
)

where cargo >nul 2>nul
if errorlevel 1 (
    if exist "%USERPROFILE%\.cargo\bin\cargo.exe" (
        set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
    ) else (
        echo Rust ist nicht installiert ^(cargo.exe fehlt^).
        echo Bitte zuerst die Microsoft C++ Build Tools und Rust installieren: https://rustup.rs
        %P%
        exit /b 1
    )
)

set "OUT=KiCad Engineering Desktop.exe"
set "ALT=KiCad Engineering Desktop.alt.exe"
if exist "%ALT%" del /f /q "%ALT%" >nul 2>nul
set /a TRIES=0
if "%RUNNING_OK%"=="1" goto build_start
:waitloop
tasklist /FI "IMAGENAME eq %OUT%" 2>nul | find /I "%OUT%" >nul
if not errorlevel 1 (
    if "%WAIT%"=="1" if %TRIES% LSS 60 (
        if %TRIES%==0 echo Warte, bis das Programm beendet ist ...
        set /a TRIES+=1
        timeout /t 1 /nobreak >nul
        goto waitloop
    )
    echo Das Programm laeuft noch. Bitte zuerst schliessen.
    %P%
    exit /b 1
)

:build_start
powershell -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0version.ps1" -Mode Prepare
if errorlevel 1 (
    echo Die Versionsnummer konnte nicht ermittelt werden.
    %P%
    exit /b 1
)

echo Baue "%OUT%" ... ^(der erste Bau dauert einige Minuten^)
rem C-Laufzeit (VC++) fest in die .exe einbinden: auf dem Ziel-PC ist kein "Visual C++ Redistributable" noetig
set "RUSTFLAGS=-C target-feature=+crt-static"
pushd src-tauri
cargo build --release
if errorlevel 1 (
    popd
    echo.
    echo FEHLER beim Bauen. Die Meldungen stehen oben.
    %P%
    exit /b 1
)
popd
rem eine laufende .exe laesst sich nicht ueberschreiben, aber umbenennen
if exist "%OUT%" move /Y "%OUT%" "%ALT%" >nul 2>nul
copy /Y "src-tauri\target\release\kicad-engineering-desktop.exe" "%OUT%" >nul
if errorlevel 1 (
    echo Die .exe konnte nicht kopiert werden.
    %P%
    exit /b 1
)
powershell -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0version.ps1" -Mode Done
echo.
echo Fertig: %CD%\%OUT%
if "%RESTART%"=="1" (
    echo Die neue Version wird gestartet ...
    start "" "%CD%\%OUT%"
    timeout /t 3 /nobreak >nul
    exit /b 0
)
if exist "%ALT%" del /f /q "%ALT%" >nul 2>nul
%P%
