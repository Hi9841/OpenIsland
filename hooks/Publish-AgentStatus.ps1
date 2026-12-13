param(
    [Parameter(Mandatory)]
    [ValidateSet('Claude Code', 'Codex', 'Grok Build', 'Gemini CLI', 'Factory Droid', 'OpenCode', 'Cursor Agent', 'Copilot CLI', 'Amp', 'Qwen Code')]
    [string] $Provider,
    [Parameter(Mandatory)]
    [ValidateSet('Working', 'Waiting', 'Done')]
    [string] $State
)

$ErrorActionPreference = 'Stop'

try {
    $payload = [Console]::In.ReadToEnd() | ConvertFrom-Json
    $session = $payload.session_id
    if ($session -isnot [string] -or $session.Length -lt 1 -or $session.Length -gt 256) { exit 0 }

    $hash = [Security.Cryptography.SHA256]::Create()
    try {
        $digest = $hash.ComputeHash([Text.Encoding]::UTF8.GetBytes("$Provider`n$session"))
    }
    finally { $hash.Dispose() }

    $folder = Join-Path $env:LOCALAPPDATA 'OpenIsland/agents'
    [IO.Directory]::CreateDirectory($folder) | Out-Null
    $destination = Join-Path $folder (([BitConverter]::ToString($digest) -replace '-', '') + '.json')
    $temporary = Join-Path $folder ([Guid]::NewGuid().ToString('N') + '.tmp')
    $parentId = 0
    $processId = $PID
    for ($depth = 0; $depth -lt 5; $depth++) {
        $process = Get-CimInstance Win32_Process -Filter "ProcessId=$processId" -Property ParentProcessId,Name -ErrorAction SilentlyContinue
        if (!$process) { break }
        if ($process.Name -match '^(claude|codex|grok|gemini|opencode|node|bun)\.exe$') { $parentId=$processId; break }
        $processId = $process.ParentProcessId
    }
    $tool = if ($payload.tool_name -is [string] -and $payload.tool_name -match '^[a-zA-Z0-9_-]{1,48}$') { $payload.tool_name } else { '' }
    $status = [ordered]@{ Provider = $Provider; State = $State; Parent = $parentId; Tool = $tool; Updated = [DateTime]::UtcNow.ToString('o') }
    try {
        [IO.File]::WriteAllText($temporary, ($status | ConvertTo-Json -Compress), [Text.UTF8Encoding]::new($false))
        Move-Item -LiteralPath $temporary -Destination $destination -Force
    }
    finally {
        if ([IO.File]::Exists($temporary)) { [IO.File]::Delete($temporary) }
    }
}
catch {
    exit 0
}
