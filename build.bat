@echo off
REM Build script for nrefer-erp with Windows SDK path

REM Add Windows SDK bin path for fxc.exe
set PATH=%PATH%;C:\Program Files (x86)\Windows Kits\10\bin\10.0.19041.0\x64

REM Build the project
echo Building nrefer-erp...
cargo build %*

REM Check if build was successful
if %ERRORLEVEL% EQU 0 (
    echo.
    echo Build completed successfully!
    echo Run with: target\debug\nrefer-erp.exe
) else (
    echo.
    echo Build failed with error code %ERRORLEVEL%
)
