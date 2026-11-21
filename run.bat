@echo off
setlocal
set "PATH=%USERPROFILE%\.cargo\bin;C:\msys64\ucrt64\bin;%PATH%"
cd /d "%~dp0"
cargo run
if errorlevel 1 pause
