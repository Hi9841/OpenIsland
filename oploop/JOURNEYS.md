# Windows release measurements

## GPU pass: resting versus active

One live run per build using measure.py with gpu-before and gpu-final. The busiest process GPU engine averaged 3.72% vs 0.36% in compact playback, 9.52% vs 1.35% in pinned Home (Clock), 0.74% vs 0.00% in the static Timer and 9.27% vs 6.76% during eight background tab switches. Windows reported playback in both builds. Surface counters showed no failed acquisitions. The separate quiet run opened during sampling and is not an idle comparison. Audio, background activity and GPU frequency varied. These are observations, not repeatable guarantees.

The two simulated 120 Hz hover traces per build reported p95 CPU times of 0.916/0.824 ms before and 0.858/0.785 ms after. They do not measure display FPS. Run verify/rune-cua.py on the release executable to check the native window settles at 40 points high, expands to 264 and shrinks again after closing. The width stays fixed so input coordinates retain the same scale.


Run from OpenIsland on AC, HiOS, one instance and one runner. Source and binary snapshots under .release instead of modifying the enclosing home repository. Only generated preferences change: background input, no global shortcuts, clock widget, fullscreen allowed. No private payloads in results.

- Live: `uv run --offline --no-project --with psutil --with pillow python oploop/measure.py baseline 3` (repeat with work). Compact, pinned Home and eight alternating Timer/Home clicks. Process CPU as machine share and one-core equivalent. Compare typical and peak working set and private commit, GPU busiest engine. Operational samples, not a causal speedup claim. Investigate differences above 0.1 machine CPU points or 10 MiB.
- Motion: same runner, six 288-frame hover scripts per build. Require expansion and collapse. Target p95 CPU below 8.33 ms at simulated 120 Hz. Not a display FPS test.
- Scan: release ignored test, steady-state time per scan after warmup. Paired alternating order, minimum 8 blocks. Require median improvement over 10%, consistent direction in at least 7/8 blocks, no lost command metadata or host grouping. Bound savings by the redundant refresh stage. No lossy shortcuts, no extra services or resident caches. No fixed RAM cap.
- Correctness: cargo fmt --check, cargo test --locked, cargo clippy --locked --all-targets -- -D warnings, Rune scene and hover checks. Do not accept new failures.

## Compact limiter

The scanner is not the primary limiter. With companions disabled, two live checks took 1.9 and 1.6% of one core versus 45% enabled. This is a diagnostic floor only. Test landing the pixel poses directly while retaining both poses at the same half-second cadence. Expect >10% less compact process CPU and GPU. Use `uv run --offline --no-project --with psutil --with pillow python oploop/compact.py prev work 8` with a Working hook, 4s warm-up, 5s sample per build, alternating order. Keep at 7/8 or better CPU wins, median CPU reduction >10%, unchanged stills, no GPU or memory regression, and protected live and hover gates above. Control is baseline plus gallery scenes. Do not turn off companions in production.

## Correction: media was playing

Rune surface counts showed 10,470 submissions in about 2 seconds and playback active. First two comparisons lack media labels and are invalid for idle. The animated waveform changes at most once per 42 ms, yet its layout springs run uncapped. Check the live mode through OPENISLAND_PROFILE. Test instant bar updates and then a ceiling on unconstrained animation submissions if necessary. Expect orders of magnitude fewer submits, 10% minimum CPU win on playback, and the same end poses. Check compact empty separately without changing user playback. Headless scripts must run without live pacing.

## Paired qualification

`uv run --offline --no-project --with psutil --with pillow python oploop/compact.py meter pixels 8` compares the instrumented control with the paced frame loop and sampled poses. Profiles log cumulative submits, redraws, acquisition failures, panel open, media playing, working agent present and pose counter. Require a live working agent, matching playback status and zero acquisition failures. Playback content and GPU frequency are not fixed. Compare counts after startup. GPU is busiest process engine, not board power. The live runner now also holds a static pinned Timer, verifies selected tab pixels after each change, and records surface counts. This adds CUA time to the active interval, so do not infer a speedup from the first live file.

## Timer queue after pacing

With pacing and sampled poses, Timer holds the same pixels but Rune's redraw counter advances by ~118 per 2 seconds. Recheck scheduling under this new condition. Request one upcoming desktop heartbeat, allow earlier deadlines, preserve all independent user, lyric and timer requests. Keep if all three live static holds reduce redundant redraw attempts by over 80% versus pixels and do not regress the live CPU, memory, motion, timer or playback checks. This measures avoided work, not an assumed CPU reduction.

Run `uv run --offline --no-project --with psutil --with pillow python oploop/measure.py pixels 3` then repeat for heartbeat. Each pass starts a separate quiet instance with reduced motion after the normal run. `uv run --offline --no-project python oploop/report.py` validates this local comparison and writes results/summary.json. Arrays of three summary values are median, minimum, maximum unless named per-run or estimates. The historical control copies and local measurements are not shipped with the source archive. To profile your own app, build a release, copy its executable to `.release/<label>/OpenIsland.exe`, close any running instance and use `measure.py <label> 3` with a fresh label. Use a safe label without path separators. The runner writes results/<label>.json, overriding a previous run with that label. `compact.py` expects a build with the surface counters. Do not leave the app open while measuring another copy. Background clicks require CUA Driver.
