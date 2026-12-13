# OpenIsland user guide

OpenIsland is a Rust and Rune desktop overlay for Windows x64. Run `OpenIsland-Setup.exe` to install for your account. Setup adds OpenIsland to Start and offers a desktop shortcut. Quit the installed app before updating. Use Settings > Apps > Installed apps to open the custom uninstaller. Select Uninstall to confirm or Cancel to keep the app. Your preferences, notes and pins stay in `%LOCALAPPDATA%\OpenIsland`. For the portable version, unzip `OpenIsland-win-x64.zip` and run `OpenIsland.exe`. Both builds are unsigned. No .NET runtime, webview or background helper is required.

## Controls

Hover over the top center of the primary display to preview the panel. Click the compact pill or the pin button to keep it open. Switching tabs in a hover preview does not pin it. Use the pin to return to hover mode. The up arrow collapses the panel. Select the gear and **Quit OpenIsland** to exit.

- **Home:** Spotify controls target the desktop player slider, not its Windows mixer session. Volume works in the background and while minimized when Spotify exposes its accessibility slider. Spotify controls the available volume steps. Other players use a matching Windows audio session. Select lyrics, clock, calendar, system usage or focus. Spotify lyrics sync automatically through LRCLIB.
- **Timer:** Set a custom countdown in minutes, record stopwatch splits or schedule multiple local alarms in 24-hour time. Pause a running timer before switching modes. Keep the app open for alarms to sound.
- **Rail:** Select **Timer > Rail** for a narrow strip at the top of the display. Use the red button to pause or resume. Select the digits to return to Timer, or the first unfinished task to open Widgets.
- **Widgets:** Add and edit tasks, events and notes. The app saves them and alarm times in plain text in `%LOCALAPPDATA%\OpenIsland\journal.json`.
- **Clipboard:** Enable history once to import Win+V entries and follow new Windows copies. OpenIsland remembers this choice, the filter and the sort order. Copy sends an item back to Windows. Clear local and Turn off history do not erase Win+V. The island keeps up to 12 entries, including up to three images of at most two million pixels. Only pinned entries persist across restarts. Windows encrypts them for your account in `%LOCALAPPDATA%\OpenIsland\pinned.bin`. Turning off history or clearing it also deletes pins.
- **Files:** Drop paths onto the island or select **Add files**. Image and video tiles use Windows thumbnails when a decoder is available. Drag an item into another app. Removing an item from the shelf does not delete the file.
- **Agents:** OpenIsland groups sessions by host and checks for open windows every second. Minimized windows count as open. When you close the host window, its agents disappear even if a background process stays active. CPU activity estimates whether an agent is working. Use the optional hooks in `hooks/README.md` for waiting and completion states. The app does not read chat transcripts.
- **Tools:** Paste text into the local scratchpad. Format or minify JSON, clean up lines, or change case. Undo restores the last transformation or clear. Copy writes the result to Windows only when pressed.

### Agent CLI

Run oi.exe for a local session summary. Use oi agents --fields harness,host,state,pid for selected fields. CPU and Working are estimates. A grouped host shows its leading harness. Use oi tools --help to list operations. Pipe UTF-8 text into oi tools pretty or oi tools unique --full. Results use TOON on stdout. Previews stop at 500 characters. Exit codes: 0 success, 1 input error, 2 usage. No GUI, clipboard access or network is required. See hooks/README.md for opt-in status hooks.
- **Search:** Select the magnifier or press `Ctrl + Alt + K`. Use the arrow keys and Enter to start an app. **Pick color** copies the pixel under the pointer after three seconds.
- **Settings:** Change the theme, motion, hover and full-screen behavior. After three seconds away, the decorative waveform and companion rest. Hover or start a new track to resume motion. Playback, lyrics and timers continue while the meter rests. Select a shortcut row and press a key combination. Escape cancels. Delete or Backspace clears it. `Ctrl + Alt + Space` toggles the island by default. Preferences are stored in `%LOCALAPPDATA%\OpenIsland\preferences.json`.
- **Customize:** Drag widgets to reorder them, hide individual widgets, change the interface language or toggle agent companions. Some messages remain in English. Agent approvals happen in the original app. **Review** opens the host window when OpenIsland can identify it.

## Live lyrics

Spotify sync starts on each track change, even while the island is collapsed. It sends the title and artist to LRCLIB for timed lyrics. Turn off **Settings > Customize > Auto lyrics via LRCLIB** to stop lookups. Turning it back on enables lookup for all players. OpenIsland checks the song title and artist before using Spotify's visible lyrics. If Spotify marks lyrics unavailable or neither source has matching lines, the widget shows a no-lyrics message.

For YouTube, keep the video on the selected tab and enable captions. The island looks for visible caption segments in a matching browser window. Some players, browsers, ads and videos do not expose captions. YouTube captions may be speech rather than song lyrics. The source name appears only when the island receives text.


## Windows updates

Run .\release.ps1 -PublicRelease to build for [Hi9841/OpenIsland](https://github.com/Hi9841/OpenIsland/releases). Local builds have no feed by default. Set OPENISLAND_RELEASE_REPO to override the feed for a fork. Upload the installer, portable ZIP and SHA256SUMS.txt to a stable release tagged vMAJOR.MINOR.PATCH. Packaging does not publish files.

Configured builds contact the GitHub releases API on startup and daily. A dot on Settings indicates a newer version. Open Settings > Update ready to review it. Installed copies download setup after confirmation, verify its size and SHA-256 against the GitHub asset digest, then open setup and exit. A checksum does not verify the publisher. Portable copies open the ZIP download in your browser. Verify the checksum before replacing files.

## Build and verify

Install Rust with the Windows x64 MSVC toolchain, the Visual Studio C++ build tools and Windows SDK. Run from the project root:

```powershell
cargo run --release --locked --manifest-path rune/Cargo.toml
cargo test --locked --manifest-path rune/Cargo.toml
powershell -NoProfile -File .\release.ps1
```

Install NSIS 3 before packaging. The release script builds the Rune app and writes the installer, portable ZIP and source ZIP to `site/downloads`. Cargo downloads the pinned Rune revision and other dependencies on the first build.

For background checks, start CUA Driver and install FFmpeg and uv. Run:

```powershell
uv run --no-project verify/rune-cua.py .release/rune-local/target/x86_64-pc-windows-msvc/release/openisland.exe .release/check
```

The script uses Rune virtual input and window-scoped CUA clicks. It does not move the system cursor. The `--verify` instance does not register shortcuts, read the real clipboard, persist settings or contact external services. It exits after two minutes.
