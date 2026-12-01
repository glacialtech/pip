//! Microsoft Office (Word / Excel / PowerPoint / Outlook) through Office's own COM
//! object model. Attaches to the instance the user already has open (so edits land in
//! their current document) and only launches Office when nothing is running. Every
//! structured action has an escape hatch: `script`, a PowerShell snippet with the live
//! COM objects pre-bound, which exposes the complete object model.

use base64::Engine;
use serde_json::{json, Value};

const PRELUDE: &str = r#"$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$a = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('__ARGS__')) | ConvertFrom-Json
$script:launched = $false
function Get-App($id) {
  try { [Runtime.InteropServices.Marshal]::GetActiveObject($id) }
  catch { $script:launched = $true; New-Object -ComObject $id }
}
function Exp($p) {
  if (-not $p) { return $null }
  $p = [string]$p
  if ($p.StartsWith('~')) { $p = Join-Path $env:USERPROFILE $p.Substring(1).TrimStart('\','/') }
  [IO.Path]::GetFullPath([Environment]::ExpandEnvironmentVariables($p))
}
function DefaultPath($name, $ext) {
  $base = [IO.Path]::GetFileNameWithoutExtension([string]$name); if (-not $base) { $base = 'Untitled' }
  Join-Path ([Environment]::GetFolderPath('MyDocuments')) ($base + $ext)
}
function Clip($s, $n) { $s = [string]$s; if ($s.Length -gt $n) { $s.Substring(0, $n) + "`n… (truncated)" } else { $s } }
function Rgb($hex) {
  $h = ([string]$hex).TrimStart('#'); if ($h.Length -ne 6) { return $null }
  $r = [Convert]::ToInt32($h.Substring(0,2),16); $g = [Convert]::ToInt32($h.Substring(2,2),16); $b = [Convert]::ToInt32($h.Substring(4,2),16)
  $r + 256*$g + 65536*$b
}
function Grid($rows) {
  $rows = @($rows); $rc = $rows.Count; $cc = 1
  foreach ($row in $rows) { $cc = [Math]::Max($cc, @($row).Count) }
  $arr = New-Object 'object[,]' $rc, $cc
  for ($i = 0; $i -lt $rc; $i++) { $cells = @($rows[$i]); for ($j = 0; $j -lt $cells.Count; $j++) { $arr[$i, $j] = $cells[$j] } }
  ,@($arr, $rc, $cc)
}
"#;

const WORD: &str = r#"
$w = Get-App 'Word.Application'; $w.Visible = $true
function Doc { if ($w.Documents.Count -eq 0) { [void]$w.Documents.Add() }; $w.ActiveDocument }
function EndRange($d) {
  $start = $d.Content.End - 1
  if ($d.Content.Text.Trim().Length -gt 0) { $d.Content.InsertParagraphAfter(); $start = $d.Content.End - 1 }
  $d.Range($start, $start)
}
$styles = @{ normal=-1; heading1=-2; heading2=-3; heading3=-4; title=-63; subtitle=-75; bullet=-49; bullets=-49; numbered=-50; quote=-181 }
switch ([string]$a.action) {
  'status' {
    $names = @($w.Documents | ForEach-Object { $_.Name })
    "Word documents open: " + $(if ($names.Count) { $names -join ', ' } else { '(none)' }) + $(if ($w.Documents.Count) { " | active: " + $w.ActiveDocument.FullName + " (" + $w.ActiveDocument.Words.Count + " words)" } else { '' })
  }
  'new' { $d = $w.Documents.Add(); "created a new blank document ($($d.Name))" }
  'open' { $d = $w.Documents.Open((Exp $a.path)); "opened $($d.FullName)" }
  'read' {
    $d = Doc; $t = ([string]$d.Content.Text) -replace "`r`a`r`a", "`n" -replace "`r`a", "`t" -replace "`a", '' -replace "`r", "`n"
    "$($d.Name) — $($d.Paragraphs.Count) paragraphs, $($d.Words.Count) words, $($d.Tables.Count) tables:`n" + (Clip $t 7000)
  }
  'write' {
    $d = Doc; $txt = ([string]$a.text) -replace "`r?`n", "`r"
    if ($a.at -eq 'cursor') { $w.Selection.TypeText($txt); $r = $null } else { $r = EndRange $d; $r.Text = $txt }
    if ($r) {
      $key = ([string]$a.style).ToLower() -replace '[ _-]', ''
      if ($key -and $styles.ContainsKey($key)) { $r.Style = $styles[$key] } elseif ($a.style) { try { $r.Style = [string]$a.style } catch {} }
      if ($null -ne $a.bold) { $r.Font.Bold = [int][bool]$a.bold }
      if ($null -ne $a.italic) { $r.Font.Italic = [int][bool]$a.italic }
      if ($a.size) { $r.Font.Size = [double]$a.size }
      if ($a.font) { $r.Font.Name = [string]$a.font }
      if ($a.color) { $c = Rgb $a.color; if ($null -ne $c) { $r.Font.Color = $c } }
      if ($a.align) { $r.ParagraphFormat.Alignment = @{ left=0; center=1; right=2; justify=3 }[[string]$a.align] }
    }
    "wrote $(([string]$a.text).Length) chars into $($d.Name)"
  }
  'replace' {
    $d = Doc; $f = $d.Content.Find
    $ok = $f.Execute([string]$a.find, [bool]$a.match_case, $false, $false, $false, $false, $true, 1, $false, [string]$a.replace, 2)
    "replace '$($a.find)' -> '$($a.replace)': " + $(if ($ok) { 'done' } else { 'no matches' })
  }
  'table' {
    $d = Doc; $g = Grid $a.cells; $arr = $g[0]; $rc = $g[1]; $cc = $g[2]
    $t = $d.Tables.Add((EndRange $d), $rc, $cc); $t.Borders.Enable = $true
    try { $t.Style = 'Grid Table 4 - Accent 1' } catch {}
    for ($i = 0; $i -lt $rc; $i++) { for ($j = 0; $j -lt $cc; $j++) { $t.Cell($i+1, $j+1).Range.Text = [string]$arr[$i, $j] } }
    $t.Rows.Item(1).Range.Font.Bold = 1
    "added a $rc x $cc table"
  }
  'page_break' { $d = Doc; (EndRange $d).InsertBreak(7); "inserted a page break" }
  'save' {
    $d = Doc
    $p = if ($a.path) { Exp $a.path } elseif (-not $d.Path) { DefaultPath $d.Name '.docx' } else { $null }
    if ($p) { $fmt = if ($p -match '\.pdf$') { 17 } elseif ($p -match '\.txt$') { 2 } elseif ($p -match '\.rtf$') { 6 } else { 16 }; $d.SaveAs2($p, $fmt); "saved to $p" }
    else { $d.Save(); "saved $($d.FullName)" }
  }
  'script' { $doc = Doc; & ([ScriptBlock]::Create([string]$a.script)) | Out-String -Width 200 }
  default { "error: unknown Word action '$($a.action)' (status, new, open, read, write, replace, table, page_break, save, script)" }
}
"#;

const EXCEL: &str = r#"
$x = Get-App 'Excel.Application'; $x.Visible = $true
function WB { if ($x.Workbooks.Count -eq 0) { [void]$x.Workbooks.Add() }; $x.ActiveWorkbook }
function WS {
  $b = WB
  if ($a.sheet) { try { $b.Worksheets.Item([string]$a.sheet) } catch { $s = $b.Worksheets.Add(); $s.Name = [string]$a.sheet; $s } }
  else { $b.ActiveSheet }
}
function Rg($s) { if ($a.range) { return ,$s.Range([string]$a.range) } else { return ,$s.UsedRange } }
switch ([string]$a.action) {
  'status' {
    $books = @($x.Workbooks | ForEach-Object { $_.Name })
    if (-not $books.Count) { "Excel: no workbooks open"; break }
    $b = $x.ActiveWorkbook
    "Excel workbooks: " + ($books -join ', ') + " | active: " + $b.FullName + " | sheets: " + (@($b.Worksheets | ForEach-Object { $_.Name }) -join ', ') + " | active sheet " + $b.ActiveSheet.Name + " uses " + $b.ActiveSheet.UsedRange.Address(0,0)
  }
  'new' { $b = $x.Workbooks.Add(); "created a new workbook ($($b.Name))" }
  'open' { $b = $x.Workbooks.Open((Exp $a.path)); "opened $($b.FullName)" }
  'read' {
    $s = WS; $r = Rg $s; $v = $r.Value2
    $rc = [Math]::Min($r.Rows.Count, 300); $cc = [Math]::Min($r.Columns.Count, 40)
    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("$($s.Name)!$($r.Address(0,0)) ($($r.Rows.Count) rows x $($r.Columns.Count) cols, tab-separated):")
    if ($r.Count -eq 1) { $lines.Add([string]$v) }
    else { for ($i = 1; $i -le $rc; $i++) { $row = for ($j = 1; $j -le $cc; $j++) { [string]$v[$i, $j] }; $lines.Add(($row -join "`t")) } }
    Clip ($lines -join "`n") 9000
  }
  'write' {
    $s = WS; $g = Grid $a.values; $arr = $g[0]
    $start = if ($a.range) { [string]$a.range } else { 'A1' }
    $t = $s.Range($start).Cells.Item(1,1).Resize($g[1], $g[2]); $t.Formula = $arr
    if ($a.bold_header) { $t.Rows.Item(1).Font.Bold = $true }
    "wrote $($g[1]) x $($g[2]) cells to $($s.Name)!$($t.Address(0,0))"
  }
  'add_sheet' { $b = WB; $s = $b.Worksheets.Add(); if ($a.sheet) { $s.Name = [string]$a.sheet }; "added sheet $($s.Name)" }
  'chart' {
    $s = WS; $r = $s.Range([string]$a.range); $u = $s.UsedRange
    $co = $s.ChartObjects().Add($u.Left + $u.Width + 24, $u.Top, 480, 300)
    $co.Chart.SetSourceData($r)
    $types = @{ column=51; bar=57; line=4; pie=5; scatter=-4169; area=1; doughnut=-4120 }
    if ($a.chart_type -and $types.ContainsKey([string]$a.chart_type)) { $co.Chart.ChartType = $types[[string]$a.chart_type] }
    if ($a.title) { $co.Chart.HasTitle = $true; $co.Chart.ChartTitle.Text = [string]$a.title }
    "added a $($a.chart_type) chart of $($r.Address(0,0))"
  }
  'format' {
    $s = WS; $r = Rg $s
    if ($null -ne $a.bold) { $r.Font.Bold = [bool]$a.bold }
    if ($a.fill) { $c = Rgb $a.fill; if ($null -ne $c) { $r.Interior.Color = $c } }
    if ($a.color) { $c = Rgb $a.color; if ($null -ne $c) { $r.Font.Color = $c } }
    if ($a.number_format) { $r.NumberFormat = [string]$a.number_format }
    if ($a.borders) { $r.Borders.LineStyle = 1 }
    if ($a.autofit -or -not ($a.bold -or $a.fill -or $a.color -or $a.number_format -or $a.borders)) { [void]$r.Columns.AutoFit() }
    "formatted $($s.Name)!$($r.Address(0,0))"
  }
  'sort' {
    $s = WS; $r = Rg $s; $key = $s.Range([string]$a.key)
    [void]$r.Sort($key, $(if ($a.descending) { 2 } else { 1 }), [Type]::Missing, [Type]::Missing, 1, [Type]::Missing, 1, $(if ($a.has_header -eq $false) { 2 } else { 1 }))
    "sorted $($r.Address(0,0)) by $($a.key)"
  }
  'save' {
    $b = WB
    $p = if ($a.path) { Exp $a.path } elseif (-not $b.Path) { DefaultPath $b.Name '.xlsx' } else { $null }
    if (-not $p) { $b.Save(); "saved $($b.FullName)"; break }
    if ($p -match '\.pdf$') { $b.ActiveSheet.ExportAsFixedFormat(0, $p); "exported PDF to $p" }
    else { $fmt = if ($p -match '\.csv$') { 6 } elseif ($p -match '\.xlsm$') { 52 } else { 51 }; $x.DisplayAlerts = $false; $b.SaveAs($p, $fmt); $x.DisplayAlerts = $true; "saved to $p" }
  }
  'script' { $wb = WB; $ws = $wb.ActiveSheet; & ([ScriptBlock]::Create([string]$a.script)) | Out-String -Width 200 }
  default { "error: unknown Excel action '$($a.action)' (status, new, open, read, write, add_sheet, chart, format, sort, save, script)" }
}
"#;

const POWERPOINT: &str = r#"
$p = Get-App 'PowerPoint.Application'
function Pres {
  if ($p.Presentations.Count -eq 0) { [void]$p.Presentations.Add(-1) }
  try { $p.ActivePresentation } catch { $p.Presentations.Item($p.Presentations.Count) }
}
function SlideText($s) { (@($s.Shapes | Where-Object { $_.HasTextFrame -and $_.TextFrame.HasText } | ForEach-Object { $_.TextFrame.TextRange.Text.Replace("`r", ' / ') }) -join ' | ') }
function SetBody($s, $body) {
  $txt = (@($body) -join "`r") -replace "`r?`n", "`r"
  foreach ($ph in $s.Shapes.Placeholders) { if ($ph.PlaceholderFormat.Type -in 2, 7) { $ph.TextFrame.TextRange.Text = $txt; return } }
  [void]$s.Shapes.AddTextbox(1, 60, 140, 840, 340).TextFrame.TextRange.InsertAfter($txt)
}
switch ([string]$a.action) {
  'status' {
    $names = @($p.Presentations | ForEach-Object { $_.Name })
    if (-not $names.Count) { "PowerPoint: no presentations open"; break }
    $pr = Pres; "PowerPoint presentations: " + ($names -join ', ') + " | active: " + $pr.FullName + " ($($pr.Slides.Count) slides)"
  }
  'new' { $pr = $p.Presentations.Add(-1); "created a new presentation ($($pr.Name))" }
  'open' { $pr = $p.Presentations.Open((Exp $a.path)); "opened $($pr.FullName)" }
  'read' {
    $pr = Pres
    $out = for ($i = 1; $i -le $pr.Slides.Count; $i++) { "Slide ${i}: " + (SlideText $pr.Slides.Item($i)) }
    Clip ("$($pr.Name) — $($pr.Slides.Count) slides`n" + ($out -join "`n")) 8000
  }
  'add_slide' {
    $pr = Pres; $idx = if ($a.slide) { [int]$a.slide } else { $pr.Slides.Count + 1 }
    $layouts = @{ title=1; content=2; two_column=3; title_only=11; blank=12 }
    $lay = if ($a.layout -and $layouts.ContainsKey([string]$a.layout)) { $layouts[[string]$a.layout] } elseif ($a.body) { 2 } elseif ($pr.Slides.Count -eq 0) { 1 } else { 11 }
    $s = $pr.Slides.Add($idx, $lay)
    if ($a.title -and $s.Shapes.HasTitle) { $s.Shapes.Title.TextFrame.TextRange.Text = [string]$a.title }
    if ($a.body) { SetBody $s $a.body }
    if ($a.notes) { $s.NotesPage.Shapes.Placeholders.Item(2).TextFrame.TextRange.Text = [string]$a.notes }
    if ($a.image) { [void]$s.Shapes.AddPicture((Exp $a.image), 0, -1, 520, 150) }
    try { $p.ActiveWindow.View.GotoSlide($idx) } catch {}
    "added slide $idx" + $(if ($a.title) { " ('$($a.title)')" } else { '' })
  }
  'set_text' {
    $pr = Pres; $s = $pr.Slides.Item([int]$a.slide)
    if ($a.title -and $s.Shapes.HasTitle) { $s.Shapes.Title.TextFrame.TextRange.Text = [string]$a.title }
    if ($a.body) { SetBody $s $a.body }
    if ($a.notes) { $s.NotesPage.Shapes.Placeholders.Item(2).TextFrame.TextRange.Text = [string]$a.notes }
    "updated slide $($a.slide)"
  }
  'image' { $pr = Pres; $s = $pr.Slides.Item([int]$a.slide); [void]$s.Shapes.AddPicture((Exp $a.image), 0, -1, 520, 150); "added the image to slide $($a.slide)" }
  'delete_slide' { $pr = Pres; $pr.Slides.Item([int]$a.slide).Delete(); "deleted slide $($a.slide)" }
  'theme' { $pr = Pres; $pr.ApplyTheme((Exp $a.path)); "applied theme $($a.path)" }
  'goto' { try { $p.ActiveWindow.View.GotoSlide([int]$a.slide) } catch { (Pres).SlideShowWindow.View.GotoSlide([int]$a.slide) }; "went to slide $($a.slide)" }
  'present' { $pr = Pres; $ss = $pr.SlideShowSettings; $ss.StartingSlide = $(if ($a.slide) { [int]$a.slide } else { 1 }); $ss.EndingSlide = $pr.Slides.Count; [void]$ss.Run(); "slideshow started" }
  'next' { (Pres).SlideShowWindow.View.Next(); "next slide" }
  'previous' { (Pres).SlideShowWindow.View.Previous(); "previous slide" }
  'end_show' { (Pres).SlideShowWindow.View.Exit(); "slideshow ended" }
  'save' {
    $pr = Pres
    $path = if ($a.path) { Exp $a.path } elseif (-not $pr.Path) { DefaultPath $pr.Name '.pptx' } else { $null }
    if ($path) { $fmt = if ($path -match '\.pdf$') { 32 } else { 24 }; $pr.SaveAs($path, $fmt); "saved to $path" } else { $pr.Save(); "saved $($pr.FullName)" }
  }
  'script' { $pres = Pres; & ([ScriptBlock]::Create([string]$a.script)) | Out-String -Width 200 }
  default { "error: unknown PowerPoint action '$($a.action)' (status, new, open, read, add_slide, set_text, image, delete_slide, theme, goto, present, next, previous, end_show, save, script)" }
}
"#;

const OUTLOOK: &str = r#"
$o = Get-App 'Outlook.Application'; $ns = $o.GetNamespace('MAPI')
switch ([string]$a.action) {
  'status' { "Outlook profile: $($ns.CurrentUser.Name) | unread in Inbox: $($ns.GetDefaultFolder(6).UnReadItemCount)" }
  'inbox' {
    $items = $ns.GetDefaultFolder(6).Items; $items.Sort('[ReceivedTime]', $true)
    $n = if ($a.count) { [int]$a.count } else { 10 }; $i = 0; $out = @()
    foreach ($m in $items) { if ($i -ge $n) { break }; $i++; $out += "$i. $(if ($m.UnRead) { '[unread] ' })$($m.SenderName) — $($m.Subject) ($($m.ReceivedTime))" }
    $out -join "`n"
  }
  'read' {
    $items = $ns.GetDefaultFolder(6).Items; $items.Sort('[ReceivedTime]', $true)
    $m = $items.Item([int]$(if ($a.index) { $a.index } else { 1 }))
    "From: $($m.SenderName)`nSubject: $($m.Subject)`nReceived: $($m.ReceivedTime)`n`n" + (Clip $m.Body 5000)
  }
  'calendar' {
    $items = $ns.GetDefaultFolder(9).Items; $items.IncludeRecurrences = $true; $items.Sort('[Start]')
    $from = (Get-Date).Date; $to = $from.AddDays($(if ($a.days) { [int]$a.days } else { 7 }))
    $f = "[Start] >= '" + $from.ToString('g') + "' AND [Start] < '" + $to.ToString('g') + "'"
    $out = foreach ($e in $items.Restrict($f)) { "$($e.Start.ToString('ddd dd MMM HH:mm')) — $($e.Subject)$(if ($e.Location) { ' @ ' + $e.Location })" }
    if ($out) { $out -join "`n" } else { 'no events in that window' }
  }
  'draft' {
    $m = $o.CreateItem(0); if ($a.to) { $m.To = [string]$a.to }; if ($a.cc) { $m.CC = [string]$a.cc }
    $m.Subject = [string]$a.subject; $m.Body = [string]$a.body; $m.Display()
    "opened a draft to $($a.to) — the user reviews it and presses Send themselves"
  }
  'event' {
    $e = $o.CreateItem(1); $e.Subject = [string]$a.subject; $e.Start = [datetime]$a.start
    $e.Duration = $(if ($a.minutes) { [int]$a.minutes } else { 30 }); if ($a.location) { $e.Location = [string]$a.location }; if ($a.body) { $e.Body = [string]$a.body }
    $e.Display(); "opened a new calendar event '$($a.subject)' at $($a.start) for the user to save"
  }
  'script' { & ([ScriptBlock]::Create([string]$a.script)) | Out-String -Width 200 }
  default { "error: unknown Outlook action '$($a.action)' (status, inbox, read, calendar, draft, event, script)" }
}
"#;

fn app_body(app: &str) -> Option<&'static str> {
    let a = app.trim().to_lowercase().replace("microsoft ", "");
    match a.as_str() {
        "word" | "winword" | "doc" | "docx" => Some(WORD),
        "excel" | "xlsx" | "spreadsheet" | "sheets" => Some(EXCEL),
        "powerpoint" | "ppt" | "pptx" | "slides" | "power point" => Some(POWERPOINT),
        "outlook" | "mail" | "email" => Some(OUTLOOK),
        _ => None,
    }
}

/// Run via a temp .ps1 (UTF-8 with BOM so Windows PowerShell 5.1 reads non-ASCII text
/// correctly) — avoids the ~32K command-line limit for large tables/documents.
fn run_script_file(script: &str) -> String {
    let path = std::env::temp_dir().join(format!("pip-office-{}.ps1", uuid::Uuid::new_v4()));
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(script.as_bytes());
    if let Err(e) = std::fs::write(&path, bytes) {
        return format!("error: couldn't stage the Office script: {}", e);
    }
    let mut proc = std::process::Command::new("powershell.exe");
    proc.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(&path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        proc.creation_flags(0x08000000);
    }
    let out = match proc.output() {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if s.is_empty() {
                let e = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if e.is_empty() { "ok".into() } else { format!("error: {}", e.chars().take(400).collect::<String>()) }
            } else {
                s
            }
        }
        Err(e) => format!("error: {}", e),
    };
    let _ = std::fs::remove_file(&path);
    out
}

#[cfg(test)]
mod tests {
    use super::run;
    use serde_json::json;

    /// Drives real Office. Run manually: OFFICE_TEST_DIR=<dir> cargo test office_live -- --ignored --nocapture
    #[test]
    #[ignore]
    fn office_live() {
        let dir = std::env::var("OFFICE_TEST_DIR").unwrap_or_else(|_| std::env::temp_dir().display().to_string());
        let steps = vec![
            json!({"app":"word","action":"new"}),
            json!({"app":"word","action":"write","text":"Quarterly Report","style":"heading1"}),
            json!({"app":"word","action":"write","text":"Sales grew 12% — strong quarter.\nSecond line.","bold":false}),
            json!({"app":"word","action":"table","cells":[["Region","Q1"],["North","120"],["South","95"]]}),
            json!({"app":"word","action":"replace","find":"strong","replace":"record"}),
            json!({"app":"word","action":"read"}),
            json!({"app":"word","action":"save","path": format!("{}\\pip-test.docx", dir)}),
            json!({"app":"word","action":"save","path": format!("{}\\pip-test.pdf", dir)}),
            json!({"app":"word","action":"status"}),
            json!({"app":"word","action":"script","script":"$doc.Close(0); if ($w.Documents.Count -eq 0) { $w.Quit() }; 'closed'"}),
            json!({"app":"excel","action":"new"}),
            json!({"app":"excel","action":"write","range":"A1","values":[["Item","Cost"],["Rent","1200"],["Food","400"],["Total","=SUM(B2:B3)"]],"bold_header":true}),
            json!({"app":"excel","action":"format","range":"B2:B4","number_format":"$#,##0"}),
            json!({"app":"excel","action":"chart","range":"A1:B3","chart_type":"pie","title":"Budget"}),
            json!({"app":"excel","action":"read"}),
            json!({"app":"excel","action":"save","path": format!("{}\\pip-test.xlsx", dir)}),
            json!({"app":"excel","action":"script","script":"$wb.Close($false); if ($x.Workbooks.Count -eq 0) { $x.Quit() }; 'closed'"}),
            json!({"app":"powerpoint","action":"new"}),
            json!({"app":"powerpoint","action":"add_slide","title":"Pip Deck"}),
            json!({"app":"powerpoint","action":"add_slide","title":"Agenda","body":["Intro","Numbers","Next steps"],"notes":"keep it short"}),
            json!({"app":"powerpoint","action":"read"}),
            json!({"app":"powerpoint","action":"save","path": format!("{}\\pip-test.pptx", dir)}),
            json!({"app":"powerpoint","action":"script","script":"$pres.Close(); if ($p.Presentations.Count -eq 0) { $p.Quit() }; 'closed'"}),
        ];
        for s in steps {
            let r = run(&s);
            println!("{} {} -> ok={} {}", s["app"], s["action"], r["ok"], r["result"]);
        }
    }
}

pub fn run(args: &Value) -> Value {
    let app = args.get("app").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let Some(body) = app_body(&app) else {
        let e = format!("error: unknown Office app '{}' — use word, excel, powerpoint, or outlook", app);
        return json!({ "tool": "office", "ok": false, "error": e, "result": e });
    };
    let payload = base64::engine::general_purpose::STANDARD.encode(args.to_string());
    let script = format!(
        "{}try {{\n{}\n}} catch {{ \"error: \" + $_.Exception.Message + $(if ($_.Exception.Message -match '80040154|Class not registered|Invalid class string') {{ ' (Microsoft Office desktop isn''t installed for this app — the new Outlook/web apps have no automation)' }} else {{ '' }}) }}",
        PRELUDE.replace("__ARGS__", &payload),
        body
    );
    let out = run_script_file(&script);
    let ok = !out.trim_start().starts_with("error");
    let out: String = out.chars().take(10_000).collect();
    json!({ "tool": "office", "ok": ok, "result": out, "error": if ok { Value::Null } else { json!(out) } })
}
