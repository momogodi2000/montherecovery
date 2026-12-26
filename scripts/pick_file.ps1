# SPDX-License-Identifier: GPL-3.0-or-later
# Fills the "open file" dialog of one process with window messages (no synthetic keystrokes).
param([int]$ProcessId, [string]$Path)
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Dialog {
    delegate bool Each(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, Each each, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageW")] static extern IntPtr SetText(IntPtr window, int message, IntPtr zero, string text);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, int message, IntPtr wParam, IntPtr lParam);

    static string Class(IntPtr window) {
        var name = new StringBuilder(64);
        GetClassName(window, name, 64);
        return name.ToString();
    }

    public static bool Fill(uint process, string path) {
        var done = false;
        EnumWindows((window, data) => {
            uint owner;
            GetWindowThreadProcessId(window, out owner);
            if (owner != process || !IsWindowVisible(window) || Class(window) != "#32770") return true;
            var edit = IntPtr.Zero;
            EnumChildWindows(window, (child, unused) => {
                // The file name box is the edit inside the combo box.
                if (Class(child) == "Edit" && Class(GetParent(child)) == "ComboBox") { edit = child; return false; }
                return true;
            }, IntPtr.Zero);
            if (edit == IntPtr.Zero) return true;
            SetText(edit, 0x000C, IntPtr.Zero, path);        // WM_SETTEXT
            PostMessage(window, 0x0111, (IntPtr)1, IntPtr.Zero); // WM_COMMAND IDOK
            done = true;
            return false;
        }, IntPtr.Zero);
        return done;
    }
}
'@
for ($i = 0; $i -lt 60; $i++) {
    Start-Sleep -Milliseconds 500
    if ([Dialog]::Fill($ProcessId, $Path)) { exit 0 }
}
Write-Error 'file dialog not found'
exit 1
