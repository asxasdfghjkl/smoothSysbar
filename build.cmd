@echo off
setlocal
cd /d "%~dp0"

cargo build --release --locked -p smooth-shell
if errorlevel 1 exit /b %errorlevel%

if not exist dist mkdir dist
copy /y target\release\smooth.exe dist\smooth.exe >nul
if errorlevel 1 exit /b %errorlevel%

echo Built dist\smooth.exe
endlocal
