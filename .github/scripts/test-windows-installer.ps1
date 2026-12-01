param(
    [Parameter(Mandatory)][string]$Setup,
    [Parameter(Mandatory)][string]$Portable
)

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'Run the installer smoke test in an isolated Windows Actions job.'
}

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class SetupWindow
{
    private delegate bool EnumCallback(IntPtr window, IntPtr data);

    [DllImport("user32.dll")]
    private static extern bool EnumChildWindows(IntPtr parent, EnumCallback callback, IntPtr data);
    [DllImport("user32.dll")]
    private static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")]
    private static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetClassName(IntPtr window, StringBuilder name, int capacity);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr SendMessageTimeout(IntPtr window, uint message, IntPtr wParam,
        StringBuilder text, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW")]
    private static extern IntPtr SendMessageTimeout(IntPtr window, uint message, IntPtr wParam,
        IntPtr lParam, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll")]
    private static extern IntPtr GetParent(IntPtr window);
    [DllImport("user32.dll")]
    private static extern int GetDlgCtrlID(IntPtr window);
    [DllImport("user32.dll")]
    private static extern bool PostMessage(IntPtr window, uint message, IntPtr wParam, IntPtr lParam);

    public static IntPtr FindButton(IntPtr dialog, string label)
    {
        IntPtr found = IntPtr.Zero;
        if (dialog == IntPtr.Zero) return found;
        EnumChildWindows(dialog, (child, data) =>
        {
            if (!IsWindowVisible(child) || !IsWindowEnabled(child)) return true;
            var name = new StringBuilder(32);
            GetClassName(child, name, name.Capacity);
            if (name.ToString() != "Button") return true;
            var caption = new StringBuilder(128);
            SendMessageTimeout(child, 0x000D, (IntPtr)caption.Capacity, caption, 2, 500, out _);
            if (caption.ToString().Replace("&", "") != label) return true;
            found = child;
            return false;
        }, IntPtr.Zero);
        return found;
    }

    public static bool Checked(IntPtr button)
    {
        return SendMessageTimeout(button, 0x00F0, IntPtr.Zero, IntPtr.Zero, 2, 1000, out var state)
            != IntPtr.Zero && state == (IntPtr)1;
    }

    public static void Click(IntPtr button)
    {
        // Send the dialog its button-click notification. This does not depend on window focus.
        if (!PostMessage(GetParent(button), 0x0111, (IntPtr)GetDlgCtrlID(button), button))
            throw new InvalidOperationException("Could not click the installer button.");
    }
}
'@

function Wait-SetupButton($Process, [string]$Label) {
    $timeout = [Diagnostics.Stopwatch]::StartNew()
    while ($timeout.Elapsed.TotalSeconds -lt 25) {
        $Process.Refresh()
        if ($Process.HasExited) { throw "Setup exited before showing '$Label'." }
        $button = [SetupWindow]::FindButton($Process.MainWindowHandle, $Label)
        if ($button -ne [IntPtr]::Zero) { return $button }
        Start-Sleep -Milliseconds 100
    }
    throw "Timed out waiting for '$Label' in the setup window."
}

$target = Join-Path $env:RUNNER_TEMP ("ngx-inspector-setup-" + [guid]::NewGuid())
$installer = $null
$launched = $null
$trace = "ngx-inspector-launch-$PID"
try {
    $setupPath = (Resolve-Path -LiteralPath $Setup).Path
    $installer = Start-Process -FilePath $setupPath -ArgumentList "/D=$target" -PassThru
    [SetupWindow]::Click((Wait-SetupButton $installer 'Next >'))
    [SetupWindow]::Click((Wait-SetupButton $installer 'Install'))
    $finish = Wait-SetupButton $installer 'Finish'
    $start = Wait-SetupButton $installer 'Start ngx-inspector now'
    if (![SetupWindow]::Checked($start)) { throw 'Start ngx-inspector now should be checked by default.' }

    $app = Join-Path $target 'ngx-inspector.exe'
    if (!(Test-Path -LiteralPath (Join-Path $target '.installed'))) {
        throw 'Setup did not write the marker for installed mode.'
    }
    if ((Get-FileHash -LiteralPath $app).Hash -ne (Get-FileHash -LiteralPath $Portable).Hash) {
        throw 'Portable and installed applications differ.'
    }

    # The runner may lack a graphics driver. Verify the child process starts even if it exits quickly.
    $query = "SELECT * FROM Win32_ProcessStartTrace WHERE ProcessName='ngx-inspector.exe' AND ParentProcessID=$($installer.Id)"
    Register-CimIndicationEvent -Query $query -SourceIdentifier $trace | Out-Null
    [SetupWindow]::Click($finish)
    $event = Wait-Event -SourceIdentifier $trace -Timeout 15
    if ($null -eq $event) { throw 'Finish did not launch ngx-inspector.' }
    $launched = $event.SourceEventArgs.NewEvent.ProcessID
    if (!$installer.WaitForExit(15000) -or $installer.ExitCode -ne 0) {
        throw 'Setup did not exit successfully after Finish.'
    }
    Write-Host "Finish launched ngx-inspector.exe (PID $launched) with the default Start option checked."
} finally {
    Unregister-Event -SourceIdentifier $trace -ErrorAction SilentlyContinue
    Remove-Event -SourceIdentifier $trace -ErrorAction SilentlyContinue
    if ($null -ne $launched) {
        $appProcess = Get-Process -Id $launched -ErrorAction SilentlyContinue
        if ($appProcess -and $appProcess.Path -eq (Join-Path $target 'ngx-inspector.exe')) {
            Stop-Process -InputObject $appProcess -ErrorAction SilentlyContinue
        }
    }
    if ($null -ne $installer -and !$installer.HasExited) {
        Stop-Process -InputObject $installer -ErrorAction SilentlyContinue
    }
}
