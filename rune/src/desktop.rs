use crate::{
    Island, Timer,
    agents::Agent,
    captions::{Player, SpotifyPane},
    media::Track,
    platform,
};
use chrono::{Local, NaiveTime};
use rune::{Image, ImageCache, TextEdit, Tx};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Timer,
    Rail,
    Widgets,
    Clips,
    Files,
    Agents,
    Tools,
    Search,
    Settings,
    Updates,
    Layout,
    Alarms,
    Camera,
    Mixer,
    Language,
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub hover: bool,
    pub hide_fullscreen: bool,
    pub light: bool,
    pub motion: usize,
    pub widget: usize,
    #[serde(deserialize_with = "shortcut_slots")]
    pub shortcuts: [usize; 6],
    #[serde(deserialize_with = "shortcut_slots")]
    pub bindings: [Option<(u32, u32)>; 6],
    pub order: [usize; 5],
    pub visible: [bool; 5],
    pub locale: usize,
    pub auto_lyrics: bool,
    pub spotify_sync: bool,
    pub clipboard_history: bool,
    pub alphabetical: bool,
    pub category: usize,
    pub widget_tab: usize,
    pub focus_minutes: u32,
    pub stopwatch: bool,
    pub pin_open: bool,
    pub companions: bool,
}

fn shortcut_slots<'de, T: Deserialize<'de> + Default, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<[T; 6], D::Error> {
    let mut slots = Vec::<T>::deserialize(input)?.into_iter();
    Ok(std::array::from_fn(|_| slots.next().unwrap_or_default()))
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hover: true,
            hide_fullscreen: true,
            light: false,
            motion: 0,
            widget: 0,
            shortcuts: [1, 2, 0, 0, 0, 0],
            bindings: [None; 6],
            order: [0, 1, 2, 3, 4],
            visible: [true; 5],
            locale: 0,
            auto_lyrics: false,
            spotify_sync: true,
            clipboard_history: false,
            alphabetical: false,
            category: 0,
            widget_tab: 0,
            focus_minutes: 25,
            stopwatch: false,
            pin_open: false,
            companions: true,
        }
    }
}

pub use crate::storage;

impl Settings {
    pub fn load() -> Self {
        let mut settings: Self = storage()
            .and_then(|base| fs::read(base.join("preferences.json")).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        settings.motion = settings.motion.min(3);
        settings.category = settings.category.min(2);
        settings.widget_tab = settings.widget_tab.min(2);
        settings.focus_minutes = settings.focus_minutes.clamp(1, 999);
        settings.widget = settings.widget.min(4);
        let mut order = settings.order;
        order.sort();
        if order != [0, 1, 2, 3, 4] {
            settings.order = [0, 1, 2, 3, 4];
        }
        if !settings.visible[settings.widget] {
            settings.visible[settings.widget] = true;
        }
        if settings.locale >= 17 {
            settings.locale = 0;
        }
        for binding in &mut settings.bindings {
            if binding.is_some_and(|(mods, key)| !platform::valid_binding(mods, key)) {
                *binding = None;
            }
        }
        for key in &mut settings.shortcuts {
            if *key >= platform::KEYS.len() {
                *key = 0;
            }
        }
        settings
    }

    fn save(&self) -> std::io::Result<()> {
        let base = storage().ok_or(std::io::ErrorKind::NotFound)?;
        fs::create_dir_all(&base)?;
        let temp = base.join("preferences.tmp");
        fs::write(&temp, serde_json::to_vec(self)?)?;
        fs::rename(temp, base.join("preferences.json"))
    }
}

pub enum Clip {
    Text(String),
    Picture(arboard::ImageData<'static>, Image),
}

impl Clip {
    pub fn matches(&self, filter: usize, query: &str) -> bool {
        match self {
            Self::Text(value) => filter != 2 && value.to_lowercase().contains(query),
            Self::Picture(..) => filter != 1 && "image".contains(query),
        }
    }
}

pub const SEARCH: usize = 0;
pub const FILTER: usize = 1;
pub const TASK: usize = 2;
pub const EVENT: usize = 3;
pub const NOTES: usize = 4;
pub const ALARM: usize = 5;
pub const SCRATCH: usize = 6;
pub const MINUTES: usize = 7;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Journal {
    tasks: Vec<(String, bool)>,
    events: Vec<String>,
    notes: String,
    alarms: Vec<i64>,
}

#[derive(Default)]
struct Heartbeat {
    deadline: f64,
}

fn until_next_second(nanos: u32) -> Duration {
    Duration::from_nanos(1_000_000_000 - u64::from(nanos))
}

impl Heartbeat {
    fn schedule(&mut self, clock: f64, interval: Duration) -> bool {
        let requested = clock + interval.as_secs_f64();
        // Reuse a pending wake when frame pacing shifts the estimate slightly.
        if self.deadline > clock && self.deadline <= requested + 0.002 {
            return false;
        }
        self.deadline = requested;
        true
    }
}

pub struct Desktop {
    pub page: Page,
    pub settings: Settings,
    pub verify: bool,
    pub updates: crate::update::Updates,
    pub window: isize,
    pub inputs: [TextEdit; 8],
    pub devices: crate::devices::Devices,
    pub beat: u8,
    heartbeat: Heartbeat,
    pub reduced: std::cell::Cell<bool>,
    pub recording: Option<usize>,
    pub edit: Option<(usize, usize)>,
    pub dragging: Option<usize>,
    pub pinned_count: usize,
    pub files: Vec<PathBuf>,
    pub previews: std::collections::HashMap<PathBuf, Option<Image>>,
    pub clip_generation: u64,
    pub apps: Vec<(String, String)>,
    pub selected: usize,
    pub agents: Vec<Agent>,
    pub clips: Vec<Clip>,
    pub clipboard: bool,
    pub offset: usize,
    pub tasks: Vec<(String, bool)>,
    pub events: Vec<String>,
    pub alarms: Vec<i64>,
    pub notice: Option<(String, Instant)>,
    pub track: Track,
    pub artwork: Option<Image>,
    pub images: Option<ImageCache>,
    pub lyrics: Vec<(u64, String)>,
    pub track_id: u64,
    pub syncing: bool,
    pub caption: Option<crate::captions::Lines>,
    lyric_cursor: usize,
    pub next_caption: Instant,
    pub spotify_pane: SpotifyPane,
    pub captions: Option<std::sync::mpsc::SyncSender<crate::captions::Request>>,
    pub battery: String,
    pub system: [Option<u8>; 3],
    pub monitor: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub undo_tool: Option<String>,

    pub service: Option<std::sync::mpsc::Sender<platform::Command>>,
    pub unavailable: [bool; 6],
    pub hidden: bool,
    pub pick_at: Option<Instant>,
    pub last_second: i64,
    focused: bool,
}

impl Desktop {
    pub fn new() -> Self {
        let mut fields = std::array::from_fn(|_| TextEdit::new(""));
        fields[ALARM] = TextEdit::new("08:00");
        Self {
            page: Page::Home,
            settings: Settings::default(),
            verify: true,
            updates: Default::default(),
            window: 0,
            inputs: fields,
            devices: Default::default(),
            beat: 0,
            heartbeat: Heartbeat::default(),
            reduced: std::cell::Cell::new(false),
            recording: None,
            edit: None,
            dragging: None,
            pinned_count: 0,
            files: vec![],
            previews: Default::default(),
            clip_generation: 0,
            apps: platform::defaults(),
            agents: vec![],
            selected: 0,
            clips: vec![],
            clipboard: false,
            offset: 0,
            tasks: vec![],
            events: vec![],
            alarms: vec![],
            notice: None,
            track: Track::default(),
            artwork: None,
            images: None,
            lyrics: vec![],
            track_id: 0,
            syncing: false,
            caption: None,
            lyric_cursor: 0,
            next_caption: Instant::now(),
            spotify_pane: SpotifyPane::Unknown,
            captions: None,
            battery: String::new(),
            system: [None; 3],
            monitor: Default::default(),
            undo_tool: None,

            service: None,
            unavailable: [false; 6],
            hidden: false,
            pick_at: None,
            last_second: 0,
            focused: false,
        }
    }

    pub fn reset_lyrics(&mut self) {
        self.track_id = self.track_id.wrapping_add(1);
        self.caption = None;
        self.syncing = false;
        self.spotify_pane = SpotifyPane::Unknown;
        self.next_caption = Instant::now();
        self.lyric_cursor = 0;
        self.lyrics.clear();
    }

    pub fn apply_caption(
        &mut self,
        pane: SpotifyPane,
        line: Option<crate::captions::Lines>,
    ) -> bool {
        // A failed read cannot undo a confirmed "no lyrics" for this track.
        if self.spotify_pane == SpotifyPane::Unavailable && pane == SpotifyPane::Unknown {
            return false;
        }
        let line = if !self.lyrics.is_empty()
            || self.syncing
            || (self.track.player == Player::Spotify && pane != SpotifyPane::Open)
        {
            None
        } else {
            line
        };
        if self.spotify_pane == pane && self.caption == line {
            return false;
        }
        self.spotify_pane = pane;
        self.caption = line;
        true
    }

    pub fn restore(&mut self) {
        self.settings = Settings::load();
        let Some(path) = storage().map(|dir| dir.join("journal.json")) else {
            return;
        };
        if !path.exists() {
            return;
        }
        let Some(data) = fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Journal>(&bytes).ok())
        else {
            self.notify("Could not read journal");
            return;
        };
        self.tasks = data.tasks;
        self.events = data.events;
        self.inputs[NOTES].replace_text(&data.notes);
        self.alarms = data
            .alarms
            .into_iter()
            .filter(|&stamp| stamp > Local::now().timestamp())
            .collect();
        self.alarms.sort();
        self.alarms.dedup();
    }

    pub fn save_journal(&mut self) {
        if self.verify {
            return;
        }
        let save = || -> std::io::Result<()> {
            let base = storage().ok_or(std::io::ErrorKind::NotFound)?;
            fs::create_dir_all(&base)?;
            let temp = base.join("journal.tmp");
            let data = Journal {
                tasks: self.tasks.clone(),
                events: self.events.clone(),
                notes: self.inputs[NOTES].text.clone(),
                alarms: self.alarms.clone(),
            };
            fs::write(&temp, serde_json::to_vec(&data)?)?;
            fs::rename(temp, base.join("journal.json"))
        };
        if save().is_err() {
            self.notify("Could not save journal");
        }
    }

    pub fn notify(&mut self, message: impl Into<String>) {
        self.notice = Some((message.into(), Instant::now() + Duration::from_secs(4)));
    }

    pub fn send(&mut self, command: platform::Command) {
        if self
            .service
            .as_ref()
            .is_none_or(|sender| sender.send(command).is_err())
        {
            self.notify("Service unavailable");
        }
    }

    pub fn persist(&mut self) {
        if !self.verify && self.settings.save().is_err() {
            self.notify("Could not save preferences");
        }
    }

    pub fn blur(&mut self) {
        self.devices.stop();
        platform::record(self, None);
        self.dragging = None;
        for field in &mut self.inputs {
            field.focused = false;
        }
        self.focused = false;
    }

    pub fn add_files(&mut self, files: Vec<PathBuf>) {
        for file in files {
            if !self.files.contains(&file) {
                self.files.insert(0, file);
            }
        }
        self.offset = 0;
    }

    pub fn add_entry(&mut self, index: usize) {
        let value = self.inputs[index].text.trim().to_string();
        if value.is_empty() {
            return;
        }
        if let Some((field, slot)) = self.edit.take().filter(|(field, _)| *field == index) {
            if field == TASK {
                self.tasks[slot].0 = value;
            } else {
                self.events[slot] = value;
            }
        } else if index == TASK {
            self.tasks.insert(0, (value, false));
        } else {
            self.events.insert(0, value);
        }
        self.inputs[index].replace_text("");
        self.offset = 0;
        self.save_journal();
    }

    pub fn hits(&self) -> Vec<&(String, String)> {
        let query = self.inputs[SEARCH].text.trim().to_lowercase();
        let mut results = self
            .apps
            .iter()
            .filter(|(name, _)| name.to_lowercase().contains(&query))
            .collect::<Vec<_>>();
        if !query.is_empty() {
            results.sort_by_key(|(name, _)| !name.to_lowercase().starts_with(&query));
        }
        results
    }

    pub fn toggle_alarm(&mut self) {
        let Ok(time) = NaiveTime::parse_from_str(self.inputs[ALARM].text.trim(), "%H:%M") else {
            self.notify("Use HH:MM");
            return;
        };
        let now = Local::now();
        let mut date = now.date_naive();
        if time <= now.time() {
            date = date.succ_opt().unwrap();
        }
        let deadline = date
            .and_time(time)
            .and_local_timezone(Local)
            .earliest()
            .map(|value| value.timestamp());
        if let Some(stamp) = deadline.filter(|stamp| *stamp > now.timestamp()) {
            if self.alarms.contains(&stamp) {
                self.notify("Alarm already set");
                return;
            }
            self.alarms.push(stamp);
            self.alarms.sort();
            self.save_journal();
            self.notify("Alarm set");
        } else {
            self.notify("Choose another time");
        }
    }

    pub fn remove_alarm(&mut self, slot: usize) {
        if slot < self.alarms.len() {
            self.alarms.remove(slot);
            self.offset = self.offset.min(self.alarms.len().saturating_sub(1) / 3 * 3);
            self.save_journal();
        }
    }
}

impl Island {
    pub fn set_minutes(&mut self, minutes: u32) {
        self.clock = Timer::new(Some(minutes));
        self.desk.settings.focus_minutes = minutes;
        self.desk.settings.stopwatch = false;
        self.desk.persist();
    }

    pub fn custom_time(&mut self) {
        if self.clock.running() || self.clock.minutes.is_none() {
            return;
        }
        if let Ok(minutes @ 1..=999) = self.desk.inputs[MINUTES].text.trim().parse::<u32>() {
            self.set_minutes(minutes);
            self.desk.inputs[MINUTES].replace_text("");
        } else {
            self.desk.notify("Enter 1 to 999 minutes");
        }
    }
    pub fn update_agents(&mut self, agents: Vec<Agent>) -> bool {
        let desk = &mut self.desk;
        if desk.agents == agents {
            return false;
        }
        if desk.page == Page::Agents && desk.offset >= agents.len() {
            desk.offset = 0;
        }
        // Apply every scan, but avoid background repaints for CPU samples alone.
        let repaint = (self.open && desk.page == Page::Agents)
            || desk.agents.len() != agents.len()
            || desk.agents.iter().zip(&agents).any(|(old, new)| {
                old.pid != new.pid
                    || old.host_pid != new.host_pid
                    || old.provider != new.provider
                    || old.host != new.host
                    || old.state != new.state
                    || old.tool != new.tool
            });
        desk.agents = agents;
        repaint
    }

    pub fn show(&mut self, page: Page) {
        self.pinned |= !self.open;
        self.suppress_hover = false;
        self.nav_hover = None;
        self.tool_tip = None;
        self.detail_text = None;
        self.desk.blur();
        self.desk.page = page;

        self.desk.notice = None;
        self.desk.offset = 0;
        self.desk.selected = 0;
        self.open = true;
    }

    pub fn launch_selected(&mut self) {
        if let Some((_, target)) = self.desk.hits().get(self.desk.selected) {
            if !self.desk.verify && platform::launch(target) {
                self.collapse();
            } else {
                self.desk.notify("Could not open app");
            }
        }
    }

    pub fn shortcut(&mut self, index: usize) {
        if self.desk.hidden {
            return;
        }
        if matches!(index, 0 | 1 | 3) {
            self.pinned = true;
        }
        match index {
            0 if self.open => self.collapse(),
            0 => self.show(self.desk.page),
            1 => {
                self.show(Page::Search);
                self.desk.inputs[SEARCH].focused = true;
            }
            2 => self.desk.send(platform::Command::Playback(1)),
            4 => self.desk.send(platform::Command::Playback(0)),
            5 => self.desk.send(platform::Command::Playback(2)),
            3 => {
                self.show(Page::Timer);
                if !self.clock.running() {
                    self.clock = Timer::new(Some(25));
                    self.now = Instant::now();
                    self.clock.toggle(self.now);
                }
            }
            _ => {}
        }
    }

    pub fn poll_desktop(&mut self, clock: f64, tx: &mut Tx) -> bool {
        if self.desk.window == 0 {
            return false;
        }
        let mut interval = Duration::from_secs(1);
        let mut changed = platform::events(self, tx);
        if !self.desk.verify {
            changed |= self.desk.updates.poll(self.app.as_ref());
        }
        if !self.desk.verify
            && !self.desk.hidden
            && !self.pinned
            && (self.open || self.suppress_hover || self.desk.settings.hover)
        {
            let size = if !self.open {
                crate::COMPACT
            } else if self.desk.page == Page::Rail {
                crate::view::RAIL
            } else {
                crate::SIZE
            };
            if let Some(inside) = platform::pointer_inside(self.desk.window, size) {
                changed |= self.recover_pointer(inside, Instant::now());
            }
            interval = Duration::from_millis(40);
        }
        if self.open && self.desk.page == Page::Files && !self.desk.verify {
            let desk = &mut self.desk;
            let visible = &desk.files
                [desk.offset.min(desk.files.len())..(desk.offset + 4).min(desk.files.len())];
            desk.previews.retain(|path, _| visible.contains(path));
            if desk.previews.len() != visible.len() {
                let mut pending = Vec::new();
                for path in visible {
                    if !desk.previews.contains_key(path) {
                        desk.previews.insert(path.clone(), None);
                        if platform::media_kind(path).is_some() {
                            pending.push(path.clone());
                        }
                    }
                }
                if !pending.is_empty() {
                    desk.send(platform::Command::Thumbnails(pending));
                }
            }
        }
        let desk = &mut self.desk;
        if self.open
            && desk.page == Page::Home
            && desk.settings.widget == 0
            && desk.track.player != Player::Other
            && ((desk.lyrics.is_empty() && !desk.syncing)
                || (desk.track.player == Player::Spotify
                    && matches!(
                        desk.spotify_pane,
                        SpotifyPane::Unknown | SpotifyPane::Unavailable
                    )))
            && !desk.track.title.is_empty()
        {
            if let Some(sender) = &desk.captions
                && Instant::now() >= desk.next_caption
            {
                desk.next_caption = Instant::now()
                    + Duration::from_millis(
                        if desk.track.player == Player::Spotify
                            && desk.spotify_pane != SpotifyPane::Open
                        {
                            3000
                        } else if desk.track.playing {
                            300
                        } else {
                            900
                        },
                    );
                let _ = sender.try_send((
                    desk.track_id,
                    desk.track.player,
                    desk.track.title.clone(),
                    desk.track.artist.clone(),
                ));
            }
            if desk.captions.is_some() {
                interval =
                    interval.min(desk.next_caption.saturating_duration_since(Instant::now()));
            }
        } else {
            desk.caption = None;
        }
        if self.open
            && desk.page == Page::Home
            && desk.settings.widget == 0
            && desk.track.playing
            && !desk.lyrics.is_empty()
            && desk.spotify_pane != SpotifyPane::Unavailable
        {
            let position = desk.track.elapsed_ms();
            let cursor = desk.lyrics.partition_point(|line| line.0 <= position);
            if let Some((next, _)) = desk.lyrics.get(cursor) {
                interval = interval.min(Duration::from_millis(next - position));
            }
            changed |= desk.lyric_cursor != cursor;
            desk.lyric_cursor = cursor;
        }
        let live_motion = self.live_motion(Instant::now());
        if live_motion
            && self.desk.settings.companions
            && if self.open {
                self.desk.page == Page::Agents
                    && self
                        .desk
                        .agents
                        .iter()
                        .skip(self.desk.offset)
                        .take(4)
                        .any(|agent| {
                            agent.state == "Working" && !crate::view::has_logo(agent.harness())
                        })
            } else {
                self.desk
                    .agents
                    .first()
                    .is_some_and(|agent| agent.state == "Working")
            }
        {
            let beat = (Local::now().timestamp_millis() / 500) as u8;
            interval = interval.min(Duration::from_millis(500));
            changed |= beat != self.desk.beat;
            self.desk.beat = beat;
        }
        self.desk.monitor.store(
            self.open && self.desk.page == Page::Home && self.desk.settings.widget == 3,
            std::sync::atomic::Ordering::Relaxed,
        );
        self.desk.devices.spotify.store(
            self.desk.track.player == crate::captions::Player::Spotify,
            std::sync::atomic::Ordering::Release,
        );
        let mode = if !self.open
            && !self.desk.hidden
            && self.desk.track.playing
            && !self.clock.running()
            && self.desk.notice.is_none()
            && !self
                .desk
                .agents
                .iter()
                .any(|agent| agent.state == "Waiting")
            && live_motion
        {
            4
        } else if !self.open {
            0
        } else if self.desk.page == Page::Mixer {
            2
        } else if self.desk.page == Page::Home && self.desk.track.playing && live_motion {
            1
        } else if self.desk.page == Page::Home && !self.desk.track.title.is_empty() {
            3
        } else {
            0
        };
        let previous = self
            .desk
            .devices
            .mode
            .swap(mode, std::sync::atomic::Ordering::AcqRel);
        if matches!(previous, 1 | 4) && !matches!(mode, 1 | 4) {
            self.desk.devices.peaks = [4, 8, 12, 6, 10, 16, 10, 5, 10, 16, 8, 4];
            changed = true;
        }
        if mode != 0 && previous != mode {
            self.desk.devices.send(crate::devices::Change::Refresh);
        }
        let editing = self.open && self.desk.inputs.iter().any(|edit| edit.focused);
        if editing && !self.desk.focused {
            self.pinned = true;
            if !self.desk.verify {
                platform::activate(self.desk.window);
            }
        }
        self.desk.focused = editing;
        if self
            .desk
            .notice
            .as_ref()
            .is_some_and(|(_, until)| Instant::now() >= *until)
        {
            self.desk.notice = None;
            changed = true;
        }
        let wall = Local::now();
        let second = wall.timestamp();
        if self.open && self.desk.page == Page::Home && self.desk.settings.widget == 1 {
            interval = interval.min(until_next_second(wall.timestamp_subsec_nanos()));
        }
        if self.clock.running() {
            interval = interval.min(self.clock.next_tick(Instant::now()));
        }
        if self.desk.heartbeat.schedule(clock, interval) {
            tx.wake_after(interval);
        }
        if self.desk.last_second != second {
            let minute_changed = self.desk.last_second.div_euclid(60) != second.div_euclid(60);
            self.desk.last_second = second;
            if self
                .desk
                .alarms
                .first()
                .is_some_and(|&deadline| second >= deadline)
            {
                self.desk.alarms.retain(|&deadline| deadline > second);
                self.desk.save_journal();
                self.show(Page::Timer);
                self.desk.notify("Alarm finished");
                platform::chime(self.desk.verify);
                changed = true;
            }
            changed |= self.open
                && self.desk.page == Page::Home
                && (self.desk.track.playing
                    || self.desk.settings.widget == 1
                    || (self.desk.settings.widget == 2 && minute_changed));
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_changes_repaint_without_opening_the_island() {
        let mut island = Island::new();
        let rows = |count| {
            (1..=count)
                .map(|pid| Agent {
                    pid,
                    ..crate::sample_agent()
                })
                .collect::<Vec<_>>()
        };
        assert!(island.update_agents(rows(2)));
        assert!(!island.update_agents(rows(2)));
        let mut changed = rows(2);
        changed[1].state = "Idle".into();
        assert!(island.update_agents(changed));
        assert!(island.update_agents(rows(1)));
        assert_eq!(island.desk.agents.len(), 1);
        assert!(island.update_agents(vec![]));
        assert!(island.desk.agents.is_empty());
        assert!(!island.open);

        island.show(Page::Home);
        assert!(island.update_agents(rows(5)));
        island.show(Page::Agents);
        island.desk.offset = 4;
        assert!(island.update_agents(rows(4)));
        assert_eq!(island.desk.offset, 0);
        let mut sample = rows(4);
        sample[1].cpu += 1;
        assert!(island.update_agents(sample));
    }

    #[test]
    fn local_clock_realigns_after_late_frames() {
        let mut ms: u64 = 982;
        for second in 1..=120 {
            let delay = until_next_second(((ms % 1000) * 1_000_000) as u32);
            ms += delay.as_millis() as u64 + (second * 23 % 46);
            assert_eq!(ms / 1000, second);
            assert!(ms % 1000 < 46);
        }
    }

    #[test]
    fn motion_frames_do_not_multiply_heartbeat_timers() {
        let mut heartbeat = Heartbeat::default();
        let second = Duration::from_secs(1);
        assert!(heartbeat.schedule(0., second));
        for frame in 1..120 {
            assert!(!heartbeat.schedule(frame as f64 / 120., second));
        }
        assert!(heartbeat.schedule(1., second));
        assert!(heartbeat.schedule(1.1, Duration::from_millis(250)));
        assert!(!heartbeat.schedule(1.2, second));
        assert!(heartbeat.schedule(1.36, second));
    }

    #[test]
    fn old_shortcuts_keep_user_bindings() {
        let prefs: Settings =
            serde_json::from_str(r#"{"shortcuts":[0,2,0,0],"bindings":[[3,75],null,null,null]}"#)
                .unwrap();
        assert_eq!(prefs.shortcuts, [0, 2, 0, 0, 0, 0]);
        assert_eq!(
            prefs.bindings,
            [Some((3, 75)), None, None, None, None, None]
        );
    }

    #[test]
    fn custom_countdown_checks_range_and_running_state() {
        let mut state = Island::new();
        for (input, expect) in [("0", 25), ("1000", 25), ("7", 7)] {
            state.desk.inputs[MINUTES].replace_text(input);
            state.custom_time();
            assert_eq!(state.clock.minutes, Some(expect));
        }
        state.clock.toggle(Instant::now());
        state.desk.inputs[MINUTES].replace_text("8");
        state.custom_time();
        assert_eq!(state.clock.minutes, Some(7));
    }

    #[test]
    fn edits_keep_completion_and_event_order() {
        let mut desk = Desktop::new();
        desk.tasks.push(("One".into(), true));
        desk.events.push("Morning".into());
        for field in [TASK, EVENT] {
            desk.edit = Some((field, 0));
            desk.inputs[field].replace_text("Updated");
            desk.add_entry(field);
        }
        assert_eq!(desk.tasks, vec![("Updated".into(), true)]);
        assert_eq!(desk.events, ["Updated"]);
    }

    #[test]
    fn changing_tabs_keeps_user_data_and_clears_old_focus() {
        let mut state = Island::new();
        state.show(Page::Widgets);
        state.desk.inputs[TASK].replace_text("  Read  ");
        state.desk.add_entry(TASK);
        state.desk.inputs[NOTES].replace_text("note");
        state.desk.inputs[NOTES].focused = true;
        state.shortcut(1);
        assert!(state.desk.inputs[SEARCH].focused);
        assert!(!state.desk.inputs[NOTES].focused);
        assert_eq!(state.desk.inputs[NOTES].text, "note");
        assert_eq!(state.desk.tasks[0].0, "Read");
        state.desk.inputs[SEARCH].replace_text("calc");
        assert_eq!(state.desk.hits()[0].0, "Calculator");
        state.collapse();
        assert!(!state.desk.inputs[SEARCH].focused);
    }

    #[test]
    fn track_change_discards_late_results_and_missing_lyrics_clear_the_panel() {
        let mut desk = Desktop::new();
        desk.track.player = Player::Spotify;
        let old = desk.track_id;
        let stale = || {
            Some(crate::captions::Lines {
                current: "previous".into(),
                ..Default::default()
            })
        };
        desk.apply_caption(SpotifyPane::Open, stale());
        assert!(desk.caption.is_some());
        desk.reset_lyrics();
        desk.syncing = true;
        desk.finish_lyrics(old, vec![(0, "old".into())]);
        assert!(desk.syncing && desk.caption.is_none() && desk.lyrics.is_empty());
        desk.finish_lyrics(desk.track_id, vec![]);
        desk.apply_caption(SpotifyPane::Unknown, stale());
        assert!(desk.caption.is_none());
        desk.apply_caption(SpotifyPane::Unavailable, stale());
        desk.apply_caption(SpotifyPane::Unknown, None);
        assert!(desk.caption.is_none() && desk.spotify_pane == SpotifyPane::Unavailable);
        desk.reset_lyrics();
        assert_eq!(desk.spotify_pane, SpotifyPane::Unknown);
        desk.finish_lyrics(desk.track_id, vec![(0, "new".into())]);
        assert_eq!(desk.lyrics[0].1, "new");
    }

    #[test]
    fn restart_preserves_preferences_without_copying_clipboard_data() {
        let mut desk = Desktop::new();
        desk.settings = serde_json::from_str(r#"{"light":true}"#).unwrap();
        assert!(desk.settings.spotify_sync && !desk.settings.clipboard_history);
        platform::toggle_clipboard(&mut desk);
        desk.settings.spotify_sync = false;
        desk.settings.widget_tab = 2;
        desk.settings.category = 1;
        desk.settings.alphabetical = true;
        desk.settings.focus_minutes = 45;
        desk.settings.stopwatch = true;
        desk.clips.push(Clip::Text("private sample".into()));
        let saved = serde_json::to_string(&desk.settings).unwrap();
        assert!(!saved.contains("private sample"));
        let restored: Settings = serde_json::from_str(&saved).unwrap();
        assert!(restored == desk.settings);
        assert!(restored.clipboard_history && !restored.spotify_sync);
    }

    #[test]
    fn shelf_deduplicates_and_history_clears_on_opt_out() {
        let mut desk = Desktop::new();
        desk.add_files(vec![
            "alpha.txt".into(),
            "alpha.txt".into(),
            "beta.txt".into(),
        ]);
        assert_eq!(desk.files.len(), 2);
        platform::toggle_clipboard(&mut desk);
        desk.clips.push(Clip::Text("Sample".into()));
        assert!(desk.clips[0].matches(1, "sam"));
        assert!(!desk.clips[0].matches(2, ""));
        platform::toggle_clipboard(&mut desk);
        assert!(desk.clips.is_empty());
        assert!(!desk.settings.clipboard_history);
    }

    #[test]
    fn alarm_validates_schedules_and_cancels() {
        let mut desk = Desktop::new();
        desk.inputs[ALARM].replace_text("33:90");
        desk.toggle_alarm();
        assert!(desk.alarms.is_empty());
        desk.inputs[ALARM].replace_text("13:10");
        desk.toggle_alarm();
        assert!(desk.alarms[0] > Local::now().timestamp());
        desk.toggle_alarm();
        assert_eq!(desk.alarms.len(), 1);
        desk.inputs[ALARM].replace_text("14:12");
        desk.toggle_alarm();
        assert!(desk.alarms[0] < desk.alarms[1]);
        desk.remove_alarm(1);
        desk.remove_alarm(0);
        assert!(desk.alarms.is_empty());
    }
}
