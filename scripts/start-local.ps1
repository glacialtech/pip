# Prepare the local brain and natural speech, then launch the Rust Pip binary.
$ErrorActionPreference = 'Stop'
$projectRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$ownedOllama = $null
Push-Location -LiteralPath $projectRoot
try {
  Write-Host 'Preparing local Whisper and Kokoro speech...' -ForegroundColor Cyan
  & python scripts/audio/setup.py --tts
  if ($LASTEXITCODE -ne 0) { throw 'Local speech setup failed; see the error above.' }
  if (-not (Get-Command ollama -ErrorAction SilentlyContinue)) {
    throw 'Install Ollama from https://ollama.com, then retry this script.'
  }
  try { $null = Invoke-RestMethod -Uri 'http://127.0.0.1:11434/api/tags' -TimeoutSec 2 }
  catch {
    $ownedOllama = Start-Process -FilePath 'ollama' -ArgumentList 'serve' -WindowStyle Hidden -PassThru
    Start-Sleep -Seconds 2
  }
  $modelName = 'qwen2.5vl:7b'
  $cfgFile = Join-Path $env:APPDATA 'pip\config.json'
  if (Test-Path -LiteralPath $cfgFile) {
    try {
      $cfg = Get-Content -LiteralPath $cfgFile -Raw | ConvertFrom-Json
      if ($cfg.api.local.model) { $modelName = [string]$cfg.api.local.model }
    } catch {}
  }
  Write-Host "Preparing the local model: $modelName" -ForegroundColor Green
  & ollama pull $modelName
  if ($LASTEXITCODE -ne 0) { throw 'The local model could not be downloaded.' }

  $relExe = Join-Path $projectRoot 'src-tauri\target\release\pip.exe'
  if (Test-Path -LiteralPath $relExe) {
    & $relExe
  } else {
    & cargo run --release --manifest-path src-tauri/Cargo.toml
  }
} finally {
  if ($ownedOllama -and -not $ownedOllama.HasExited) {
    Stop-Process -Id $ownedOllama.Id -ErrorAction SilentlyContinue
  }
  Pop-Location
}
