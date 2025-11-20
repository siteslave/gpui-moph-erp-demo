@echo off
REM Run script for nrefer-erp with Windows SDK path

REM Add Windows SDK bin path for fxc.exe
set PATH=%PATH%;C:\Program Files (x86)\Windows Kits\10\bin\10.0.19041.0\x64

REM Run the project
echo Running nrefer-erp...
cargo run

REM If cargo run fails, show error
if %ERRORLEVEL% NEQ 0 (
    echo.
    echo Failed to run with error code %ERRORLEVEL%
    pause
)
