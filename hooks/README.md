# Agent status hooks

OpenIsland reads small status files in `%LOCALAPPDATA%\OpenIsland\agents`. It applies a status only when the provider and parent process ID match a live agent. It ignores files older than 12 hours and files that predate the process. Each file records the provider, state, update time and, when available, the parent process ID and tool name. The file name contains a hash of the provider and session ID. The hook does not save prompts or agent output.

The app does not install hooks. Add them to an agent configuration when you want the app to show its status. Keep the agent's existing hook entries.

## Codex and Claude Code

Use the `hooks` field in the Codex `hooks.json` file or the Claude Code `settings.json` file. Replace `C:\OpenIsland` with the full path to this folder. Use `-Provider "Claude Code"` for Claude Code. Approve the hooks in the agent if it asks for approval.

```json
{
  "hooks": {
    "UserPromptSubmit": [
      { "hooks": [{ "type": "command", "command": "powershell.exe -NoProfile -NonInteractive -File \"C:\\OpenIsland\\hooks\\Publish-AgentStatus.ps1\" -Provider Codex -State Working" }] }
    ],
    "PermissionRequest": [
      { "hooks": [{ "type": "command", "command": "powershell.exe -NoProfile -NonInteractive -File \"C:\\OpenIsland\\hooks\\Publish-AgentStatus.ps1\" -Provider Codex -State Waiting" }] }
    ],
    "PostToolUse": [
      { "hooks": [{ "type": "command", "command": "powershell.exe -NoProfile -NonInteractive -File \"C:\\OpenIsland\\hooks\\Publish-AgentStatus.ps1\" -Provider Codex -State Working" }] }
    ],
    "Stop": [
      { "hooks": [{ "type": "command", "command": "powershell.exe -NoProfile -NonInteractive -File \"C:\\OpenIsland\\hooks\\Publish-AgentStatus.ps1\" -Provider Codex -State Done" }] }
    ],
    "SessionEnd": [
      { "hooks": [{ "type": "command", "command": "powershell.exe -NoProfile -NonInteractive -File \"C:\\OpenIsland\\hooks\\Publish-AgentStatus.ps1\" -Provider Codex -State Done" }] }
    ]
  }
}
```

Open the **Agents** panel to see the status. Remove these hook entries to stop future updates. To remove prior entries, delete only the `OpenIsland\agents` folder under your local app data.
