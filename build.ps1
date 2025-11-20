# Build script for nrefer-erp with Windows SDK path
# Usage: .\build.ps1 [--release]

param(
    [switch]$Release
)

# Add Windows SDK bin path for fxc.exe
$env:PATH += ";C:\Program Files (x86)\Windows Kits\10\bin\10.0.19041.0\x64"

# Build the project
Write-Host "Building nrefer-erp..." -ForegroundColor Cyan

if ($Release) {
    Write-Host "Building in RELEASE mode..." -ForegroundColor Yellow
    cargo build --release
} else {
    Write-Host "Building in DEV mode..." -ForegroundColor Yellow
    cargo build
}

# Check if build was successful
if ($LASTEXITCODE -eq 0) {
    Write-Host ""
    Write-Host "Build completed successfully!" -ForegroundColor Green

    if ($Release) {
        Write-Host "Run with: target\release\nrefer-erp.exe" -ForegroundColor Cyan
    } else {
        Write-Host "Run with: target\debug\nrefer-erp.exe" -ForegroundColor Cyan
    }
} else {
    Write-Host ""
    Write-Host "Build failed with error code $LASTEXITCODE" -ForegroundColor Red
    exit $LASTEXITCODE
}
