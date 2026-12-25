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

cargo build --release --locked -p smooth-shell
if errorlevel 1 exit /b %errorlevel%

if not exist dist mkdir dist
copy /y target\release\smooth.exe dist\smooth.exe >nul
if errorlevel 1 exit /b %errorlevel%

echo Built dist\smooth.exe

if defined WAS_RUNNING (
    start "" "dist\smooth.exe"
)

endlocal
