# Build Instructions for nrefer-erp

## Prerequisites

- Rust toolchain (stable)
- Windows 10/11
- Windows SDK (for DirectX shader compiler `fxc.exe`)

## Setup Windows SDK Path

The project requires `fxc.exe` from Windows SDK. If you encounter the error "Failed to find fxc.exe", you need to add the Windows SDK bin directory to your PATH.

### Option 1: Use the provided build scripts (Recommended)

We've provided build scripts that automatically set the correct PATH:

**Using Batch Script:**
```batch
# Build only
build.bat

# Build and run
run.bat
```

**Using PowerShell Script:**
```powershell
# Build in dev mode
.\build.ps1

# Build in release mode
.\build.ps1 -Release
```

### Option 2: Set PATH manually for the current session

**PowerShell:**
```powershell
$env:PATH += ";C:\Program Files (x86)\Windows Kits\10\bin\10.0.19041.0\x64"
cargo build
```

**Command Prompt:**
```batch
set PATH=%PATH%;C:\Program Files (x86)\Windows Kits\10\bin\10.0.19041.0\x64
cargo build
```

### Option 3: Add to System Environment Variables (Permanent)

1. Open System Properties → Environment Variables
2. Edit the `Path` variable under User or System variables
3. Add: `C:\Program Files (x86)\Windows Kits\10\bin\10.0.19041.0\x64`
4. Restart your terminal/IDE

**Note:** Your Windows SDK version might be different. To find your fxc.exe path:

```powershell
Get-ChildItem -Path "C:\Program Files (x86)\Windows Kits" -Recurse -Filter "fxc.exe" -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
```

## Building the Project

### Development Build (Debug)

```bash
cargo build
```

Output: `target\debug\nrefer-erp.exe`

### Release Build (Optimized)

```bash
cargo build --release
```

Output: `target\release\nrefer-erp.exe`

## Running the Project

### Development Mode

```bash
cargo run
```

Or run the executable directly:
```bash
target\debug\nrefer-erp.exe
```

### Release Mode

```bash
cargo run --release
```

Or run the executable directly:
```bash
target\release\nrefer-erp.exe
```

## Build Profiles

The project uses custom build profiles defined in `Cargo.toml`:

- **dev**: Optimized for development with `opt-level = 1` for faster iteration
- **release**: Fully optimized with LTO and stripped symbols for production

## Troubleshooting

### Error: "Failed to find fxc.exe"

Make sure Windows SDK is installed and the bin directory is in your PATH. See "Setup Windows SDK Path" above.

### Error: "Access is denied" when building

The executable is currently running. Close all instances of `nrefer-erp.exe` before building.

### Slow compile times

The first build will be slow as it compiles all dependencies. Subsequent builds will be much faster due to incremental compilation.

## Dependencies

Key dependencies include:
- **gpui**: UI framework (uses DirectX on Windows, requires fxc.exe)
- **sqlx**: MySQL database connectivity
- **reqwest**: HTTP client for API calls
- **tokio**: Async runtime
- **serde/serde_json**: Serialization
- **aes-gcm**: Encryption for config files

For a complete list, see `Cargo.toml`.

## Development Tips

1. Use `cargo check` for fast syntax checking without building
2. Use `cargo clippy` for linting
3. Use `cargo fmt` to format code
4. The dev build includes debug symbols for better error messages
5. Use the provided `run.bat` or `build.ps1` scripts to avoid PATH issues