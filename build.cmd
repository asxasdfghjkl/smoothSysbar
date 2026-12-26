@echo off
setlocal
cd /d "%~dp0"

set "WAS_RUNNING="
tasklist /FI "IMAGENAME eq smooth.exe" /NH 2>nul | find /I "smooth.exe" >nul
if not errorlevel 1 (
    set "WAS_RUNNING=1"
    taskkill /IM smooth.exe /F >nul 2>&1
    for /l %%i in (1,1,50) do (
        tasklist /FI "IMAGENAME eq smooth.exe" /NH 2>nul | find /I "smooth.exe" >nul
        if errorlevel 1 goto :stopped
        ping -n 2 127.0.0.1 >nul
    )
    echo Failed to stop smooth.exe
    exit /b 1
)
:stopped

set "VERSION="
for /f "usebackq delims=" %%v in (`powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\bump-version.ps1"`) do set "VERSION=%%v"
if not defined VERSION (
    echo Failed to bump version in Cargo.toml
    exit /b 1
)
echo Building Smooth v%VERSION%

cargo build --release -p smooth-shell
if errorlevel 1 exit /b %errorlevel%

if not exist dist mkdir dist
copy /y target\release\smooth.exe dist\smooth.exe >nul
if errorlevel 1 exit /b %errorlevel%

set "LAN=D:\LanShare"
if not exist "%LAN%" mkdir "%LAN%"
copy /y dist\smooth.exe "%LAN%\Smooth-v%VERSION%.exe" >nul
if errorlevel 1 exit /b %errorlevel%
for %%f in ("%LAN%\Smooth-v*.exe") do if /I not "%%~nxf"=="Smooth-v%VERSION%.exe" del "%%f"

echo Built dist\smooth.exe and %LAN%\Smooth-v%VERSION%.exe

if defined WAS_RUNNING (
    start "" "dist\smooth.exe"
)

endlocal
