#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod agents;
mod paths;
pub use paths::storage;
mod captions;
mod desktop;
mod devices;
mod gpu;
mod locale;
mod media;
mod pins;
mod platform;
mod timer;
mod tools;
mod update;
mod view;
mod windows_data;

use desktop::{Desktop, Page};
use rune::{
    Align, App, AppHandle, AppSpec, Key, KeyPolicy, OverlayInput, OverlayOptions, OverlayPlacement,
    OverlaySpec, ScreenEdge, Tx, WindowSpec,
};
use std::time::{Duration, Instant};
use timer::Timer;

const NAME: &str = "OpenIsland";
const SIZE: (f32, f32) = (656., 264.);
const COMPACT: (f32, f32) = (246., 38.);
const HOVER_EXIT: Duration = Duration::from_millis(128);
const SHOULDER: f32 = 16.;
const WINDOW: (f32, f32) = (SIZE.0 + 2. * SHOULDER, SIZE.1);

#[derive(Default)]
struct SurfaceSize {
    compact: bool,
    shrink_at: Option<f64>,
}
impl SurfaceSize {
    fn update(&mut self, open: bool, clock: f64) -> Option<(f32, f32)> {
        if open {
            self.shrink_at = None;
            return std::mem::take(&mut self.compact).then_some(WINDOW);
        }
        if !self.compact && clock >= *self.shrink_at.get_or_insert(clock + 0.5) {
            self.compact = true;
            self.shrink_at = None;
            return Some((WINDOW.0, 40.));
        }
        None
    }
}

struct Island {
    desk: Desktop,
    open: bool,
    pinned: bool,
    suppress_hover: bool,
    pointer_inside: bool,
    motion_until: Instant,
    outside_since: Option<Instant>,
    nav_hover: Option<(f32, f32)>,
    detail_text: Option<String>,
    tool_tip: Option<usize>,
    clock: Timer,
    other_clock: Timer,
    now: Instant,
    surface: SurfaceSize,
    overlay: Option<rune::OverlayHandle<Island>>,
    pacer: platform::FramePacer,
    app: Option<AppHandle<Island>>,
}

impl Island {
    fn new() -> Self {
        Self {
            desk: Desktop::new(),
            open: false,
            pinned: false,
            suppress_hover: false,
            pointer_inside: false,
            motion_until: Instant::now(),
            outside_since: None,
            nav_hover: None,
            detail_text: None,
            tool_tip: None,
            clock: Timer::new(Some(25)),
            other_clock: Timer::new(None),
            now: Instant::now(),
            surface: Default::default(),
            overlay: None,
            pacer: platform::FramePacer::default(),
            app: None,
        }
    }

    fn refresh_motion(&mut self) {
        self.motion_until = Instant::now() + Duration::from_secs(3);
    }

    fn live_motion(&self, now: Instant) -> bool {
        !self.desk.hidden
            && !self.desk.reduced.get()
            && self.desk.settings.motion < 2
            && (self.pointer_inside || now < self.motion_until)
    }

    fn toggle_hover(&mut self) {
        self.desk.settings.hover ^= true;
        self.outside_since = None;
        self.suppress_hover = false;
    }
    fn fullscreen_changed(&mut self, full: bool) -> bool {
        let hide = full && self.desk.settings.hide_fullscreen;
        if self.desk.hidden == hide {
            return false;
        }
        self.pointer_inside = false;
        self.desk.hidden = hide;
        self.collapse();
        self.suppress_hover = hide;
        true
    }
    fn hover(&mut self, inside: bool) {
        if self.desk.hidden {
            return;
        }

        self.pointer_inside = inside;
        self.refresh_motion();
        self.outside_since = None;
        if !inside {
            self.suppress_hover = false;
        }
        self.open = self.pinned
            || (inside && (self.open || self.desk.settings.hover) && !self.suppress_hover);
        if !self.open {
            self.detail_text = None;
            self.tool_tip = None;
            self.nav_hover = None;
            self.desk.devices.stop();
        }
    }

    fn collapse(&mut self) {
        self.detail_text = None;
        self.pointer_inside = false;
        self.refresh_motion();
        self.tool_tip = None;
        self.nav_hover = None;
        self.outside_since = None;
        self.desk.blur();
        self.open = false;
        self.pinned = false;
        self.suppress_hover = true;
    }

    fn toggle(&mut self, tx: &mut Tx) {
        self.now = Instant::now();
        self.clock.toggle(self.now);
        if self.clock.running() {
            tx.wake_after(Duration::ZERO);
        }
    }

    fn recover_pointer(&mut self, inside: bool, now: Instant) -> bool {
        if self.pinned || self.desk.hidden {
            return false;
        }
        if inside {
            self.outside_since = None;
            if !self.open && self.desk.settings.hover && !self.suppress_hover {
                self.hover(true);
                return true;
            }
        } else if self.suppress_hover
            || (self.open
                && now.duration_since(*self.outside_since.get_or_insert(now)) >= HOVER_EXIT)
        {
            self.hover(false);
            return true;
        }
        false
    }

    fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        self.pacer.pace();
        let changed = self.poll_desktop(clock, tx);
        if let Some(overlay) = &self.overlay {
            let pending = self.surface.shrink_at;
            if let Some(size) = self.surface.update(self.open, clock) {
                overlay.resize(size);
            } else if pending.is_none() && self.surface.shrink_at.is_some() {
                tx.wake_after(Duration::from_millis(501));
            }
        }
        if !self.clock.running() {
            return changed;
        }
        let old = self.clock.seconds(self.now);
        self.now = Instant::now();
        if self.clock.tick(self.now).is_none() {
            self.show(Page::Timer);
            self.desk.notify("Timer finished");
            platform::chime(self.desk.verify);
        }
        changed || old != self.clock.seconds(self.now) || !self.clock.running()
    }
}

fn sample_agent() -> agents::Agent {
    agents::Agent {
        provider: "T3 Code".into(),
        host: "T3 Code".into(),
        state: "Working".into(),
        pid: 0,
        host_pid: 0,
        cpu: 2,
        processes: 4,
        tool: String::new(),
    }
}

fn preview() -> AppSpec<Island> {
    let mut preview = spec();
    preview.init = || {
        let mut state = Island::new();
        state.desk.settings.light = std::env::var("OPENISLAND_THEME").as_deref() == Ok("light");
        if std::env::var_os("OPENISLAND_REDUCED").is_some() {
            state.desk.settings.motion = 3;
        }
        state
    };
    preview
}

fn spec() -> AppSpec<Island> {
    AppSpec {
        scenes: &[
            ("expanded", |s| {
                s.desk.page = Page::Timer;
                s.open = true;
                s.pinned = true;
            }),
            ("stopwatch", |s| {
                s.desk.page = Page::Timer;
                s.open = true;
                s.pinned = true;
                std::mem::swap(&mut s.clock, &mut s.other_clock);
            }),
            ("home", |s| s.show(Page::Home)),
            ("sync", |state| {
                state.desk.syncing = true;
                state.show(Page::Home);
                state.desk.track.player = captions::Player::Spotify;
                state.desk.track.title = "City Lights".into();
                state.desk.track.artist = "Open Island".into();
            }),
            ("unmatched", |state| {
                state.desk.spotify_pane = captions::SpotifyPane::Unavailable;
                // A late lookup must not leak any lines into the unavailable view.
                state.desk.lyrics = vec![(0, "Stale current".into()), (5000, "Stale next".into())];
                state.show(Page::Home);
                state.desk.track.player = captions::Player::Spotify;
                state.desk.track.title = "City Lights".into();
                state.desk.track.artist = "Open Island".into();
            }),
            ("timed", |state| {
                state.show(Page::Home);
                state.desk.track.player = captions::Player::Spotify;
                state.desk.track.title = "City Lights".into();
                state.desk.track.artist = "Open Island".into();
                state.desk.settings.spotify_sync = true;
                state.desk.lyrics = vec![
                    (0, "We leave the windows open".into()),
                    (5000, "And watch the morning start".into()),
                ];
            }),
            ("playing", |state| {
                state.show(Page::Home);
                let desk = &mut state.desk;
                desk.track.title = "City Lights".into();
                desk.track.artist = "Open Island".into();
                desk.track.duration = 213;
                desk.track.player = captions::Player::Spotify;
                desk.caption = Some(captions::Lines {
                    previous: "When all the streets grow quiet".into(),
                    current: "We leave the windows open".into(),
                    next: "And watch the morning start".into(),
                });
                desk.devices.spotify_slider = Some(devices::Channel {
                    active: true,
                    name: "Spotify".into(),
                    id: devices::PLAYER_VOLUME.into(),
                    level: 62,
                    muted: false,
                });
            }),
            ("copies", |state| {
                state.show(Page::Clips);
                state.desk.clipboard = true;
                state.desk.clips = (1..=8)
                    .map(|index| desktop::Clip::Text(format!("Draft note {index}")))
                    .collect();
            }),
            ("resources", |state| {
                state.show(Page::Home);
                state.desk.settings.widget = 3;
                state.desk.system = [Some(24), Some(57), Some(43)];
            }),
            ("mixing", |state| {
                state.show(Page::Mixer);
                for (name, level) in [
                    ("Spotify", 62),
                    ("Browser", 38),
                    ("System sounds", 75),
                    ("Music", 100),
                ] {
                    state.desk.devices.channels.push(devices::Channel {
                        active: true,
                        name: name.into(),
                        id: name.into(),
                        level,
                        muted: name == "Browser",
                    });
                }
            }),
            ("clock", |state| {
                state.show(Page::Home);
                state.desk.settings.widget = 1;
            }),
            ("calendar", |state| {
                state.show(Page::Home);
                state.desk.settings.widget = 2;
            }),
            ("focus", |state| {
                state.show(Page::Home);
                state.desk.settings.widget = 4;
            }),
            ("tasks", |state| {
                state.show(Page::Widgets);
                state.desk.tasks = vec![
                    ("Check the build".into(), true),
                    (
                        "Review the hover motion and the compact island across both themes".into(),
                        false,
                    ),
                ];
            }),
            ("events", |state| {
                state.show(Page::Widgets);
                state.desk.settings.widget_tab = 1;
                state.desk.events.push("Design review".into());
            }),
            ("notes", |state| {
                state.show(Page::Widgets);
                state.desk.settings.widget_tab = 2;
            }),
            ("disabled", |state| {
                state.show(Page::Tools);
            }),
            ("camera-error", |state| {
                state.show(Page::Camera);
                state.desk.devices.camera_error = true;
            }),
            ("shelf", |state| {
                state.show(Page::Files);
                state.desk.files = vec!["Release notes.md".into(), "OpenIsland.zip".into()];
            }),
            ("tooltip", |state| {
                state.show(Page::Home);
                state.tool_tip = Some(1);
            }),
            ("working", |state| state.desk.agents.push(sample_agent())),
            ("host", |state| {
                state.show(Page::Agents);
                for (pid, provider, host) in [
                    (1, "WezTerm", "Claude Code"),
                    (2, "T3 Code", "Codex"),
                    (3, "WezTerm", "Gemini CLI"),
                ] {
                    state.desk.agents.push(agents::Agent {
                        pid,
                        host_pid: pid,
                        provider: provider.into(),
                        host: host.into(),
                        ..sample_agent()
                    });
                }
            }),
            ("rail", |s| s.show(Page::Rail)),
            ("light", |s| {
                s.show(Page::Settings);
                s.desk.settings.light = true;
            }),
            ("settings", |s| s.show(Page::Settings)),
            ("update", |s| {
                s.show(Page::Updates);
                s.desk.updates.status = update::Status::Available(update::Package::sample());
            }),
            ("layout", |s| s.show(Page::Layout)),
            ("alarms", |s| s.show(Page::Alarms)),
            ("language", |s| s.show(Page::Language)),
            ("localized", |s| {
                s.desk.settings.locale = 4;
                s.show(Page::Settings)
            }),
            ("camera", |s| s.show(Page::Camera)),
            ("mixer", |s| s.show(Page::Mixer)),
            ("clipboard", |s| s.show(Page::Clips)),
            ("files", |s| s.show(Page::Files)),
            ("agents", |s| s.show(Page::Agents)),
            ("widgets", |s| s.show(Page::Widgets)),
            ("tools", |s| {
                s.show(Page::Tools);
                s.desk.inputs[desktop::SCRATCH] =
                    rune::TextEdit::new(r#"{"project":"OpenIsland","local":true}"#);
            }),
            ("search", |s| s.show(Page::Search)),
        ],
        ..AppSpec::new(NAME, WINDOW, Island::new, view::island)
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--setup") {
        view::setup::run();
        return;
    }
    let verify = std::env::args().any(|arg| arg == "--verify");
    let headless = std::env::args().any(|arg| {
        matches!(
            arg.as_str(),
            "--snap"
                | "--script"
                | "--tree"
                | "--strip"
                | "--trace"
                | "--video"
                | "--frames"
                | "--list-scenes"
        )
    });
    if headless {
        rune::run_windows(|_| {
            vec![
                WindowSpec::new("island", preview()).options(rune::WindowOptions {
                    transparent: true,
                    ..Default::default()
                }),
            ]
        });
        return;
    }
    let Some(_instance) = platform::instance(verify) else {
        return;
    };
    rune::run_windows_with_args(
        rune::RunOptions { accessory: true },
        std::env::args().skip(1).filter(|a| a != "--verify"),
        move |_| {
            let mut app = App::new(spec()).windowless().keep_running();
            let mut state = Island::new();
            state.app = Some(app.handle());
            state.desk.verify = verify;
            if verify {
                state.suppress_hover = true;
            } else {
                state.desk.restore();
                state.pinned = state.desk.settings.pin_open;
                state.open = state.pinned;
                state.clock = Timer::new(Some(state.desk.settings.focus_minutes));
                if state.desk.settings.stopwatch {
                    std::mem::swap(&mut state.clock, &mut state.other_clock);
                }
            }
            let overlay = OverlaySpec::new(NAME, WINDOW, view::island)
                .options(OverlayOptions {
                    placement: Some(OverlayPlacement::Edge {
                        edge: ScreenEdge::Top,
                        margin: 0.,
                        align: Align::Center,
                        inset: 0.,
                    }),
                    keys: KeyPolicy::OnDemand,
                    input: OverlayInput::Regions,
                    ..Default::default()
                })
                .setup(|s, wake| {
                    platform::install_wake(wake.clone());
                    s.desk.images = Some(rune::ImageCache::new(wake));
                })
                .on_key(|s, event, tx| {
                    s.tool_tip = None;
                    if event.key == Key::Escape {
                        tx.instant();
                        tx.blur();
                        if s.detail_text.take().is_none() {
                            s.collapse();
                        }
                        return true;
                    }
                    false
                })
                .poll(Island::poll);
            let pill = app.overlay(overlay, state);
            let resize = pill.clone();
            pill.update(move |state, _| state.overlay = Some(resize));
            pill.show();
            let host = app.handle();
            std::thread::spawn(move || {
                for _ in 0..150 {
                    match pill.availability() {
                        rune::Availability::Available => {
                            platform::start(pill.clone(), verify);
                            if verify {
                                eprintln!("Rune overlay: {:?}", pill.surface_description());
                                std::thread::sleep(Duration::from_secs(120));
                                host.quit();
                            }
                            return;
                        }
                        rune::Availability::Unavailable => {
                            eprintln!("Unable to open the island: {:?}", pill.failure());
                            host.quit();
                            return;
                        }
                        rune::Availability::Unknown => {
                            std::thread::sleep(Duration::from_millis(100))
                        }
                    }
                }
                eprintln!("Rune overlay did not start within 15 seconds.");
                host.quit();
            });
            vec![WindowSpec::from_app("host", app)]
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a Windows desktop with a live T3 Code session"]
    fn desktop_sources() {
        let mut gpu = crate::gpu::Meter::default();
        gpu.sample(true);
        let (agents, _) = crate::agents::Scanner::default().scan();
        let hosts = agents
            .iter()
            .filter(|agent| agent.provider == "T3 Code")
            .count();
        let codex = agents
            .iter()
            .filter(|agent| agent.provider == "Codex")
            .count();
        println!("T3 Code groups: {hosts}, separate Codex sessions: {codex}");
        let history = windows_data::history().unwrap();
        println!("Win+V available: {}", history.is_some());
        if let Some(items) = history {
            assert!(items.len() <= 12);
            assert!(
                items
                    .iter()
                    .filter(|item| matches!(item, windows_data::CopyItem::Picture(_)))
                    .count()
                    <= 3
            );
        }
        std::thread::sleep(Duration::from_millis(650));
        let usage = gpu.sample(true);
        println!("GPU available: {}", usage.is_some());
        assert!(usage.is_some_and(|value| value <= 100));
        assert_eq!(gpu.sample(false), None);
        assert!(hosts >= 1);
    }
    #[test]
    fn missed_entry_recovers_only_when_hover_is_allowed() {
        let mut state = Island::new();
        let now = Instant::now() + Duration::from_secs(10);
        assert!(state.recover_pointer(true, now));
        assert!(state.open);
        assert!(!state.recover_pointer(true, now));
        assert!(!state.recover_pointer(false, now));
        assert!(state.recover_pointer(false, now + HOVER_EXIT));
        assert!(!state.open);
        state.collapse();
        assert!(!state.recover_pointer(true, now));
        state.recover_pointer(false, now);
        state.desk.settings.hover = false;
        assert!(!state.recover_pointer(true, now));
        state.desk.settings.hover = true;
        state.desk.hidden = true;
        assert!(!state.recover_pointer(true, now));
        assert!(!state.open);
    }
    #[test]
    fn decoration_sleeps_without_affecting_playback() {
        let mut state = Island::new();
        state.desk.track.playing = true;
        state.hover(true);
        let later = Instant::now() + Duration::from_secs(10);
        assert!(state.live_motion(later));
        state.hover(false);
        assert!(state.live_motion(Instant::now()));
        assert!(!state.live_motion(later));
        assert!(state.desk.track.playing);
        state.hover(true);
        state.desk.settings.motion = 2;
        assert!(!state.live_motion(Instant::now()));
    }
    #[test]
    fn compact_surface_waits_for_settle_and_cancels_on_reentry() {
        let mut surface = SurfaceSize::default();
        assert_eq!(surface.update(false, 0.), None);
        assert_eq!(surface.update(true, 0.3), None);
        assert_eq!(surface.update(false, 0.5), None);
        assert_eq!(surface.update(false, 0.9), None);
        assert_eq!(surface.update(false, 1.), Some((WINDOW.0, 40.)));
        assert_eq!(surface.update(false, 2.), None);
        assert_eq!(surface.update(true, 2.1), Some(WINDOW));
        assert_eq!(surface.update(true, 2.2), None);
    }
    #[test]
    fn toggles_recover_without_pointer_reentry() {
        let mut state = Island::new();
        state.hover(true);
        state.toggle_hover();
        state.hover(true);
        assert!(state.open);
        state.hover(false);
        state.hover(true);
        assert!(!state.open);
        state.toggle_hover();
        assert!(state.fullscreen_changed(true));
        state.hover(true);
        assert!(!state.open);
        state.desk.settings.hide_fullscreen = false;
        assert!(state.fullscreen_changed(true));
        state.hover(true);
        assert!(state.open);
    }
    #[test]
    fn navigation_respects_preview_and_pin() {
        let mut island = Island::new();
        island.hover(true);
        island.show(Page::Tools);
        island.hover(false);
        assert!(!island.open);
        island.shortcut(0);
        island.hover(false);
        assert!(island.open && island.pinned);
    }
    #[test]
    fn explicit_collapse_waits_for_pointer_exit() {
        let mut island = Island::new();
        island.hover(true);
        assert!(island.open);
        island.collapse();
        island.hover(true);
        assert!(!island.open);
        island.hover(false);
        island.hover(true);
        assert!(island.open);
        island.hover(false);
        assert!(!island.open);
    }
}
