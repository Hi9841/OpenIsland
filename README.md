<p align="center">
  <img src="site/assets/mark.svg" width="76" alt="">
</p>
<h1 align="center">OpenIsland</h1>
<p align="center">Music, timers, files and coding agents at the top of your Windows desktop.</p>
<p align="center">
  <a href="https://github.com/Hi9841/OpenIsland/releases/latest/download/OpenIsland-Setup.exe"><b>Download for Windows x64</b></a> &middot;
  <a href="https://github.com/Hi9841/OpenIsland/releases/latest/download/OpenIsland-win-x64.zip">Portable ZIP</a> &middot;
  <a href="https://github.com/Hi9841/OpenIsland/releases">Releases</a>
</p>

[![Watch the OpenIsland showcase. The island shows Claude Code, Codex and Gemini CLI above a monochrome mountain wallpaper.](docs/showcase.jpg)](https://github.com/Hi9841/OpenIsland/releases/download/v1.0.0/OpenIsland-Showcase-Fold.mp4)

**[Watch the 42-second showcase](https://github.com/Hi9841/OpenIsland/releases/download/v1.0.0/OpenIsland-Showcase-Fold.mp4)** &middot; 1080p at 60 fps &middot; Edited walkthrough with sample data

## Get started

1. Run the installer or extract the portable ZIP and open `OpenIsland.exe`. The installer runs under your Windows account. The v1 binaries are unsigned.
2. Hover at the top center of your primary screen or press **Ctrl + Alt + Space**.
3. Pin the island to keep it open. Use the gear to change shortcuts, motion and appearance.

## What you can do

- **Agents** tracks local sessions by host. See which harness is active and jump back to its window. [Optional hooks](hooks/README.md) report when a session needs review.
- **Home** controls playback and Spotify volume, shows synced lyrics and switches between clock, calendar, system usage and focus.
- **Timer and Widgets** keep a countdown visible in a slim strip alongside your next task. Add notes, set alarms or record stopwatch splits.
- **Files and Clipboard** hold files for drag and drop and let you opt into Windows clipboard history.
- **Tools** formats JSON and cleans up text locally. The included `oi.exe` also works from a terminal.

[User guide](GUIDE.md) &middot; [Agent integrations](hooks/README.md) &middot; [4K wallpaper](artwork/OpenIsland-3840.png)

## Privacy and updates

Clipboard history is optional. Windows encrypts pinned entries for your account. Notes and tasks are stored locally in plain text. Agent detection uses process information and optional status hooks. It does not read chat transcripts.

Automatic lyrics lookups send the track title and artist to LRCLIB. You can turn them off in **Settings > Customize**. Release builds check GitHub for updates at startup and daily. You choose when to download.

## Build from source

Use Windows x64, Rust with the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. Packaging also requires NSIS 3.

```powershell
cargo run --locked --release --manifest-path rune/Cargo.toml
cargo test --locked --manifest-path rune/Cargo.toml
.\release.ps1
```

The app uses Rust and Rune. Local builds have no update feed by default. See the [build and verification guide](GUIDE.md#build-and-verify) for packaging and UI checks.

## License

[MIT](LICENSE). The [agent marks](rune/marks/LICENSE.txt) include artwork from LobeHub. Product names and trademarks belong to their owners.
