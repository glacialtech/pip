// Windows desktop control beyond raw mouse/keys: launch apps by name (Start menu),
// focus windows, list visible windows, and find/click UI elements by name through
// UI Automation — so Pip can "navigate to things" instead of guessing pixels.
// Native-first via pip-native.exe (screen OCR + UI Automation); the PowerShell
// implementations are kept as fallback. All output is short text for the model.
'use strict';
const { execFile, spawn } = require('child_process');

// Pip's own windows (notch, chat, cursor mascot, control border/chip) must not
// be read or clicked by its own screen tools. The main process registers a guard
// that hides them for the moment a screenshot is taken, then shows them again.
let captureGuard = null;
function setCaptureGuard(fn) { captureGuard = fn; }
async function withHidden(run) {
  const restore = captureGuard ? await captureGuard().catch(() => null) : null;
  try { return await run(); } finally { if (typeof restore === 'function') { try { await restore(); } catch { /* ignore */ } } }
}

// One warm PowerShell host is reused across desktop calls, so the process spawn and the
// C# Add-Type compilation are paid ONCE instead of on every call. Commands are serialized
// over stdin and delimited by a unique sentinel; anything that goes wrong (spawn failure,
// timeout, host death) falls back to a one-shot process — desktop control is never worse
// than before. (The shared scripts are made idempotent and use `return`, never `exit`, so
// they can run repeatedly in the same host without redefining types or killing it.)
let host = null, hostReady = null, hostQueue = Promise.resolve(), hostSeq = 0;
function spawnHost() {
  let h;
  try { h = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-Command', '-'], { windowsHide: true }); }
  catch { return null; }
  h.stdout.setEncoding('utf8'); try { h.stderr.resume(); } catch { /* drain */ }
  h.on('error', () => { if (host === h) { host = null; hostReady = null; } });
  h.on('exit', () => { if (host === h) { host = null; hostReady = null; } });
  hostReady = new Promise((resolve) => {
    let buf = '';
    const onPrime = (d) => { buf += d; if (buf.includes('<<PIP_READY>>')) { h.stdout.off('data', onPrime); resolve(); } };
    h.stdout.on('data', onPrime);
    setTimeout(() => { h.stdout.off('data', onPrime); resolve(); }, 4000);
  });
  try { h.stdin.write("$ErrorActionPreference='Continue'; $ProgressPreference='SilentlyContinue'; Write-Output '<<PIP_READY>>'\n"); }
  catch { return null; }
  return h;
}
function runOnHost(script, timeout) {
  const h = host || (host = spawnHost());
  if (!h) { host = null; hostReady = null; return Promise.resolve(null); }
  return (hostReady || Promise.resolve()).catch(() => {}).then(() => new Promise((resolve) => {
    if (host !== h) return resolve(null);
    const id = '<<GEND' + (++hostSeq) + '>>';
    let out = '', done = false;
    const finish = (val) => { if (done) return; done = true; clearTimeout(timer); h.stdout.off('data', onData); h.removeListener('exit', onExit); resolve(val); };
    const onData = (d) => { out += d; const at = out.indexOf(id); if (at >= 0) finish(out.slice(0, at)); };
    const onExit = () => finish(null);
    const timer = setTimeout(() => { try { h.kill(); } catch { /* ignore */ } if (host === h) { host = null; hostReady = null; } finish(null); }, timeout);
    h.stdout.on('data', onData); h.once('exit', onExit);
    const b64 = Buffer.from(script, 'utf8').toString('base64');
    try { h.stdin.write(`& { try { Invoke-Expression ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('${b64}'))) } catch { Write-Output ('error: ' + $_.Exception.Message) } }; Write-Output '${id}'\n`); }
    catch { if (host === h) { host = null; hostReady = null; } finish(null); }
  }));
}
function psOneShot(script, timeout) {
  return new Promise((resolve) => {
    execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-Command', script],
      { timeout, windowsHide: true, maxBuffer: 1024 * 512 }, (err, stdout, stderr) => {
        const out = String(stdout || '').trim();
        if (err && !out) return resolve('error: ' + (err.killed ? 'timed out' : String(stderr || err.message).trim().slice(0, 300)));
        resolve(out || 'ok');
      });
  });
}
function ps(script, timeout = 15000) {
  const run = hostQueue.then(() => runOnHost(script, timeout));
  hostQueue = run.then(() => {}, () => {});
  return run.then((val) => {
    if (val === null) return psOneShot(script, timeout);
    const out = String(val).replace(/\r/g, '').trim();
    return out || 'ok';
  });
}

// Canonical built-in Windows apps & Settings pages so "Settings" never matches "WSL Settings.lnk"
// and "Notepad" launches notepad.exe deterministically.
const SITE_SHORTCUTS = {
  youtube: 'https://www.youtube.com',
  google: 'https://www.google.com',
  gmail: 'https://mail.google.com',
  github: 'https://github.com',
  reddit: 'https://www.reddit.com',
  chatgpt: 'https://chatgpt.com',
  claude: 'https://claude.ai',
  twitch: 'https://www.twitch.tv',
  netflix: 'https://www.netflix.com',
  twitter: 'https://x.com',
  x: 'https://x.com',
  canva: 'https://www.canva.com',
  wikipedia: 'https://www.wikipedia.org',
  wiki: 'https://www.wikipedia.org',
  amazon: 'https://www.amazon.com',
  linkedin: 'https://www.linkedin.com',
  instagram: 'https://www.instagram.com',
  tiktok: 'https://www.tiktok.com',
  bing: 'https://www.bing.com',
  duckduckgo: 'https://duckduckgo.com',
  'google maps': 'https://maps.google.com',
  maps: 'https://maps.google.com',
  'google drive': 'https://drive.google.com',
  drive: 'https://drive.google.com',
  'google docs': 'https://docs.google.com',
  docs: 'https://docs.google.com',
  outlook: 'https://outlook.live.com'
};
const CANONICAL_APPS = [
  [/^(?:windows\s+|system\s+|pc\s+)?settings(?:\s+app)?$/i, { target: 'ms-settings:', wait: 'Settings', label: 'Windows Settings' }],
  [/^(?:windows\s+)?(?:display|scale|scaling|screen\s+resolution)(?:\s+settings)?$/i, { target: 'ms-settings:display', wait: 'Settings', label: 'Display Settings' }],
  [/^(?:windows\s+)?(?:sound|audio|volume)(?:\s+settings)?$/i, { target: 'ms-settings:sound', wait: 'Settings', label: 'Sound Settings' }],
  [/^(?:windows\s+)?bluetooth(?:\s+settings)?$/i, { target: 'ms-settings:bluetooth', wait: 'Settings', label: 'Bluetooth Settings' }],
  [/^(?:windows\s+)?(?:network|wi-?fi|internet)(?:\s+settings)?$/i, { target: 'ms-settings:network', wait: 'Settings', label: 'Network Settings' }],
  [/^windows\s+update(?:\s+settings)?$/i, { target: 'ms-settings:windowsupdate', wait: 'Settings', label: 'Windows Update' }],
  [/^(?:installed\s+apps|apps\s+settings|apps\s*&\s*features)$/i, { target: 'ms-settings:appsfeatures', wait: 'Settings', label: 'Installed Apps' }],
  [/^personalization(?:\s+settings)?$/i, { target: 'ms-settings:personalization', wait: 'Settings', label: 'Personalization' }],
  [/^storage(?:\s+settings)?$/i, { target: 'ms-settings:storagesense', wait: 'Settings', label: 'Storage Settings' }],
  [/^privacy(?:\s+settings)?$/i, { target: 'ms-settings:privacy', wait: 'Settings', label: 'Privacy Settings' }],
  [/^night\s*light(?:\s+settings)?$/i, { target: 'ms-settings:nightlight', wait: 'Settings', label: 'Night Light Settings' }],
  [/^notepad(?:\.exe)?$/i, { target: 'notepad.exe', wait: 'Notepad', label: 'Notepad', freshExe: true }],
  [/^(?:calc|calculator)(?:\.exe)?$/i, { target: 'calc.exe', wait: 'Calculator', label: 'Calculator' }],
  [/^(?:paint|mspaint)(?:\.exe)?$/i, { target: 'mspaint.exe', wait: 'Paint', label: 'Paint' }],
  [/^(?:snipping\s*tool|snip)(?:\.exe)?$/i, { target: 'snippingtool.exe', wait: 'Snipping Tool', label: 'Snipping Tool' }],
  [/^(?:device\s*manager|devmgmt)(?:\.msc)?$/i, { target: 'devmgmt.msc', wait: 'Device Manager', label: 'Device Manager' }],
  [/^(?:task\s*manager|taskmgr)(?:\.exe)?$/i, { target: 'taskmgr.exe', wait: 'Task Manager', label: 'Task Manager' }],
  [/^control\s+panel$/i, { target: 'control.exe', wait: 'Control Panel', label: 'Control Panel' }],
  [/^(?:file\s+explorer|windows\s+explorer|explorer)(?:\.exe)?$/i, { target: 'explorer.exe', wait: 'Explorer', label: 'File Explorer', freshExe: true }],
  [/^(?:windows\s+)?terminal$|^wt(?:\.exe)?$/i, { target: 'wt.exe', wait: 'Terminal', label: 'Windows Terminal' }],
  [/^powershell(?:\.exe)?$/i, { target: 'powershell.exe', wait: 'PowerShell', label: 'PowerShell', freshExe: true }],
  [/^(?:command\s+prompt|cmd)(?:\.exe)?$/i, { target: 'cmd.exe', wait: 'Command Prompt', label: 'Command Prompt', freshExe: true }]
];
function resolveCanonicalApp(target) {
  const clean = String(target || '').trim().replace(/^["']|["']$/g, '');
  if (!clean) return null;
  const site = SITE_SHORTCUTS[clean.toLowerCase()];
  if (site) return { target: site, wait: '', label: clean, allowNoWindow: true };
  for (const [re, spec] of CANONICAL_APPS) if (re.test(clean)) return { ...spec };
  return null;
}

// Normalize descriptive UI target labels ("click the Search box" -> ["click the Search box", "Search box", "Search"]).
function candidateQueries(query) {
  const raw = String(query || '').trim().replace(/^["']|["']$/g, '');
  if (!raw) return [];
  const out = [raw];
  const push = (s) => { const t = String(s || '').trim(); if (t && !out.some((x) => x.toLowerCase() === t.toLowerCase())) out.push(t); };
  const noLead = raw.replace(/^(?:(?:click|press|tap|select|open)\s+)?(?:the|a|an)\s+|^(?:click|press|tap|select|open)\s+/i, '').trim();
  push(noLead);
  const stripTail = (s) => s.replace(/\s+\b(?:text\s*box|input\s*box|search\s*box|box|bar|button|field|input|icon|menu|tab|link|control|dropdown|area|section|widget)\b$/i, (m) => /search\s*box/i.test(m) ? ' Search' : '').replace(/\bsearch\s+search\b/i, 'Search').trim();
  push(stripTail(raw));
  push(stripTail(noLead));
  if (/^search\s+/i.test(raw) || /^search\s+/i.test(noLead)) push('Search');
  return out;
}

// After launching something, wait until a target window is actually in front and raise it.
const WAIT_FRONT = `
if(-not ('WF' -as [type])){
Add-Type @'
using System;using System.Runtime.InteropServices;using System.Text;public class WF{[DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();[DllImport("user32.dll")]public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);[DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);[DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int c);[DllImport("user32.dll")]public static extern bool IsIconic(IntPtr h);[DllImport("user32.dll")]public static extern void keybd_event(byte k,byte s,uint f,UIntPtr e);}
'@
}
function FrontTitle(){ $sb=New-Object System.Text.StringBuilder 512; [void][WF]::GetWindowText([WF]::GetForegroundWindow(),$sb,512); $sb.ToString() }
$before=[WF]::GetForegroundWindow(); $beforeWins=@(Get-Process | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { [int64]$_.MainWindowHandle })
function Raise($h){ if([WF]::IsIconic($h)){ [WF]::ShowWindow($h,9) | Out-Null } else { [WF]::ShowWindow($h,5) | Out-Null }; [WF]::keybd_event(0x12,0,0,[UIntPtr]::Zero); [WF]::SetForegroundWindow($h) | Out-Null; [WF]::keybd_event(0x12,0,2,[UIntPtr]::Zero) }
function MatchWin($p,$n){ if(-not $n){return $true}; if($p.MainWindowTitle -like "*$n*" -or $p.ProcessName -like "*$n*"){return $true}; if($n -eq 'Settings' -and $p.ProcessName -eq 'SystemSettings'){return $true}; return $false }
function WaitFront($label,$name,$allowNoWindow=$false){
  for($i=0;$i -lt 32;$i++){ Start-Sleep -Milliseconds 250
    $cand=@(Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle -and $_.ProcessName -notmatch '^(Pip|electron|TextInputHost|ShellExperienceHost|SnippingTool|ScreenClippingHost)$' -and $_.MainWindowTitle -notmatch '^Pip( presence)?$|Overlay|Snipping|Input Experience|Notification' })
    $newMatch=$cand | Where-Object { $beforeWins -notcontains [int64]$_.MainWindowHandle -and (MatchWin $_ $name) } | Select-Object -First 1
    if($newMatch){ Raise $newMatch.MainWindowHandle; Start-Sleep -Milliseconds 350; return "$label - '$($newMatch.MainWindowTitle)' ($($newMatch.ProcessName)) is now open in front" }
    $h=[WF]::GetForegroundWindow(); $ft=FrontTitle
    if($h -ne $before -and $ft -and $ft -notmatch '^Pip( presence)?$|Overlay|Snipping|Input Experience' -and (-not $name -or $ft -like "*$name*")){ Start-Sleep -Milliseconds 300; return "$label - '$ft' is now open in front" }
    if($i -ge 6 -and $name){
      $existing=$cand | Where-Object { MatchWin $_ $name } | Select-Object -First 1
      if($existing){ Raise $existing.MainWindowHandle; Start-Sleep -Milliseconds 350; return "$label - '$($existing.MainWindowTitle)' ($($existing.ProcessName)) is now open in front" }
    }
    if($i -ge 14 -and -not $name){
      $anyNew=$cand | Where-Object { $beforeWins -notcontains [int64]$_.MainWindowHandle } | Select-Object -First 1
      if($anyNew){ Raise $anyNew.MainWindowHandle; Start-Sleep -Milliseconds 350; return "$label - '$($anyNew.MainWindowTitle)' ($($anyNew.ProcessName)) is now open in front" }
    }
  }
  if($allowNoWindow){ return "$label - opened" }
  return "error: launched $label, but no '$name' window appeared in front within 8s." }`;
const q = (t) => String(t ?? '').replace(/'/g, "''").slice(0, 300);
const isUrl = (t) => /^[a-z][a-z0-9+.-]*:\/\//i.test(t) || /^(mailto|ms-settings|shell):/i.test(t);
const isPath = (t) => /^[a-z]:[\\/]|^\\\\|^~[\\/]/i.test(t);

// Open a URL, a file/folder path, or an app by its name (canonical Windows apps first).
function open(target) {
  const t = String(target || '').trim();
  if (!t) return Promise.resolve('error: say what to open');
  // Native Rust daemon first (no PowerShell spawn). Fall back to the PowerShell
  // WaitFront path when the daemon can't confirm a real, non-Pip foreground window.
  const nativeBridge = require('./native-bridge');
  if (nativeBridge.isAvailable()) {
    return nativeBridge.request('open', { target: t }, 8000).then((res) => {
      const m = String(res || '').match(/foreground:\s*([^\s()—-]+)\s*[—-]\s*"([^"]*)"/i);
      if (m && m[1] && !/^(pip|electron)$/i.test(m[1]) && !/^Pip( presence)?$/i.test(m[2])) {
        return `launched ${t} - '${m[2]}' (${m[1]}) is now open in front`;
      }
      return openViaPowerShell(t);
    }).catch(() => openViaPowerShell(t));
  }
  return openViaPowerShell(t);
}

function openViaPowerShell(target) {
  const t = String(target || '').trim();
  if (!t) return Promise.resolve('error: say what to open');
  const canon = resolveCanonicalApp(t);
  if (canon) {
    const launchCmd = isUrl(canon.target)
      ? `Start-Process "${canon.target}"`
      : `Start-Process "${canon.target}"`;
    return ps(`${WAIT_FRONT}
${launchCmd}; WaitFront "launched ${q(canon.label)}" '${q(canon.wait)}' ${canon.allowNoWindow ? '$true' : '$false'}`, 22000);
  }
  if (isUrl(t) || isPath(t)) {
    const p = t.replace(/^~(?=[\\/])/, '$env:USERPROFILE');
    const isHttp = /^https?:\/\//i.test(t);
    const waitHint = /^ms-settings:/i.test(t) ? "'Settings'" : '$null';
    return ps(`${WAIT_FRONT}
Start-Process "${p.replace(/"/g, '`"')}"; WaitFront "opened ${q(t)}" ${waitHint} ${isHttp ? '$true' : '$false'}`, 20000);
  }
  return ps(`${WAIT_FRONT}
$q='${q(t)}'
$apps=@(Get-StartApps | Where-Object { $_.Name -and $_.Name -notmatch 'uninstall|readme|help|documentation' })
$exactApp=$apps | Where-Object { $_.Name -ieq $q } | Select-Object -First 1
if ($exactApp) { Start-Process explorer.exe -ArgumentList "shell:AppsFolder\\$($exactApp.AppID)"; WaitFront "launched $($exactApp.Name)" $q; return }
$dirs=@("$env:ProgramData\\Microsoft\\Windows\\Start Menu\\Programs","$env:APPDATA\\Microsoft\\Windows\\Start Menu\\Programs","$env:USERPROFILE\\Desktop","$env:PUBLIC\\Desktop")
$hits=@(Get-ChildItem -Path $dirs -Recurse -Include *.lnk,*.url,*.appref-ms -ErrorAction SilentlyContinue | Where-Object { $_.BaseName -like "*$q*" -and $_.BaseName -notmatch 'uninstall|readme|help' })
$exactLnk=$hits | Where-Object { $_.BaseName -ieq $q } | Select-Object -First 1
if ($exactLnk) { Start-Process explorer.exe -ArgumentList ('"' + $exactLnk.FullName + '"'); WaitFront "launched $($exactLnk.BaseName)" $q; return }
$prefixApp=$apps | Where-Object { $_.Name -like "$q*" } | Sort-Object @{e={$_.Name.Length}} | Select-Object -First 1
if ($prefixApp) { Start-Process explorer.exe -ArgumentList "shell:AppsFolder\\$($prefixApp.AppID)"; WaitFront "launched $($prefixApp.Name)" $prefixApp.Name; return }
$l=$hits | Sort-Object @{e={ if ($_.BaseName -like "$q*") {0} else {1} }}, @{e={$_.BaseName.Length}} | Select-Object -First 1
if ($l) { Start-Process explorer.exe -ArgumentList ('"' + $l.FullName + '"'); WaitFront "launched $($l.BaseName)" $l.BaseName; return }
$a=$apps | Where-Object { $_.Name -like "*$q*" } | Sort-Object @{e={$_.Name.Length}} | Select-Object -First 1
if ($a) { Start-Process explorer.exe -ArgumentList "shell:AppsFolder\\$($a.AppID)"; WaitFront "launched $($a.Name)" $a.Name; return }
try { Start-Process $q -ErrorAction Stop; WaitFront "launched $q" $q } catch { "error: no app called '$q' in the Start menu. Try the exact app name, or open its .exe path." }`, 25000);
}

// Inspect current OS foreground window so input tools never type blindly into Pip or the wrong app.
async function foregroundWindow() {
  if (process.platform === 'win32') {
    try {
      const nativeBridge = require('./native-bridge');
      if (nativeBridge.isAvailable()) {
        const res = await nativeBridge.request('foreground', {}, 1500);
        if (res && typeof res === 'object') {
          const proc = String(res.process || '');
          const title = String(res.title || '');
          const isPip = Boolean(res.isPip) || (/^(Pip|electron)$/i.test(proc) && (/^Pip/i.test(title) || !title));
          return { process: proc, title, isPip };
        }
      }
    } catch {}
  }
  const out = String(await ps(`
if(-not ('FWI' -as [type])){
Add-Type @'
using System;using System.Runtime.InteropServices;using System.Text;public class FWI{[DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();[DllImport("user32.dll")]public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);[DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);}
'@
}
$h=[FWI]::GetForegroundWindow(); if($h -eq [IntPtr]::Zero){ "NONE|"; return }
$sb=New-Object System.Text.StringBuilder 512; [void][FWI]::GetWindowText($h,$sb,512)
$pidOut=[uint32]0; [void][FWI]::GetWindowThreadProcessId($h,[ref]$pidOut)
$pn=''; try { $pn=(Get-Process -Id $pidOut -ErrorAction Stop).ProcessName } catch {}
"$pn|$($sb.ToString())"`, 5000)).trim();
  const sep = out.indexOf('|');
  const proc = sep >= 0 ? out.slice(0, sep).trim() : '';
  const title = sep >= 0 ? out.slice(sep + 1).trim() : out;
  const isPip = /^(Pip|electron)$/i.test(proc) && (/^Pip/i.test(title) || !title);
  return { process: proc, title, isPip };
}

// Bring an already-open window to the front by app/process name or title text.
async function focus(name) {
  const canon = resolveCanonicalApp(name);
  const query = canon?.wait || name;
  if (process.platform === 'win32') {
    try {
      const nativeBridge = require('./native-bridge');
      if (nativeBridge.isAvailable()) {
        const res = await nativeBridge.request('focus', { query: String(query || name || '') }, 2000);
        if (typeof res === 'string' && /^Focused /i.test(res)) {
          return res.replace(/^Focused /i, 'focused ');
        }
      }
    } catch {}
  }
  return ps(`
if(-not ('GW' -as [type])){
Add-Type @'
using System;using System.Runtime.InteropServices;public class GW{[DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);[DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int c);[DllImport("user32.dll")]public static extern bool IsIconic(IntPtr h);[DllImport("user32.dll")]public static extern void keybd_event(byte k,byte s,uint f,UIntPtr e);}
'@
}
$q='${q(query)}'; $raw='${q(name)}'
$p=Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.ProcessName -notmatch '^(Pip|electron)$' -and ($_.ProcessName -like "*$q*" -or $_.MainWindowTitle -like "*$q*" -or $_.ProcessName -like "*$raw*" -or $_.MainWindowTitle -like "*$raw*") } | Sort-Object @{e={ if ($_.ProcessName -ieq $q -or $_.MainWindowTitle -ieq $q) {0} else {1} }} | Select-Object -First 1
if (-not $p) { "error: no open window matches '$raw'"; return }
$h=$p.MainWindowHandle; if ([GW]::IsIconic($h)) { [GW]::ShowWindow($h,9) | Out-Null } else { [GW]::ShowWindow($h,5) | Out-Null }
[GW]::keybd_event(0x12,0,0,[UIntPtr]::Zero); [GW]::SetForegroundWindow($h) | Out-Null; [GW]::keybd_event(0x12,0,2,[UIntPtr]::Zero)
Start-Sleep -Milliseconds 150
"focused $($p.MainWindowTitle) ($($p.ProcessName))"`);
}

// Visible top-level app windows.
async function windows() {
  if (process.platform === 'win32') {
    try {
      const nativeBridge = require('./native-bridge');
      if (nativeBridge.isAvailable()) {
        const list = await nativeBridge.request('windows', {}, 1500);
        if (Array.isArray(list)) {
          return list.join('\n');
        }
      }
    } catch {}
  }
  return ps(`Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle -and $_.ProcessName -notmatch '^(Pip|electron)$' } | Select-Object -First 30 | ForEach-Object { "$($_.ProcessName): $($_.MainWindowTitle)" }`);
}

const DPI_AWARE = `
if(-not ('GDpi' -as [type])){
Add-Type @'
using System;using System.Runtime.InteropServices;public class GDpi{[DllImport("user32.dll")]static extern bool SetProcessDpiAwarenessContext(IntPtr c);public static void Go(){try{SetProcessDpiAwarenessContext((IntPtr)(-4));}catch{}}}
'@
}
[GDpi]::Go()`;

const UIA_HEAD = `${DPI_AWARE}
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Windows.Forms
if(-not ('FG' -as [type])){
Add-Type @'
using System;using System.Runtime.InteropServices;public class FG{[DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();[DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);[DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);[DllImport("user32.dll")]public static extern void mouse_event(uint f,uint dx,uint dy,uint d,int e);}
'@
}
$AE=[System.Windows.Automation.AutomationElement]; $CT=[System.Windows.Automation.ControlType]
$fgh=[FG]::GetForegroundWindow(); $fgPid=[uint32]0; [void][FG]::GetWindowThreadProcessId($fgh,[ref]$fgPid)
$fgProc=''; try { $fgProc=(Get-Process -Id $fgPid -ErrorAction Stop).ProcessName } catch {}
if($fgProc -match '^(Pip|electron)$'){
  $alt=Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle -and $_.ProcessName -notmatch '^(Pip|electron|TextInputHost|ShellExperienceHost)$' } | Select-Object -First 1
  if($alt){ $fgh=$alt.MainWindowHandle }
}
$w=$AE::FromHandle($fgh)
$types=@($CT::Button,$CT::MenuItem,$CT::Edit,$CT::ListItem,$CT::TabItem,$CT::Hyperlink,$CT::TreeItem,$CT::CheckBox,$CT::ComboBox,$CT::RadioButton,$CT::SplitButton,$CT::DataItem,$CT::Document)
$or=New-Object System.Windows.Automation.OrCondition(@($types | ForEach-Object { New-Object System.Windows.Automation.PropertyCondition($AE::ControlTypeProperty,$_) }))
$sb=[System.Windows.Forms.Screen]::FromPoint([System.Windows.Forms.Cursor]::Position).Bounds
$all=$w.FindAll([System.Windows.Automation.TreeScope]::Descendants,$or)
function Label($e){ $c=$e.Current; $n=$c.Name; if(-not $n){$n=$c.HelpText}; if(-not $n){$n=$c.AutomationId}; return [string]$n }`;

function uiList(filter = '') {
  const nativeBridge = require('./native-bridge');
  if (nativeBridge.isAvailable()) {
    return nativeBridge.request('ui_list', { filter }, 15000).catch(() => uiListViaPowerShell(filter));
  }
  return uiListViaPowerShell(filter);
}
function uiListViaPowerShell(filter = '') {
  return ps(`${UIA_HEAD}
$f='${q(filter)}'; $i=0; $lines=@()
foreach($e in $all){ if($i -ge 80){break}; $c=$e.Current; if($c.IsOffscreen){continue}; $r=$c.BoundingRectangle; if($r.Width -le 1 -or $r.Height -le 1){continue}
  $n=(Label $e).Trim(); if(-not $n){continue}; if($f -and $n -notlike "*$f*"){continue}
  $t=$c.ControlType.ProgrammaticName.Replace('ControlType.','')
  $x=[Math]::Round(($r.X+$r.Width/2-$sb.X)/$sb.Width,3); $y=[Math]::Round(($r.Y+$r.Height/2-$sb.Y)/$sb.Height,3)
  $lines+=("[{0}] {1} @ ({2}, {3})" -f $t, $n.Substring(0,[Math]::Min(70,$n.Length)), $x, $y); $i++ }
"Window: $($w.Current.Name) - $($lines.Count) elements" ; $lines`, 15000);
}

async function uiClick(name, { type = '', text = null } = {}) {
  const out = await uiClickOnly(name, { type, text });
  if (String(out).startsWith('error') && (text === null || text === undefined) && String(name || '').trim()) {
    const fb = await clickTextOnly(name, { nth: 1, button: 'left', double: false });
    if (!String(fb).startsWith('error')) return `${fb} (fallback via OCR)`;
  }
  return out;
}
function uiClickOnly(name, { type = '', text = null } = {}) {
  const nativeBridge = require('./native-bridge');
  if (nativeBridge.isAvailable()) {
    const payload = { name, type };
    if (text !== null && text !== undefined) payload.text = String(text);
    return nativeBridge.request('ui_click', payload, 15000).catch(() => uiClickViaPowerShell(name, { type, text }));
  }
  return uiClickViaPowerShell(name, { type, text });
}
function uiClickViaPowerShell(name, { type = '', text = null } = {}) {
  return ps(`${UIA_HEAD}
$q='${q(name)}'; $want='${q(type)}'; $best=$null; $score=99
foreach($e in $all){ $c=$e.Current; if($c.IsOffscreen){continue}; $n=(Label $e).Trim(); if(-not $n){continue}
  $t=$c.ControlType.ProgrammaticName.Replace('ControlType.',''); if($want -and $t -ne $want){continue}
  $s= if($n -ieq $q){0} elseif($n -like "$q*"){1} elseif($n -like "*$q*"){2} else {99}
  if($s -lt $score){$score=$s;$best=$e; if($s -eq 0){break}} }
if(-not $best){ "error: nothing named '$q' in $($w.Current.Name). Use ui_list to see what's there."; return }
$c=$best.Current; $t=$c.ControlType.ProgrammaticName.Replace('ControlType.',''); $how='click'
${text === null ? `
$p=$null
if($best.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$p)){ $p.Invoke(); $how='invoke' }
elseif($best.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern,[ref]$p)){ $p.Select(); $how='select' }
elseif($best.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern,[ref]$p)){ $p.Toggle(); $how='toggle' }
elseif($best.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern,[ref]$p)){ $p.Expand(); $how='expand' }
else { $r=$c.BoundingRectangle; [FG]::SetCursorPos([int]($r.X+$r.Width/2),[int]($r.Y+$r.Height/2)); Start-Sleep -Milliseconds 40; [FG]::mouse_event(2,0,0,0,0); [FG]::mouse_event(4,0,0,0,0) }
"$how [$t] $($c.Name)"` : `
$p=$null; $txt='${q(text)}'
if($best.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern,[ref]$p)){ $best.SetFocus(); $p.SetValue($txt); "set [$t] $($c.Name) to the text" }
else { $best.SetFocus(); [System.Windows.Forms.SendKeys]::SendWait(($txt -replace '([+^%~(){}\\[\\]])','{$1}')); "typed into [$t] $($c.Name)" }`}`, 15000);
}

const OCR_HEAD = `${DPI_AWARE}
Add-Type -AssemblyName System.Runtime.WindowsRuntime,System.Drawing,System.Windows.Forms
if(-not ('OC' -as [type])){
Add-Type @'
using System;using System.Runtime.InteropServices;public class OC{[DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);[DllImport("user32.dll")]public static extern void mouse_event(uint f,uint dx,uint dy,uint d,int e);}
'@
}
$null=[Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]
$null=[Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics,ContentType=WindowsRuntime]
$null=[Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]
$asTask=([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation\`1' })[0]
function Await($op,$type){ $t=$asTask.MakeGenericMethod($type).Invoke($null,@($op)); $t.Wait(); $t.Result }
$sb=[System.Windows.Forms.Screen]::FromPoint([System.Windows.Forms.Cursor]::Position).Bounds
$tmp=[System.IO.Path]::Combine($env:TEMP,'pip-ocr.png')
$bmp=New-Object System.Drawing.Bitmap $sb.Width,$sb.Height; $gr=[System.Drawing.Graphics]::FromImage($bmp); $gr.CopyFromScreen($sb.X,$sb.Y,0,0,$bmp.Size); $gr.Dispose(); $bmp.Save($tmp,[System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
$file=Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($tmp)) ([Windows.Storage.StorageFile])
$stream=Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
$dec=Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$soft=Await ($dec.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
$eng=[Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
$res=Await ($eng.RecognizeAsync($soft)) ([Windows.Media.Ocr.OcrResult])
$stream.Dispose()
function Box($words){ $x1=1e9;$y1=1e9;$x2=-1e9;$y2=-1e9; foreach($wd in @($words)){ $r=$wd.BoundingRect; if($r.X -lt $x1){$x1=$r.X}; if($r.Y -lt $y1){$y1=$r.Y}; if($r.X+$r.Width -gt $x2){$x2=$r.X+$r.Width}; if($r.Y+$r.Height -gt $y2){$y2=$r.Y+$r.Height} }; return @((($x1+$x2)/2),(($y1+$y2)/2)) }
$lines=@($res.Lines)`;

function screenText(filter = '') {
  const nativeBridge = require('./native-bridge');
  if (nativeBridge.isAvailable()) {
    return withHidden(() => nativeBridge.request('screen_text', { filter }, 25000)).catch(() => screenTextViaPowerShell(filter));
  }
  return screenTextViaPowerShell(filter);
}
function screenTextViaPowerShell(filter = '') {
  return withHidden(() => ps(`${OCR_HEAD}
$f='${q(filter)}'; $out=@()
foreach($l in $lines){ if($f -and $l.Text -notlike "*$f*"){continue}; $c=Box $l.Words; $out+=("{0} @ ({1}, {2})" -f $l.Text.Substring(0,[Math]::Min(90,$l.Text.Length)),[Math]::Round($c[0]/$sb.Width,3),[Math]::Round($c[1]/$sb.Height,3)); if($out.Count -ge 120){break} }
"$($out.Count) text lines on screen"; $out`, 25000));
}

async function clickText(text, opts = {}) {
  const first = await clickTextOnly(text, opts);
  const tail = String(text || '').split(/[\\/]/).filter(Boolean).pop();
  if (first.startsWith('error') && tail && tail !== String(text).trim()) {
    const retry = await clickTextOnly(tail, opts);
    if (!retry.startsWith('error')) return retry + ` (matched the last part "${tail}" of the path)`;
  }
  if (first.startsWith('error') && (!opts.nth || opts.nth === 1) && (!opts.button || opts.button === 'left') && !opts.double && String(text || '').trim()) {
    const fb = await uiClickOnly(text, {});
    if (!String(fb).startsWith('error')) return `${fb} (fallback via UIA)`;
  }
  return first;
}
async function clickTextOnly(text, opts = {}) {
  const first = await clickTextOnce(text, opts);
  const tail = String(text || '').split(/[\\/]/).filter(Boolean).pop();
  if (!first.startsWith('error') || !tail || tail === String(text).trim()) return first;
  const retry = await clickTextOnce(tail, opts);
  return retry.startsWith('error') ? first : retry + ` (matched the last part "${tail}" of the path)`;
}
function clickTextOnce(text, { nth = 1, button = 'left', double = false } = {}) {
  const nativeBridge = require('./native-bridge');
  if (nativeBridge.isAvailable()) {
    return withHidden(() => nativeBridge.request('click_text', {
      text, nth: Math.max(1, Number(nth) || 1), button, double: Boolean(double),
    }, 25000)).catch(() => clickTextOnceViaPowerShell(text, { nth, button, double }));
  }
  return clickTextOnceViaPowerShell(text, { nth, button, double });
}
function clickTextOnceViaPowerShell(text, { nth = 1, button = 'left', double = false } = {}) {
  const [down, up] = button === 'right' ? [8, 16] : [2, 4];
  return withHidden(() => ps(`${OCR_HEAD}
$q=('${q(text)}').ToLower().Trim(); $qw=@($q -split '\\s+' | Where-Object { $_ }); $m=$qw.Count
$hits=New-Object System.Collections.ArrayList
$clean={ param($t) ([string]$t).ToLower().Trim('.,:;!?()[]{}"''…') }
foreach($l in $lines){ $ws=@($l.Words)
  for($i=0;$i -le $ws.Count-$m;$i++){
    $parts=@(); for($k=0;$k -lt $m;$k++){ $parts+=(& $clean $ws[$i+$k].Text) }; $joined=$parts -join ' '
    $score= if($joined -eq $q){0} elseif($joined.StartsWith($q) -or $q.StartsWith($joined) -and $joined.Length -ge [Math]::Max(3,$q.Length-2)){1} elseif($joined -match ('(^|\\W)'+[regex]::Escape($q))){2} else {9}
    if($score -lt 9){ $x1=1e9;$y1=1e9;$x2=-1e9;$y2=-1e9
      for($k=0;$k -lt $m;$k++){ $r=$ws[$i+$k].BoundingRect; if($r.X -lt $x1){$x1=$r.X}; if($r.Y -lt $y1){$y1=$r.Y}; if($r.X+$r.Width -gt $x2){$x2=$r.X+$r.Width}; if($r.Y+$r.Height -gt $y2){$y2=$r.Y+$r.Height} }
      if($x2 -gt $x1 -and $y2 -gt $y1){ [void]$hits.Add([pscustomobject]@{ S=$score; X=($x1+$x2)/2; Y=($y1+$y2)/2; T=$l.Text }) } } } }
if($hits.Count -eq 0){ "error: '$q' isn't visible on screen right now. Look at the screen or use screen_text; the item may be inside a menu or need a keyboard shortcut / the app's command search."; return }
$sorted=@($hits | Sort-Object S, Y, X); $best=$sorted[0].S; $pool=@($sorted | Where-Object { $_.S -eq $best })
$n=[Math]::Min(${Math.max(1, Number(nth) || 1)},$pool.Count); $h=$pool[$n-1]
[void][OC]::SetCursorPos([int]($sb.X+$h.X),[int]($sb.Y+$h.Y)); Start-Sleep -Milliseconds 60
${double ? `[OC]::mouse_event(${down},0,0,0,0);[OC]::mouse_event(${up},0,0,0,0);Start-Sleep -Milliseconds 70;` : ''}[OC]::mouse_event(${down},0,0,0,0);[OC]::mouse_event(${up},0,0,0,0)
$kind=@('exact','starts with','contains')[[Math]::Min(2,$h.S)]
"clicked '$($h.T)' ($kind match) at ($([Math]::Round($h.X/$sb.Width,3)), $([Math]::Round($h.Y/$sb.Height,3)))$(if($pool.Count -gt 1){" - $($pool.Count) equally good matches, used #$n (top to bottom)"})"`, 25000));
}

// Word-level OCR locator (does NOT move or click the mouse): finds exact word/phrase bounding box.
async function locateText(query) {
  const qv = String(query || '').trim(); if (!qv) return null;
  const nativeBridge = require('./native-bridge');
  if (nativeBridge.isAvailable()) {
    try {
      const r = await withHidden(() => nativeBridge.request('locate_text', { query: qv }, 20000));
      if (typeof r === 'string') {
        const t = r.trim();
        if (t === 'NOTFOUND') return null;
        const nm = t.match(/(-?[0-9.]+)\s+(-?[0-9.]+)/);
        if (nm) {
          const x = parseFloat(nm[1]), y = parseFloat(nm[2]);
          return (x >= 0 && x <= 1 && y >= 0 && y <= 1) ? { x, y } : null;
        }
      }
    } catch { /* fall through to PowerShell OCR */ }
  }
  const out = String(await withHidden(() => ps(`${OCR_HEAD}
$q=('${q(qv)}').ToLower().Trim(); $qw=@($q -split '\\s+' | Where-Object { $_ }); $m=$qw.Count
if($m -eq 0){ "NOTFOUND"; return }
$hits=New-Object System.Collections.ArrayList
$clean={ param($t) ([string]$t).ToLower().Trim('.,:;!?()[]{}"''…') }
foreach($l in $lines){ $ws=@($l.Words)
  for($i=0;$i -le $ws.Count-$m;$i++){
    $parts=@(); for($k=0;$k -lt $m;$k++){ $parts+=(& $clean $ws[$i+$k].Text) }; $joined=$parts -join ' '
    $score= if($joined -eq $q){0} elseif($joined.StartsWith($q) -or ($q.StartsWith($joined) -and $joined.Length -ge 4)){1} elseif($joined -match ('(^|\\W)'+[regex]::Escape($q))){2} else {9}
    if($score -lt 9){ $x1=1e9;$y1=1e9;$x2=-1e9;$y2=-1e9
      for($k=0;$k -lt $m;$k++){ $r=$ws[$i+$k].BoundingRect; if($r.X -lt $x1){$x1=$r.X}; if($r.Y -lt $y1){$y1=$r.Y}; if($r.X+$r.Width -gt $x2){$x2=$r.X+$r.Width}; if($r.Y+$r.Height -gt $y2){$y2=$r.Y+$r.Height} }
      if($x2 -gt $x1 -and $y2 -gt $y1){ [void]$hits.Add([pscustomobject]@{ S=$score; X=($x1+$x2)/2; Y=($y1+$y2)/2 }) } } } }
if($hits.Count -eq 0){ "NOTFOUND"; return }
$h=@($hits | Sort-Object S, Y, X)[0]
"{0} {1}" -f [Math]::Round($h.X/$sb.Width,4),[Math]::Round($h.Y/$sb.Height,4)`, 20000))).trim();
  const m = out.match(/(-?[0-9.]+)\s+(-?[0-9.]+)/);
  if (!m) return null;
  const x = parseFloat(m[1]), y = parseFloat(m[2]);
  return (x >= 0 && x <= 1 && y >= 0 && y <= 1) ? { x, y } : null;
}

// Find a NAMED UI control (buttons, search boxes, inputs, menu items, tabs, taskbar icons)
// across all visible non-Pip top-level windows + taskbar, so pointing works even while
// Pip's chat island or notch currently has OS focus.
async function locateElement(query) {
  const qv = String(query || '').trim(); if (!qv) return null;
  if (process.platform === 'win32') {
    try {
      const nativeBridge = require('./native-bridge');
      if (nativeBridge.isAvailable()) {
        const fast = await nativeBridge.request('locate', { query: qv }, 1500);
        if (typeof fast === 'string' && fast !== 'NOTFOUND') {
          const fm = fast.match(/(-?[0-9.]+)\s+(-?[0-9.]+)/);
          if (fm) {
            let fx = parseFloat(fm[1]), fy = parseFloat(fm[2]);
            if (fx > 1 || fy > 1) { fx /= 1000; fy /= 1000; }
            if (fx >= 0 && fx <= 1 && fy >= 0 && fy <= 1) return { x: fx, y: fy };
          }
        }
      }
    } catch {}
  }
  const out = String(await ps(`${DPI_AWARE}
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Windows.Forms,System.Drawing
if(-not ('LW' -as [type])){
Add-Type @'
using System;using System.Runtime.InteropServices;public class LW{[DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();[DllImport("user32.dll",CharSet=CharSet.Auto)]public static extern IntPtr FindWindow(string c,string n);}
'@
}
$AE=[System.Windows.Automation.AutomationElement]; $CT=[System.Windows.Automation.ControlType]
$types=@($CT::Edit,$CT::Button,$CT::MenuItem,$CT::ComboBox,$CT::ListItem,$CT::TabItem,$CT::Hyperlink,$CT::TreeItem,$CT::CheckBox,$CT::RadioButton,$CT::SplitButton,$CT::Document,$CT::Text)
$or=New-Object System.Windows.Automation.OrCondition(@($types | ForEach-Object { New-Object System.Windows.Automation.PropertyCondition($AE::ControlTypeProperty,$_) }))
function Label($e){ $c=$e.Current; $n=$c.Name; if(-not $n){$n=$c.HelpText}; if(-not $n){$n=$c.AutomationId}; return [string]$n }
$q='${q(qv)}'; $best=$null; $score=99
$roots=New-Object System.Collections.ArrayList; $seenHandles=@{}
$fg=[LW]::GetForegroundWindow()
$procs=@(Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.ProcessName -notmatch '^(Pip|electron|TextInputHost|ShellExperienceHost|ScreenClippingHost)$' })
if($fg -ne [IntPtr]::Zero){
  $fgMatch=$procs | Where-Object { $_.MainWindowHandle -eq $fg } | Select-Object -First 1
  if($fgMatch){ try{ [void]$roots.Add($AE::FromHandle($fg)); $seenHandles[[int64]$fg]=$true }catch{} }
}
foreach($p in ($procs | Select-Object -First 6)){
  $h=[int64]$p.MainWindowHandle
  if(-not $seenHandles[$h]){ try{ [void]$roots.Add($AE::FromHandle($p.MainWindowHandle)); $seenHandles[$h]=$true }catch{} }
}
$tb=[LW]::FindWindow('Shell_TrayWnd',$null); if($tb -ne [IntPtr]::Zero){ try{ [void]$roots.Add($AE::FromHandle($tb)) }catch{} }
$scr=[System.Windows.Forms.Screen]::FromPoint([System.Windows.Forms.Cursor]::Position).Bounds
foreach($root in $roots){ if(-not $root){continue}
  try { $els=$root.FindAll([System.Windows.Automation.TreeScope]::Descendants,$or) } catch { continue }
  foreach($e in $els){
    try {
      $c=$e.Current; if($c.IsOffscreen){continue}; $r=$c.BoundingRectangle
      if($r.Width -le 2 -or $r.Height -le 2){continue}
      $cx=$r.X+$r.Width/2; $cy=$r.Y+$r.Height/2
      if($cx -lt $scr.X -or $cx -gt ($scr.X+$scr.Width) -or $cy -lt $scr.Y -or $cy -gt ($scr.Y+$scr.Height)){continue}
      $n=(Label $e).Trim(); if(-not $n){continue}
      $s= if($n -ieq $q){0} elseif($n -like "$q*"){1} elseif($n -like "*$q*"){2} else {99}
      if($s -lt $score){ $score=$s; $best=$r; if($s -eq 0){break} }
    } catch {}
  }
  if($score -eq 0){break} }
if(-not $best){ "NOTFOUND"; return }
$cx=$best.X+$best.Width/2; $cy=$best.Y+$best.Height/2
"{0} {1}" -f [Math]::Round(($cx-$scr.X)/$scr.Width,4),[Math]::Round(($cy-$scr.Y)/$scr.Height,4)`, 14000)).trim();
  const m = out.match(/(-?[0-9.]+)\s+(-?[0-9.]+)/);
  if (!m) return null;
  const x = parseFloat(m[1]), y = parseFloat(m[2]);
  return (x >= 0 && x <= 1 && y >= 0 && y <= 1) ? { x, y } : null;
}

// Hybrid point locator: tries exact query then normalized UI query across UIA controls + word-level OCR.
async function locate(query) {
  for (const cand of candidateQueries(query)) {
    const hit = (await locateElement(cand).catch(() => null)) || (await locateText(cand).catch(() => null));
    if (hit) return hit;
  }
  return null;
}

module.exports = {
  open, focus, foregroundWindow, windows, uiList, uiClick, screenText, clickText,
  locateText, locateElement, locate, resolveCanonicalApp, candidateQueries, setCaptureGuard, isUrl, isPath
};
