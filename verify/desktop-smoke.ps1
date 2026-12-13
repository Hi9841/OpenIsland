param(
    [Parameter(Mandatory)] [string] $Executable,
    [string] $Screenshots
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
$artifact = (Resolve-Path -LiteralPath $Executable).Path
$checks = [Collections.Generic.List[string]]::new()
$process = Start-Process -FilePath $artifact -ArgumentList '--verify' -WindowStyle Hidden -PassThru

function Get-IslandWindow {
    $process.Refresh()
    if ($process.HasExited) { throw "OpenIsland exited with code $($process.ExitCode)." }
    $condition = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ProcessIdProperty, $process.Id)
    [Windows.Automation.AutomationElement]::RootElement.FindFirst([Windows.Automation.TreeScope]::Children, $condition)
}

function Get-Control([string] $Name, [int] $Timeout = 3000) {
    $condition = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $Name)
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while ($watch.ElapsedMilliseconds -lt $Timeout) {
        $window = Get-IslandWindow
        if ($window) {
            $element = $window.FindFirst([Windows.Automation.TreeScope]::Descendants, $condition)
            if ($element -and !$element.Current.IsOffscreen) { return $element }
        }
        Start-Sleep -Milliseconds 70
    }
    throw "OpenIsland did not show '$Name'."
}

function Select-Control([string] $Name) {
    $button = Get-Control $Name
    $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}

function Save-Island([string] $Name) {
    if (!$Screenshots) { return }
    Start-Sleep -Milliseconds 300
    $bounds = (Get-IslandWindow).Current.BoundingRectangle
    $image = [Drawing.Bitmap]::new([int] $bounds.Width, [int] $bounds.Height)
    try {
        $graphics = [Drawing.Graphics]::FromImage($image)
        try { $graphics.CopyFromScreen([int] $bounds.Left, [int] $bounds.Top, 0, 0, $image.Size) }
        finally { $graphics.Dispose() }
        $image.Save((Join-Path $Screenshots "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    }
    finally { $image.Dispose() }
}

try {
    if ($Screenshots) { New-Item -ItemType Directory -Path $Screenshots -Force | Out-Null }
    Get-Control 'Expand OpenIsland' | Out-Null
    Save-Island 'collapsed'
    Select-Control 'Expand OpenIsland'
    Get-Control 'Play or pause' | Out-Null
    Save-Island 'home'
    $checks.Add('Collapsed and media states')

    Select-Control 'Clipboard'
    Get-Control 'Clipboard history is off. No entries go to disk.' | Out-Null
    Save-Island 'clipboard'
    $optIn = Get-Control 'Keep recent text and images in memory'
    $toggle = $optIn.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern)
    $toggle.Toggle()
    Get-Control 'Copy text or an image. No entries go to disk.' | Out-Null
    $toggle.Toggle()
    Get-Control 'Clipboard history is off. No entries go to disk.' | Out-Null
    $checks.Add('Clipboard opt-in and clear')

    Select-Control 'Widgets'
    Get-Control 'Notepad' | Out-Null
    Save-Island 'widgets'
    Select-Control 'Timer'
    Select-Control '1 min'
    Get-Control 'RUNNING' | Out-Null
    Select-Control 'Reset'
    Get-Control 'READY' | Out-Null
    Select-Control 'Stopwatch'
    Select-Control 'Pause'
    $checks.Add('Widgets, countdown, and stopwatch')

    Select-Control 'Files'
    Get-Control 'File shelf' | Out-Null
    Save-Island 'files'
    Select-Control 'Utilities'
    Select-Control 'Agents'
    Get-Control (([string][char]0x25CF) + '  LOCAL STATUS') | Out-Null
    Save-Island 'agents'
    Select-Control 'Search and settings'
    $search = Get-Control 'Find an installed app'
    $search.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue('Calculator')
    Get-Control 'Calculator' | Out-Null
    $checks.Add('Files, agents, and launcher search')

    Select-Control 'Quit OpenIsland'
    if (!$process.WaitForExit(3000) -or $process.ExitCode -ne 0) { throw 'OpenIsland did not exit normally.' }
    $checks.Add('Clean exit')
    [ordered]@{ status = 'passed'; host = $env:COMPUTERNAME; checks = $checks } | ConvertTo-Json -Depth 3
}
finally {
    if (!$process.HasExited) { Stop-Process -Id $process.Id }
}
