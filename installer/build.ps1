$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $here
$out  = Join-Path $here 'Pip-Setup.exe'

$cargo = Get-Command cargo.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $cargo) {
  $candidate = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
  if (Test-Path $candidate) { $cargo = $candidate }
}
if (-not $cargo) {
  throw "Rust cargo.exe not found. Install Rust via rustup."
}

$nativeManifest = Join-Path $root 'rust\pip-native\Cargo.toml'
if (Test-Path $nativeManifest) {
  Write-Host "Compiling pip-native.exe (Rust)..." -ForegroundColor Cyan
  & $cargo build --release --manifest-path $nativeManifest
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $nativeBin = Join-Path $root 'rust\pip-native\target\release\pip-native.exe'
  Copy-Item $nativeBin (Join-Path $root 'scripts\pip-native.exe') -Force
}

$setupManifest = Join-Path $here 'Cargo.toml'
Write-Host "Compiling Pip-Setup.exe (Rust)..." -ForegroundColor Cyan
& $cargo build --release --manifest-path $setupManifest
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$builtExe = Join-Path $here 'target\release\Pip-Setup.exe'
Copy-Item $builtExe $out -Force

$size = [math]::Round((Get-Item $out).Length / 1KB, 1)
Write-Host "Built $out ($size KB)" -ForegroundColor Green
