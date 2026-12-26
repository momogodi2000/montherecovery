# SPDX-License-Identifier: GPL-3.0-or-later
# Screenshots of the wizard pages from a no-elevation build (build_installer.py --capture).
# The installation is never started: the wizard is closed on the summary page.
param([string]$Setup, [string]$Out, [string]$Lang = 'fr')
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Text;
public static class Wizard {
    delegate bool Each(IntPtr window, IntPtr data);
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, Each each, IntPtr data);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder name, int size);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, int message, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr hdc, int flags);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();

    static string Text(IntPtr window) { var t = new StringBuilder(256); GetWindowText(window, t, 256); return t.ToString(); }
    static string Class(IntPtr window) { var t = new StringBuilder(64); GetClassName(window, t, 64); return t.ToString(); }

    public static IntPtr Find() {
        var found = IntPtr.Zero;
        EnumWindows((window, data) => {
            if (IsWindowVisible(window) && Class(window) == "TWizardForm" && Text(window).Contains("Monthe Recovery")) { found = window; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }
    // Clicks the first visible, enabled button or radio button whose label matches.
    public static bool Click(IntPtr wizard, string pattern) {
        var done = false;
        EnumChildWindows(wizard, (child, data) => {
            var kind = Class(child);
            if ((kind == "TNewButton" || kind == "TNewRadioButton") && IsWindowVisible(child) && IsWindowEnabled(child)
                && System.Text.RegularExpressions.Regex.IsMatch(Text(child).Replace("&", ""), pattern)) {
                PostMessage(child, 0x00F5, IntPtr.Zero, IntPtr.Zero); // BM_CLICK
                done = true;
                return false;
            }
            return true;
        }, IntPtr.Zero);
        return done;
    }
    public static void Save(IntPtr window, string path) {
        Rect r;
        GetWindowRect(window, out r);
        using (var image = new Bitmap(r.Right - r.Left, r.Bottom - r.Top))
        using (var graphics = Graphics.FromImage(image)) {
            var hdc = graphics.GetHdc();
            PrintWindow(window, hdc, 2);
            graphics.ReleaseHdc(hdc);
            image.Save(path, System.Drawing.Imaging.ImageFormat.Png);
        }
    }
}
'@
[void][Wizard]::SetProcessDPIAware()
New-Item -ItemType Directory -Force $Out | Out-Null
$before = @(Get-Process | ForEach-Object Id)
$process = Start-Process -FilePath $Setup -ArgumentList "/LANG=$Lang" -PassThru
try {
    $window = [IntPtr]::Zero
    for ($i = 0; $i -lt 60 -and $window -eq [IntPtr]::Zero; $i++) {
        Start-Sleep -Milliseconds 500
        $window = [Wizard]::Find()
    }
    if ($window -eq [IntPtr]::Zero) { throw 'wizard not found' }
    $names = 'welcome', 'licence', 'privacy', 'security', 'components', 'tasks', 'summary'
    for ($page = 0; $page -lt $names.Count; $page++) {
        Start-Sleep -Milliseconds 900
        [Wizard]::Save($window, (Join-Path $Out ('{0:d2}-{1}.png' -f ($page + 1), $names[$page])))
        if ($names[$page] -eq 'licence') {
            if (-not [Wizard]::Click($window, "^(I accept|Je comprends et j)")) { throw 'accept button not found' }
            Start-Sleep -Milliseconds 400
        }
        # Never presses Install: the loop ends on the summary page.
        if ($page -lt $names.Count - 1 -and -not [Wizard]::Click($window, '^(Next|Suivant)')) { throw "no Next on $($names[$page])" }
    }
}
finally {
    # Only the processes this script started: the launcher and its temporary copy.
    Get-Process | Where-Object { $before -notcontains $_.Id -and $_.ProcessName -like 'Monthe-Recovery-*' } | Stop-Process -Force -Confirm:$false
}
