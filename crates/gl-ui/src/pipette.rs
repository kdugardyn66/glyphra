//! The pipette: picks the colour under the pointer anywhere on the screen, in any app.
//!
//! The web view cannot see outside its window, so the desktop asks the system for it: macOS has a
//! colour sampler with a magnifier, Windows gets a small overlay that follows the pointer. Where
//! the system offers nothing the page falls back to a pipette over its own window.

use std::process::{Command, Stdio};

/// `Ok(Some("#RRGGBB"))` for a picked colour, `Ok(None)` when cancelled, `Err` when this system has no pipette.
pub fn sample() -> Result<Option<String>, String> {
    let text = run()?;
    if let Some(at) = text.find('#') {
        let hex: String = text[at..].chars().take(7).collect();
        if hex.len() == 7 && hex[1..].chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(Some(hex.to_uppercase()));
        }
    }
    if text.contains("CANCEL") { Ok(None) } else { Err(format!("no colour: {}", text.trim())) }
}

fn output(mut command: Command) -> Result<String, String> {
    let out = command.stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    Ok(format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

#[cfg(target_os = "macos")]
fn run() -> Result<String, String> {
    // NSColorSampler: the system pipette with its magnifier
    const SCRIPT: &str = r##"
ObjC.import('AppKit');
var app = $.NSApplication.sharedApplication;
app.setActivationPolicy($.NSApplicationActivationPolicyAccessory);
var out = 'CANCEL', done = false;
var sampler = $.NSColorSampler.alloc.init;
sampler.showSamplingInterfaceWithSelectionHandler(function (c) {
  try {
    var rgb = c.colorUsingColorSpace($.NSColorSpace.sRGBColorSpace);
    var h = function (v) { var s = Math.round(v * 255).toString(16); return s.length < 2 ? '0' + s : s; };
    out = '#' + h(rgb.redComponent) + h(rgb.greenComponent) + h(rgb.blueComponent);
  } catch (e) {}
  done = true;
});
while (!done) { $.NSRunLoop.currentRunLoop.runUntilDate($.NSDate.dateWithTimeIntervalSinceNow(0.05)); }
out;
"##;
    let mut c = Command::new("osascript");
    c.args(["-l", "JavaScript", "-e", SCRIPT]);
    output(c)
}

#[cfg(target_os = "windows")]
fn run() -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const SCRIPT: &str = r##"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class Pip {
  [StructLayout(LayoutKind.Sequential)] public struct PT { public int X; public int Y; }
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out PT p);
  [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr h, IntPtr dc);
  [DllImport("gdi32.dll")] public static extern uint GetPixel(IntPtr dc, int x, int y);
  [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int k);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public static string At() {
    PT p; GetCursorPos(out p);
    IntPtr dc = GetDC(IntPtr.Zero); uint c = GetPixel(dc, p.X, p.Y); ReleaseDC(IntPtr.Zero, dc);
    return String.Format("#{0:X2}{1:X2}{2:X2}", c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF);
  }
}
"@
[Pip]::SetProcessDPIAware() | Out-Null
$vs = [System.Windows.Forms.SystemInformation]::VirtualScreen
$script:res = 'CANCEL'
$cap = New-Object System.Windows.Forms.Form
$cap.FormBorderStyle = 'None'; $cap.StartPosition = 'Manual'; $cap.Bounds = $vs; $cap.TopMost = $true
$cap.ShowInTaskbar = $false; $cap.Opacity = 0.01; $cap.BackColor = [System.Drawing.Color]::White
$cap.Cursor = [System.Windows.Forms.Cursors]::Cross
$sw = New-Object System.Windows.Forms.Form
$sw.FormBorderStyle = 'None'; $sw.StartPosition = 'Manual'; $sw.Size = New-Object System.Drawing.Size(110, 44); $sw.TopMost = $true; $sw.ShowInTaskbar = $false
$lbl = New-Object System.Windows.Forms.Label
$lbl.Dock = 'Fill'; $lbl.TextAlign = 'MiddleCenter'; $lbl.Font = New-Object System.Drawing.Font('Segoe UI', 10, [System.Drawing.FontStyle]::Bold)
$sw.Controls.Add($lbl)
$finish = { param($v) $script:res = $v; $timer.Stop(); $sw.Close(); $cap.Close() }
$timer = New-Object System.Windows.Forms.Timer
$timer.Interval = 30
$timer.Add_Tick({
  $hex = [Pip]::At()
  $col = [System.Drawing.ColorTranslator]::FromHtml($hex)
  $lbl.Text = $hex; $lbl.BackColor = $col
  $lbl.ForeColor = if (($col.R * 0.3 + $col.G * 0.59 + $col.B * 0.11) -gt 140) { [System.Drawing.Color]::Black } else { [System.Drawing.Color]::White }
  $pos = [System.Windows.Forms.Cursor]::Position
  $sw.Location = New-Object System.Drawing.Point(($pos.X + 26), ($pos.Y + 26))
  if ([Pip]::GetAsyncKeyState(0x1B) -band 0x8000) { & $finish 'CANCEL' }
  elseif ([Pip]::GetAsyncKeyState(0x0D) -band 0x8000) { & $finish $hex }
})
$cap.Add_MouseDown({ param($s, $e) if ($e.Button -eq 'Left') { & $finish ([Pip]::At()) } else { & $finish 'CANCEL' } })
$cap.Add_Shown({ $cap.Activate(); $sw.Show(); $timer.Start() })
[System.Windows.Forms.Application]::Run($cap)
Write-Output $script:res
"##;
    let path = std::env::temp_dir().join(format!("glyphra-pipette-{}.ps1", std::process::id()));
    std::fs::write(&path, SCRIPT).map_err(|e| e.to_string())?;
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File"]).arg(&path).creation_flags(0x0800_0000);
    let out = output(c);
    let _ = std::fs::remove_file(&path);
    out
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn run() -> Result<String, String> {
    // `xcolor` is a small, common X11 pipette; without it the page uses its own
    output(Command::new("xcolor"))
}
