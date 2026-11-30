#Requires -Version 5
$ErrorActionPreference = 'Stop'

$Repo = 'glacialtech/pip'
$Asset = 'Pip-windows-x64.zip'
$Url = "https://github.com/$Repo/releases/latest/download/$Asset"
$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Pip'

$IncludeOllama = $false
if ($env:PIP_WITH_OLLAMA -match '^(1|true|yes|y)$') {
  $IncludeOllama = $true
} elseif ($env:PIP_WITH_OLLAMA -match '^(0|false|no|n)$') {
  $IncludeOllama = $false
} else {
  Write-Host ''
  Write-Host 'Choose your pip download option:'
  Write-Host '  [1] pip without Ollama (lighter - Ollama will be greyed out in Settings)'
  Write-Host '  [2] pip with Ollama included (installs Ollama for local AI models)'
  try {
    $choice = Read-Host 'Enter 1 or 2 [default: 1]'
    if ($choice -eq '2') { $IncludeOllama = $true }
  } catch {
    $IncludeOllama = $false
  }
}

$tmp = Join-Path $env:TEMP ('pip-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
try {
  if ($IncludeOllama) {
    $hasOllama = (Get-Command ollama -ErrorAction SilentlyContinue) -or (Test-Path (Join-Path $env:LOCALAPPDATA 'Programs\Ollama\ollama.exe'))
    if (-not $hasOllama) {
      Write-Host 'Downloading Ollama (https://ollama.com/download/OllamaSetup.exe)...'
      $ollamaExe = Join-Path $tmp 'OllamaSetup.exe'
      Invoke-WebRequest -Uri 'https://ollama.com/download/OllamaSetup.exe' -OutFile $ollamaExe -UseBasicParsing
      Write-Host 'Installing Ollama...'
      Start-Process -FilePath $ollamaExe -ArgumentList '/VERYSILENT', '/NORESTART' -Wait
    } else {
      Write-Host 'Ollama is already installed on this PC.'
    }
  } else {
    Write-Host 'Installing pip without Ollama (Ollama will be greyed out in Settings).'
  }

  Write-Host "Downloading pip ($Url)"
  $zip = Join-Path $tmp 'pip.zip'
  Invoke-WebRequest -Uri $Url -OutFile $zip -UseBasicParsing

  Write-Host 'Extracting'
  Expand-Archive -Path $zip -DestinationPath (Join-Path $tmp 'app') -Force

  # Ensure Python 3.10-3.13 is available for local Whisper STT & Kokoro TTS (per-user, no UAC)
  $hasPy = $false
  foreach ($pyDir in @('Python313','Python312','Python311','Python310')) {
    if (Test-Path (Join-Path $env:LOCALAPPDATA "Programs\Python\$pyDir\python.exe")) { $hasPy = $true; break }
  }
  if (-not $hasPy) {
    try {
      $ver = & py -3.12 -c "import sys; print(sys.version_info.major)" 2>$null
      if ($ver -eq '3') { $hasPy = $true }
    } catch {}
  }
  if (-not $hasPy -and (Get-Command winget -ErrorAction SilentlyContinue)) {
    Write-Host 'Installing Python 3.12 (for local Whisper speech & Kokoro voice)...'
    try {
      & winget install -e --id Python.Python.3.12 --scope user --silent --accept-package-agreements --accept-source-agreements | Out-Null
    } catch {}
  }

  Get-Process Pip,pip -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 400

  if (Test-Path $InstallDir) { Remove-Item -Recurse -Force $InstallDir }
  New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
  Copy-Item -Recurse -Force (Join-Path $tmp 'app\*') $InstallDir

  # Persist Ollama install choice into %APPDATA%\pip\config.json (preserving existing settings)
  $cfgDir = Join-Path $env:APPDATA 'pip'
  $cfgPath = Join-Path $cfgDir 'config.json'
  New-Item -ItemType Directory -Force -Path $cfgDir | Out-Null
  $cfg = @{}
  if (Test-Path $cfgPath) {
    try {
      $parsed = Get-Content $cfgPath -Raw | ConvertFrom-Json
      foreach ($prop in $parsed.PSObject.Properties) { $cfg[$prop.Name] = $prop.Value }
    } catch {}
  }
  $cfg['ollamaIncluded'] = $IncludeOllama
  if (-not $IncludeOllama) {
    $cfg['manageOllama'] = $false
    if (-not $cfg.ContainsKey('api') -or $null -eq $cfg['api']) {
      $cfg['api'] = @{ provider = 'openai' }
    } elseif ($cfg['api'] -is [PSCustomObject]) {
      if (-not $cfg['api'].provider -or $cfg['api'].provider -eq 'local') {
        $cfg['api'] | Add-Member -NotePropertyName provider -NotePropertyValue 'openai' -Force
      }
    } elseif ($cfg['api'] -is [hashtable]) {
      if (-not $cfg['api']['provider'] -or $cfg['api']['provider'] -eq 'local') {
        $cfg['api']['provider'] = 'openai'
      }
    }
  } elseif (-not $cfg.ContainsKey('manageOllama')) {
    $cfg['manageOllama'] = $false
  }
  ($cfg | ConvertTo-Json -Depth 12) | Set-Content -Path $cfgPath -Encoding UTF8

  $exe = Join-Path $InstallDir 'pip.exe'
  if (-not (Test-Path $exe)) { $exe = Join-Path $InstallDir 'Pip.exe' }
  $programs = [Environment]::GetFolderPath('Programs')
  $shortcut = Join-Path $programs 'pip.lnk'
  $shell = New-Object -ComObject WScript.Shell
  $link = $shell.CreateShortcut($shortcut)
  $link.TargetPath = $exe
  $link.WorkingDirectory = $InstallDir
  $link.Save()

  Write-Host ''
  Write-Host "pip installed to $InstallDir"
  Write-Host 'Launch it from the Start Menu, or run:'
  Write-Host "  $exe"
} finally {
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
