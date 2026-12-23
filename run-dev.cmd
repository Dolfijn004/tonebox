@echo off
rem Starts the local Tonebox dev build with its data inside this fork (dev-data).
rem The normal Tonebox (%APPDATA%\tonebox) is not read or written.
setlocal
set "ROOT=%~dp0"
if "%ROOT:~-1%"=="\" set "ROOT=%ROOT:~0,-1%"
set "TONEBOX_DATA_DIR=%ROOT%\dev-data"
if not exist "%TONEBOX_DATA_DIR%" mkdir "%TONEBOX_DATA_DIR%"

set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if not exist "%ROOT%\target\release\tonebox.exe" (
    echo Building Tonebox dev build...
    cargo build --release --manifest-path "%ROOT%\Cargo.toml"
    if errorlevel 1 exit /b 1
)
echo Starting Tonebox dev build. Data folder: %TONEBOX_DATA_DIR%
echo Args: %*
"%ROOT%\target\release\tonebox.exe" %*
