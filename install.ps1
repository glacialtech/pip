#Requires -Version 5
$ErrorActionPreference = 'Stop'

$Repo = 'rinfys/pip'
$Asset = 'Pip-windows-x64.zip'
$Url = "https://github.com/$Repo/releases/latest/download/$Asset"
$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Pip'

$tmp = Join-Path $env:TEMP ('pip-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
try {
  Write-Host "Downloading Pip ($Url)"
  $zip = Join-Path $tmp 'pip.zip'
  Invoke-WebRequest -Uri $Url -OutFile $zip -UseBasicParsing

  Write-Host 'Extracting'
  Expand-Archive -Path $zip -DestinationPath (Join-Path $tmp 'app') -Force

  Get-Process Pip -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 400

  if (Test-Path $InstallDir) { Remove-Item -Recurse -Force $InstallDir }
  New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
  Copy-Item -Recurse -Force (Join-Path $tmp 'app\*') $InstallDir

  $exe = Join-Path $InstallDir 'Pip.exe'
  $programs = [Environment]::GetFolderPath('Programs')
  $shortcut = Join-Path $programs 'Pip.lnk'
  $shell = New-Object -ComObject WScript.Shell
  $link = $shell.CreateShortcut($shortcut)
  $link.TargetPath = $exe
  $link.WorkingDirectory = $InstallDir
  $link.Save()

  Write-Host ''
  Write-Host "Pip installed to $InstallDir"
  Write-Host 'Launch it from the Start Menu, or run:'
  Write-Host "  $exe"
} finally {
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
