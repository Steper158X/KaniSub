# Drives a real top-level window of one process without taking the mouse:
#   window.ps1 -Id <pid> -Do size  -W 1600 -H 900 [-X 40 -Y 40]
#   window.ps1 -Id <pid> -Do shot  -Out file.png          (PrintWindow, works behind other windows)
#   window.ps1 -Id <pid> -Do list
#   window.ps1 -Id <pid> -Do click -X 10 -Y 10 [-Mods shift|ctrl|alt] [-Clicks 2] [-Button right|middle]   (client pixels, posted messages)
#   window.ps1 -Id <pid> -Do drag  -X 10 -Y 10 -X2 90 -Y2 10 [-Steps 20] [-Button right] [-Mods ..]
#   window.ps1 -Id <pid> -Do move  -X 10 -Y 10
#   window.ps1 -Id <pid> -Do wheel -X 10 -Y 10 -Delta -120 [-Count 5]
#   window.ps1 -Id <pid> -Do key   -Keys 0x28,0x0D        [-Mods ..]   (virtual keys)
#   window.ps1 -Id <pid> -Do layout -Text 0000041e        (the window's keyboard: Thai Kedmanee)
#   window.ps1 -Id <pid> -Do text  -Text abc
#   window.ps1 -Id <pid> -Do close
param([int]$Id, [string]$Do, [int]$X = 40, [int]$Y = 40, [int]$X2, [int]$Y2, [int]$W = 1600, [int]$H = 900,
      [string]$Out, [string]$Title = '', [string]$Mods = '', [int]$Clicks = 1, [int]$Steps = 20, [int]$Delta = -120, [int]$Count = 1,
      [int[]]$Keys = @(), [string]$Text = '', [string]$Button = 'left')
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Text; using System.Drawing; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Win {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int s);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool on);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] static extern bool SetKeyboardState(byte[] s);
  [DllImport("user32.dll")] static extern bool GetKeyboardState(byte[] s);
  [DllImport("user32.dll")] public static extern IntPtr LoadKeyboardLayoutW([MarshalAs(UnmanagedType.LPWStr)] string id, uint f);
  [DllImport("user32.dll")] static extern uint MapVirtualKeyW(uint c, uint t);
  // Holds modifier keys down for the window's thread only: the keyboard state is shared while threads are attached.
  public static void Hold(IntPtr h, bool shift, bool ctrl, bool alt, bool on) { uint p; uint t = GetWindowThreadProcessId(h, out p); uint me = GetCurrentThreadId();
    if (on) AttachThreadInput(me, t, true);
    var s = new byte[256]; GetKeyboardState(s);
    if (shift) { s[0x10] = s[0xA0] = (byte)(on ? 0x80 : 0); } if (ctrl) { s[0x11] = s[0xA2] = (byte)(on ? 0x80 : 0); }
    if (alt) { s[0x12] = s[0xA4] = (byte)(on ? 0x80 : 0); }
    SetKeyboardState(s); if (!on) AttachThreadInput(me, t, false); }
  public static void Key(IntPtr h, int vk) { long scan = MapVirtualKeyW((uint)vk, 0); long ext = (vk >= 0x21 && vk <= 0x2E) ? 1L << 24 : 0;
    PostMessageW(h, 0x100, (IntPtr)vk, (IntPtr)(1 | scan << 16 | ext)); PostMessageW(h, 0x101, (IntPtr)vk, (IntPtr)(0xC0000001L | scan << 16 | ext)); }
  public struct RECT { public int L, T, R, B; } public struct POINT { public int X, Y; }
  public static List<object[]> Of(uint pid) {
    var found = new List<object[]>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid && IsWindowVisible(h)) { var t = new StringBuilder(300); GetWindowTextW(h, t, 300); var c = new StringBuilder(300); GetClassNameW(h, c, 300);
        RECT r; GetWindowRect(h, out r); found.Add(new object[] { h, t.ToString(), c.ToString(), r.L, r.T, r.R - r.L, r.B - r.T }); } return true; }, IntPtr.Zero);
    return found; }
  static Bitmap Of(IntPtr h, out RECT f) {
    RECT w; GetWindowRect(h, out w); if (DwmGetWindowAttribute(h, 9, out f, 16) != 0) f = w;
    using (var b = new Bitmap(w.R - w.L, w.B - w.T)) { using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); }
      return b.Clone(new Rectangle(f.L - w.L, f.T - w.T, f.R - f.L, f.B - f.T), b.PixelFormat); } }
  // The window, and over it the popups of the same process (menus, lists, hints).
  public static void Shot(IntPtr h, IntPtr[] popups, string file) {
    RECT f, p; using (var b = Of(h, out f)) { using (var g = Graphics.FromImage(b)) foreach (var popup in popups)
      using (var o = Of(popup, out p)) { o.MakeTransparent(Color.FromArgb(0, 0, 0)); g.DrawImage(o, p.L - f.L, p.T - f.T); } b.Save(file); } }
}
'@
[void][Win]::SetProcessDpiAwarenessContext([IntPtr](-4))
$all = @([Win]::Of($Id) | ? { $_[5] -gt 1 -and $_[1] -match $Title })
if ($Do -eq 'list') { $all | % { $_ -join ' | ' }; return }
$w0 = $all | sort { -($_[5] * $_[6]) } | select -First 1
if (-not $w0) { throw "no visible window of process $Id" }
$h0 = $w0[0]
function At($x, $y) { [IntPtr](($y -shl 16) -bor ($x -band 0xffff)) }
$k = 0; if ($Mods -match 'shift') { $k = $k -bor 4 }; if ($Mods -match 'ctrl') { $k = $k -bor 8 }
$shift = $Mods -match 'shift'; $ctrl = $Mods -match 'ctrl'; $alt = $Mods -match 'alt'
$down, $held = switch ($Button) { 'right' { 0x204, 2 } 'middle' { 0x207, 16 } default { 0x201, 1 } }
$up = $down + 1
if ($shift -or $ctrl -or $alt) { [Win]::Hold($h0, $shift, $ctrl, $alt, $true) }
switch ($Do) {
  'size'  { [void][Win]::ShowWindow($h0, 4); [void][Win]::SetWindowPos($h0, [IntPtr]::Zero, $X, $Y, $W, $H, 0x14) }
  'shot'  { $popups = @($all | ? { $_[0] -ne $h0 -and $_[1] -eq '' } | % { $_[0] }); [array]::Reverse($popups); [Win]::Shot($h0, [IntPtr[]]$popups, $Out); "$Out" }
  'key'   { foreach ($c in $Keys) { [Win]::Key($h0, $c); Start-Sleep -Milliseconds 25 } }
  'layout' { $l = [Win]::LoadKeyboardLayoutW($Text, 0x80); [void][Win]::PostMessageW($h0, 0x50, [IntPtr]0, $l) }
  'text'  { foreach ($c in $Text.ToCharArray()) { [void][Win]::PostMessageW($h0, 0x102, [IntPtr][int]$c, [IntPtr]1); Start-Sleep -Milliseconds 20 } }
  'click' { [void][Win]::PostMessageW($h0, 0x200, [IntPtr]$k, (At $X $Y))
            1..$Clicks | % { [void][Win]::PostMessageW($h0, $down, [IntPtr]($k -bor $held), (At $X $Y)); [void][Win]::PostMessageW($h0, $up, [IntPtr]$k, (At $X $Y)) } }
  'move'  { [void][Win]::PostMessageW($h0, 0x200, [IntPtr]$k, (At $X $Y)) }
  'drag'  { [void][Win]::PostMessageW($h0, 0x200, [IntPtr]$k, (At $X $Y)); [void][Win]::PostMessageW($h0, $down, [IntPtr]($k -bor $held), (At $X $Y))
            1..$Steps | % { [void][Win]::PostMessageW($h0, 0x200, [IntPtr]($k -bor $held), (At ([int]($X + ($X2 - $X) * $_ / $Steps)) ([int]($Y + ($Y2 - $Y) * $_ / $Steps)))); Start-Sleep -Milliseconds 16 }
            [void][Win]::PostMessageW($h0, $up, [IntPtr]$k, (At $X2 $Y2)) }
  'wheel' { $p = New-Object Win+POINT; $p.X = $X; $p.Y = $Y; [void][Win]::ClientToScreen($h0, [ref]$p)
            1..$Count | % { [void][Win]::PostMessageW($h0, 0x20A, [IntPtr]([int64]$Delta -shl 16), (At $p.X $p.Y)); Start-Sleep -Milliseconds 16 } }
  'close' { [void][Win]::PostMessageW($h0, 0x10, [IntPtr]0, [IntPtr]0) }
}
if ($shift -or $ctrl -or $alt) { Start-Sleep -Milliseconds 120; [Win]::Hold($h0, $shift, $ctrl, $alt, $false) }
