use crate::{Island, desktop::Page, devices::Apartment};
use rune::OverlayHandle;
use std::{path::Path, sync::mpsc};
use windows::Win32::{
    System::{Com::*, Variant::VARIANT},
    UI::Accessibility::*,
};
use windows_sys::Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Player {
    Spotify,
    Browser,
    #[default]
    Other,
}

impl Player {
    pub fn identify(id: &str) -> Self {
        let name = id.to_ascii_lowercase();
        if name.contains("spotify") {
            Self::Spotify
        } else if [
            "chrome",
            "msedge",
            "firefox",
            "brave",
            "opera",
            "vivaldi",
            "youtube",
            "arc.browser",
        ]
        .iter()
        .any(|part| name.contains(part))
        {
            Self::Browser
        } else {
            Self::Other
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify",
            Self::Browser => "YouTube",
            Self::Other => "",
        }
    }
}

pub type Request = (u64, Player, String, String);

struct Target<'a> {
    player: Player,
    title: &'a str,
    window: HWND,
}

unsafe extern "system" fn find(hwnd: HWND, data: LPARAM) -> i32 {
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let target = &mut *(data as *mut Target<'_>);
        let mut title = [0; 512];
        let length = GetWindowTextW(hwnd, title.as_mut_ptr(), 512);
        if length == 0 {
            return 1;
        }
        if target.player == Player::Browser {
            let name = String::from_utf16_lossy(&title[..length as usize]);
            if !name.contains(" - YouTube") || !name.contains(target.title) {
                return 1;
            }
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return 1;
        }
        let mut path = [0; 1024];
        let mut size = path.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        if ok == 0 {
            return 1;
        }
        let full = String::from_utf16_lossy(&path[..size as usize]);
        let exe = Path::new(&full)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if matches!(
            (target.player, exe.as_str()),
            (Player::Spotify, "spotify.exe")
                | (
                    Player::Browser,
                    "chrome.exe"
                        | "msedge.exe"
                        | "firefox.exe"
                        | "brave.exe"
                        | "opera.exe"
                        | "vivaldi.exe"
                        | "arc.exe"
                )
        ) {
            target.window = hwnd;
            return 0;
        }
        1
    }
}

fn root(client: &IUIAutomation, player: Player, title: &str) -> Option<IUIAutomationElement> {
    let mut target = Target {
        player,
        title,
        window: std::ptr::null_mut(),
    };
    unsafe {
        EnumWindows(Some(find), std::ptr::from_mut(&mut target) as isize);
        if target.window.is_null() {
            return None;
        }
        client
            .ElementFromHandle(windows::Win32::Foundation::HWND(target.window))
            .ok()
    }
}

#[derive(Default, PartialEq, Clone)]
pub struct Lines {
    pub previous: String,
    pub current: String,
    pub next: String,
}
pub struct VolumeBar {
    pub range: IUIAutomationRangeValuePattern,
}

impl VolumeBar {
    pub fn set(&self, level: i32) -> Option<()> {
        unsafe {
            // The UI Automation range works without focus or client coordinates.
            let value = f64::from(level.clamp(0, 100)) / 100.;
            self.range.SetValue(value).ok()?;
            // Spotify can commit the previous input on the first change.
            // Recheck on the audio worker after the player processes it.
            std::thread::sleep(std::time::Duration::from_millis(80));
            if (self.range.CurrentValue().ok()? - value).abs() > 0.005 {
                self.range.SetValue(value).ok()?;
            }
            Some(())
        }
    }
}

pub fn spotify_volume() -> Option<VolumeBar> {
    unsafe {
        let client: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let player = root(&client, Player::Spotify, "")?;
        let slider = client
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_SliderControlTypeId.0),
            )
            .ok()?;
        let sliders = player.FindAll(TreeScope_Descendants, &slider).ok()?;
        let walker = client.RawViewWalker().ok()?;
        for index in 0..sliders.Length().ok()? {
            let element = sliders.GetElement(index).ok()?;
            let Ok(range) = element
                .GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId)
            else {
                continue;
            };
            if range.CurrentMinimum().ok()? != 0.
                || range.CurrentMaximum().ok()? != 1.
                || range.CurrentIsReadOnly().ok()?.as_bool()
            {
                continue;
            }
            let mut ancestor = element;
            for _ in 0..5 {
                let Ok(parent) = walker.GetParentElement(&ancestor) else {
                    break;
                };
                ancestor = parent;
                let class = ancestor.CurrentClassName().ok()?.to_string();
                if class
                    .split_whitespace()
                    .any(|name| name == "main-nowPlayingBar-volumeBar")
                {
                    return Some(VolumeBar { range });
                }
            }
        }
        None
    }
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpotifyPane {
    #[default]
    Unknown,
    Unavailable,
    Closed,
    Open,
}

fn matches_song(links: &[String], title: &str, artist: &str) -> bool {
    let Some((song, artists)) = links.split_first() else {
        return false;
    };
    let same = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase();
    !title.trim().is_empty()
        && !artist.trim().is_empty()
        && same(song, title)
        && (artists.first().is_some_and(|name| same(name, artist))
            || same(&artists.join(", "), artist))
}

// Spotify can keep an old accessibility tree while minimized. The top-level
// window title advances independently, so verify the links inside the player.
fn now_playing(
    client: &IUIAutomation,
    root: &IUIAutomationElement,
) -> Option<(IUIAutomationElement, Vec<String>)> {
    unsafe {
        let widget = client
            .CreatePropertyCondition(
                UIA_ClassNamePropertyId,
                &VARIANT::from("main-nowPlayingWidget-nowPlaying"),
            )
            .ok()?;
        let now = root.FindFirst(TreeScope_Descendants, &widget).ok()?;
        let link = client
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_HyperlinkControlTypeId.0),
            )
            .ok()?;
        let links = now.FindAll(TreeScope_Descendants, &link).ok()?;
        let mut names = Vec::new();
        for i in 0..links.Length().ok()? {
            names.push(links.GetElement(i).ok()?.CurrentName().ok()?.to_string());
        }
        Some((now, names))
    }
}

fn spotify_pane(
    client: &IUIAutomation,
    root: &IUIAutomationElement,
    title: &str,
    artist: &str,
) -> Option<SpotifyPane> {
    unsafe {
        let (now, names) = now_playing(client, root)?;
        if !matches_song(&names, title, artist) {
            return None;
        }
        let bar = client.RawViewWalker().ok()?.GetParentElement(&now).ok()?;
        let filter = client
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_ButtonControlTypeId.0),
            )
            .ok()?;
        let buttons = bar.FindAll(TreeScope_Descendants, &filter).ok()?;
        for index in 0..buttons.Length().ok()? {
            let button = buttons.GetElement(index).ok()?;
            if !button
                .CurrentClassName()
                .ok()?
                .to_string()
                .split_whitespace()
                .any(|name| name == "main-nowPlayingBar-lyricsButton")
            {
                continue;
            }
            if !button.CurrentIsEnabled().ok()?.as_bool() {
                return Some(SpotifyPane::Unavailable);
            }
            let toggle: IUIAutomationTogglePattern =
                button.GetCurrentPatternAs(UIA_TogglePatternId).ok()?;
            return Some(if toggle.CurrentToggleState().ok()? == ToggleState_On {
                SpotifyPane::Open
            } else {
                SpotifyPane::Closed
            });
        }
        None
    }
}

fn current(client: &IUIAutomation, root: &IUIAutomationElement, player: Player) -> Option<Lines> {
    unsafe {
        let class = match player {
            Player::Spotify => "lyrics-lyricsContent-lyric lyrics-lyricsContent-active",
            Player::Browser => "ytp-caption-segment",
            Player::Other => return None,
        };
        let active = client
            .CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from(class))
            .ok()?;
        let text = client
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_TextControlTypeId.0),
            )
            .ok()?;
        let rows = root.FindAll(TreeScope_Descendants, &active).ok()?;
        let mut lines = Lines::default();
        let line = &mut lines.current;
        for index in 0..rows.Length().ok()?.min(6) {
            let row = rows.GetElement(index).ok()?;
            if player == Player::Spotify
                && index == 0
                && let Ok(walker) = client.RawViewWalker()
            {
                let neighbor =
                    |element: windows::core::Result<IUIAutomationElement>| -> Option<String> {
                        let element = element.ok()?;
                        if !element
                            .CurrentClassName()
                            .ok()?
                            .to_string()
                            .split_whitespace()
                            .any(|name| name == "lyrics-lyricsContent-lyric")
                        {
                            return None;
                        }
                        let mut name = element.CurrentName().ok()?.to_string();
                        if name.is_empty() {
                            name = element
                                .FindFirst(TreeScope_Descendants, &text)
                                .ok()?
                                .CurrentName()
                                .ok()?
                                .to_string();
                        }
                        Some(name.chars().take(180).collect())
                    };
                lines.previous =
                    neighbor(walker.GetPreviousSiblingElement(&row)).unwrap_or_default();
                lines.next = neighbor(walker.GetNextSiblingElement(&row)).unwrap_or_default();
            }
            let mut label = row.CurrentName().ok()?.to_string();
            if label.is_empty()
                && let Ok(child) = row.FindFirst(TreeScope_Descendants, &text)
            {
                label = child.CurrentName().ok()?.to_string();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(label.trim());
        }
        (!line.trim().is_empty()).then_some(lines)
    }
}

#[test]
fn lyrics_require_the_player_to_have_caught_up() {
    let links = ["Circles".to_string(), "po9t".to_string()];
    assert!(matches_song(&links, "Circles", "po9t"));
    assert!(!matches_song(&links, "Other", "po9t"));
    assert!(!matches_song(&links, "Circles", "Another artist"));
    assert!(!matches_song(&[], "Circles", "po9t"));
}

#[test]
#[ignore = "reads the current Spotify accessibility tree without changing playback"]
fn spotify_metadata() {
    let _apartment = Apartment::open().unwrap();
    let client: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap() };
    let root = root(&client, Player::Spotify, "").unwrap();
    let (_, links) = now_playing(&client, &root).expect("Spotify now playing links");
    assert!(links.len() >= 2);
    let pane = spotify_pane(&client, &root, &links[0], &links[1]).expect("Spotify lyrics control");
    println!("Matched Spotify panel: {pane:?}");
    assert!(spotify_pane(&client, &root, "unrelated test track", &links[1]).is_none());
    assert!(spotify_pane(&client, &root, &links[0], "unrelated artist").is_none());
}

#[derive(Default)]
struct CaptionHistory {
    track: Option<u64>,
    previous: Option<Lines>,
    stale: Option<Lines>,
}

impl CaptionHistory {
    fn filter(
        &mut self,
        id: u64,
        player: Player,
        line: Option<Lines>,
        unavailable: bool,
    ) -> Option<Lines> {
        if self.track != Some(id) {
            self.stale = self.previous.take().or(self.stale.take());
            self.track = Some(id);
        }
        if player == Player::Spotify
            && (unavailable
                || line
                    .as_ref()
                    .zip(self.stale.as_ref())
                    .is_some_and(|(line, old)| line.current == old.current))
        {
            return None;
        }
        if line.is_some() {
            self.stale = None;
            self.previous = line.clone();
        }
        line
    }
}

#[test]
fn rapid_changes_reject_previous_spotify_lines() {
    let mut cache = CaptionHistory::default();
    let sample = |text: &str| {
        Some(Lines {
            current: text.into(),
            ..Default::default()
        })
    };
    assert!(
        cache
            .filter(1, Player::Spotify, sample("one"), false)
            .is_some()
    );
    assert!(cache.filter(2, Player::Spotify, None, false).is_none());
    let mut shifted = sample("one").unwrap();
    shifted.next = "different neighbor".into();
    assert!(
        cache
            .filter(2, Player::Spotify, Some(shifted), false)
            .is_none()
    );
    assert!(
        cache
            .filter(3, Player::Spotify, sample("one"), false)
            .is_none()
    );
    assert!(
        cache
            .filter(3, Player::Spotify, sample("three"), false)
            .is_some()
    );
    assert!(
        cache
            .filter(4, Player::Spotify, sample("four"), true)
            .is_none()
    );
}

pub fn start(pill: OverlayHandle<Island>) -> mpsc::SyncSender<Request> {
    let (send, receive) = mpsc::sync_channel::<Request>(0);
    std::thread::spawn(move || {
        let Ok(_apartment) = Apartment::open() else {
            return;
        };
        let Ok(client): windows::core::Result<IUIAutomation> =
            (unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) })
        else {
            return;
        };
        let mut history = CaptionHistory::default();
        for (track_id, player, title, artist) in receive {
            let root = root(&client, player, &title);
            let pane = if player == Player::Spotify {
                root.as_ref()
                    .and_then(|root| spotify_pane(&client, root, &title, &artist))
                    .unwrap_or_default()
            } else {
                SpotifyPane::Unknown
            };
            let allowed = player != Player::Spotify || pane == SpotifyPane::Open;
            let line = root
                .as_ref()
                .filter(|_| allowed)
                .and_then(|root| current(&client, root, player));
            let line = history.filter(track_id, player, line, !allowed);
            pill.update_if(move |state, _| {
                let desk = &mut state.desk;
                if !state.open
                    || desk.page != Page::Home
                    || desk.settings.widget != 0
                    || desk.track_id != track_id
                    || desk.track.player != player
                    || desk.track.title != title
                    || desk.track.artist != artist
                {
                    return false;
                }
                desk.apply_caption(pane, line)
            });
        }
    });
    send
}
