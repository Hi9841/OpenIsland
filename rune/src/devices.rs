use crate::{Island, desktop::Page};
use rune::{Image, OverlayHandle};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, BitmapSize, SoftwareBitmap},
    Media::Capture::{
        Frames::{MediaFrameReaderStartStatus, MediaFrameSourceKind},
        MediaCapture, MediaCaptureInitializationSettings, MediaCaptureMemoryPreference,
        StreamingCaptureMode,
    },
    Storage::Streams::{Buffer, DataReader},
    Win32::{
        Media::Audio::*,
        System::{Com::*, WinRT::*},
    },
    core::{HSTRING, Interface, Result},
};

pub(crate) struct Apartment;
impl Apartment {
    pub(crate) fn clipboard() -> Result<Self> {
        unsafe {
            RoInitialize(RO_INIT_SINGLETHREADED)?;
        }
        Ok(Self)
    }
    pub(crate) fn open() -> Result<Self> {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}

#[derive(PartialEq, Clone)]
pub struct Channel {
    pub active: bool,
    pub id: String,
    pub name: String,
    pub level: i32,
    pub muted: bool,
}

pub enum Change {
    Refresh,
    Volume(String, i32),
    Mute(String, bool),
}

#[derive(Default)]
pub struct Devices {
    pub channels: Vec<Channel>,
    pub spotify_slider: Option<Channel>,
    pub peaks: [u8; 12],
    pub frame: Option<Image>,
    pub camera: Option<Arc<AtomicBool>>,
    pub camera_error: bool,
    pub audio_error: bool,
    pub spotify: Arc<AtomicBool>,
    pub mode: Arc<AtomicU8>,
    pub sender: Option<mpsc::Sender<Change>>,
}

impl Devices {
    pub fn player(&self, track: &crate::media::Track) -> Option<&Channel> {
        if track.player == crate::captions::Player::Spotify {
            return self.spotify_slider.as_ref();
        }
        self.channels
            .iter()
            .filter(|channel| {
                track
                    .source
                    .split(|ch: char| !ch.is_alphanumeric())
                    .any(|name| name.eq_ignore_ascii_case(&channel.name))
            })
            .max_by_key(|channel| channel.active)
    }
    pub fn stop(&mut self) {
        if let Some(flag) = self.camera.take() {
            flag.store(false, Ordering::Release);
        }
        self.frame = None;
        self.camera_error = false;
    }
    pub fn send(&self, change: Change) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(change);
        }
    }
}

fn endpoint() -> Result<IMMDevice> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)
    }
}

fn sessions(change: Option<Change>) -> Result<Vec<Channel>> {
    unsafe {
        let manager: IAudioSessionManager2 = endpoint()?.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        let mut rows = Vec::new();
        for index in 0..list.GetCount()? {
            let Ok(control) = list.GetSession(index) else {
                continue;
            };
            let Ok(info) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            if info.GetState()? == AudioSessionStateExpired {
                continue;
            }
            let Ok(volume) = info.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let identifier = info.GetSessionInstanceIdentifier()?;
            let id = identifier.to_string();
            CoTaskMemFree(Some(identifier.0.cast()));
            let Ok(id) = id else { continue };
            let pid = info.GetProcessId()?;
            match &change {
                Some(Change::Volume(target, level)) if *target == id => volume
                    .SetMasterVolume((*level as f32 / 100.).clamp(0., 1.), std::ptr::null())?,
                Some(Change::Mute(target, mute)) if *target == id => {
                    volume.SetMute(*mute, std::ptr::null())?
                }
                _ => {}
            }
            let name = if pid == 0 {
                "System sounds".to_string()
            } else {
                id.split('|')
                    .nth(1)
                    .and_then(|path| path.rsplit('\\').next())
                    .and_then(|file| file.split('%').next())
                    .filter(|file| file.to_lowercase().ends_with(".exe"))
                    .map(|file| file[..file.len() - 4].to_owned())
                    .unwrap_or_else(|| format!("App {pid}"))
            };
            rows.push(Channel {
                active: info.GetState()? == AudioSessionStateActive,
                id,
                name,
                level: (volume.GetMasterVolume()? * 100.).round() as i32,
                muted: volume.GetMute()?.as_bool(),
            });
        }
        rows.sort_by(|left, right| (&left.name, &left.id).cmp(&(&right.name, &right.id)));
        Ok(rows)
    }
}

pub const PLAYER_VOLUME: &str = "spotify:volume";
#[derive(Default)]
struct PlayerVolume {
    slider: Option<crate::captions::VolumeBar>,
    restore: i32,
}
impl PlayerVolume {
    fn read(&mut self, change: &Option<Change>) -> Option<Channel> {
        if self.slider.is_none() {
            self.slider = crate::captions::spotify_volume();
        }
        let slider = self.slider.as_ref()?;
        let level = unsafe {
            let current = slider.range.CurrentValue().ok()?;
            let next = match change {
                Some(Change::Volume(target, level)) if target == PLAYER_VOLUME => Some(*level),
                Some(Change::Mute(target, true)) if target == PLAYER_VOLUME => {
                    self.restore = (current * 100.).round() as i32;
                    Some(0)
                }
                Some(Change::Mute(target, false)) if target == PLAYER_VOLUME => {
                    Some(self.restore.max(1))
                }
                _ => None,
            };
            if let Some(level) = next {
                slider.set(level)?;
                level.clamp(0, 100)
            } else {
                (current * 100.).round() as i32
            }
        };
        Some(Channel {
            name: "Spotify".into(),
            id: PLAYER_VOLUME.into(),
            level,
            active: true,
            muted: level == 0,
        })
    }
}

pub fn audio(pill: OverlayHandle<Island>) {
    let (sender, receiver) = mpsc::channel();
    let mode = Arc::new(AtomicU8::new(0));
    let spotify = Arc::new(AtomicBool::new(false));
    let flag = spotify.clone();
    let shared = mode.clone();
    pill.update(move |state, _| {
        state.desk.devices.sender = Some(sender);
        state.desk.devices.mode = shared;
        state.desk.devices.spotify = flag;
    });
    thread::spawn(move || {
        let Ok(_apartment) = Apartment::open() else {
            return;
        };
        let mut player = PlayerVolume::default();
        let mut sampled = std::time::Instant::now();
        let mut meter: Option<Endpoints::IAudioMeterInformation> = None;
        loop {
            let active = mode.load(Ordering::Acquire);
            let wait = match active {
                1 | 4 => 42,
                2 | 3 => 550,
                _ => 1000,
            };
            let mut change = match receiver.recv_timeout(Duration::from_millis(wait)) {
                Ok(change) => Some(change),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            };
            let active = mode.load(Ordering::Acquire);
            if let Some(Change::Volume(id, level)) = &mut change {
                while let Ok(next) = receiver.try_recv() {
                    match next {
                        Change::Volume(target, value) if *id == target => *level = value,
                        Change::Refresh => {}
                        other => {
                            let pending = Some(Change::Volume(id.clone(), *level));
                            if *id == PLAYER_VOLUME {
                                player.read(&pending);
                            } else {
                                let _ = sessions(pending);
                            }
                            change = Some(other);
                            break;
                        }
                    }
                }
            }
            if !matches!(active, 1 | 4) {
                meter = None;
            }
            if matches!(active, 2 | 3)
                || (change.is_some() && !matches!(change, Some(Change::Refresh)))
                || (active == 1 && change.is_some())
                || (active == 1 && sampled.elapsed() >= Duration::from_millis(500))
            {
                sampled = std::time::Instant::now();
                let direct = matches!(&change,Some(Change::Volume(id,_)|Change::Mute(id,_)) if id==PLAYER_VOLUME);
                let spotify_home = matches!(active, 1 | 3) && spotify.load(Ordering::Acquire);
                if direct || (spotify_home && matches!(change, None | Some(Change::Refresh))) {
                    let cached = player.slider.is_some();
                    let mut channel = player.read(&change);
                    if cached && channel.is_none() {
                        player.slider = None;
                        channel = player.read(&change);
                    }
                    if channel.is_none() {
                        player.slider = None;
                    }
                    pill.update_if(move |state, _| {
                        let desk = &mut state.desk;
                        if desk.devices.spotify_slider == channel {
                            return false;
                        }
                        desk.devices.spotify_slider = channel;
                        desk.page == Page::Home && state.open
                    });
                    continue;
                }
                let result = sessions(change);
                pill.update_if(move |state, _| {
                    let desk = &mut state.desk;
                    let error = result.is_err();
                    let channels = result.unwrap_or_default();
                    if desk.devices.channels == channels && desk.devices.audio_error == error {
                        return false;
                    }
                    if desk.page == Page::Mixer && desk.offset >= channels.len() {
                        desk.offset = 0;
                    }
                    desk.devices.channels = channels;
                    desk.devices.audio_error = error;
                    matches!(desk.page, Page::Mixer | Page::Home) && state.open
                });
            } else if matches!(active, 1 | 4) {
                let peak = unsafe {
                    if meter.is_none() {
                        meter = endpoint()
                            .and_then(|device| device.Activate(CLSCTX_ALL, None))
                            .ok();
                    }
                    meter.as_ref().and_then(|device| device.GetPeakValue().ok())
                };
                if peak.is_none() {
                    meter = None;
                }
                let value = (peak.unwrap_or_default().sqrt() * 22.).round() as u8;
                pill.update_if(move |state, _| {
                    let peaks = &mut state.desk.devices.peaks;
                    let compact = !state.open;
                    let visible = if compact { &peaks[7..] } else { &peaks[..] };
                    let min = if compact { 3 } else { 2 };
                    let max = if compact { 18 } else { 22 };
                    let changed = visible
                        .iter()
                        .any(|&level| level.clamp(min, max) != value.clamp(min, max));
                    peaks.rotate_left(1);
                    peaks[11] = value;
                    changed && (compact || state.desk.page == Page::Home)
                });
            }
        }
    });
}

pub fn camera(pill: OverlayHandle<Island>, flag: Arc<AtomicBool>) {
    if stream(&pill, &flag).is_err() && flag.load(Ordering::Acquire) {
        pill.update(move |state, _| {
            if flag.load(Ordering::Acquire) {
                state.desk.devices.stop();
                state.desk.devices.camera_error = true;
            }
        });
    }
}

fn stream(pill: &OverlayHandle<Island>, flag: &Arc<AtomicBool>) -> Result<()> {
    let _apartment = Apartment::open()?;
    if !flag.load(Ordering::Acquire) {
        return Ok(());
    }
    let capture = MediaCapture::new()?;
    let options = MediaCaptureInitializationSettings::new()?;
    options.SetStreamingCaptureMode(StreamingCaptureMode::Video)?;
    options.SetMemoryPreference(MediaCaptureMemoryPreference::Cpu)?;
    capture.InitializeWithSettingsAsync(&options)?.join()?;
    let source = capture
        .FrameSources()?
        .into_iter()
        .filter_map(|pair| pair.Value().ok())
        .find(|source| {
            source.Info().and_then(|info| info.SourceKind()).ok()
                == Some(MediaFrameSourceKind::Color)
        })
        .ok_or_else(windows::core::Error::empty)?;
    let reader = capture
        .CreateFrameReaderWithSubtypeAndSizeAsync(
            &source,
            &HSTRING::from("ARGB32"),
            BitmapSize {
                Width: 480,
                Height: 270,
            },
        )?
        .join()?;
    if reader.StartAsync()?.join()? != MediaFrameReaderStartStatus::Success {
        return Err(windows::core::Error::empty());
    }
    let mut misses = 0;
    while flag.load(Ordering::Acquire) {
        thread::sleep(Duration::from_millis(66));
        let Ok(frame) = reader.TryAcquireLatestFrame() else {
            misses += 1;
            if misses > 60 {
                return Err(windows::core::Error::empty());
            }
            continue;
        };
        misses = 0;
        let raw = frame.VideoMediaFrame()?.SoftwareBitmap()?;
        let bitmap = SoftwareBitmap::Convert(&raw, BitmapPixelFormat::Rgba8)?;
        let (width, height) = (bitmap.PixelWidth()? as u32, bitmap.PixelHeight()? as u32);
        let buffer = Buffer::Create(width * height * 4)?;
        bitmap.CopyToBuffer(&buffer)?;
        let mut data = vec![0u8; (width * height * 4) as usize];
        DataReader::FromBuffer(&buffer)?.ReadBytes(&mut data)?;
        frame.Close()?;
        let running = flag.clone();
        pill.update_if(move |state, _| {
            if !running.load(Ordering::Acquire) || state.desk.page != Page::Camera || !state.open {
                return false;
            }
            state.desk.devices.frame = state
                .desk
                .images
                .as_ref()
                .map(|cache| cache.rgba(width, height, data));
            true
        });
    }
    reader.StopAsync()?.join()?;
    reader.Close()?;
    capture.Close()
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "temporarily lowers real Spotify volume and restores it"]
    fn spotify_background_volume() {
        use super::*;
        let _apartment = Apartment::open().unwrap();
        let mut player = PlayerVolume::default();
        let original = player.read(&None).unwrap().level;
        assert!(original >= 10);
        let mut adjust = |target| {
            player.read(&Some(Change::Volume(PLAYER_VOLUME.into(), target)));
            (0..30).any(|_| {
                std::thread::sleep(Duration::from_millis(100));
                player.read(&None).is_some_and(|v| v.level == target)
            })
        };
        let changed = adjust(original - 10);
        let restored = adjust(original);
        assert!(restored, "restore Spotify to {original}%");
        assert!(changed);
    }

    #[test]
    fn prefers_active_player_and_rejects_other_sessions() {
        let channels = [("Spotify", false), ("Spotify", true), ("chrome", true)]
            .into_iter()
            .map(|(name, active)| super::Channel {
                id: format!("{name}-{active}"),
                name: name.into(),
                active,
                muted: false,
                level: 42,
            })
            .collect();
        let mut devices = super::Devices {
            channels,
            ..Default::default()
        };
        let mut track = crate::media::Track::default();
        assert!(devices.player(&track).is_none());
        track.player = crate::captions::Player::Spotify;
        assert!(devices.player(&track).is_none());
        devices.spotify_slider = Some(super::Channel {
            id: super::PLAYER_VOLUME.into(),
            name: "Spotify".into(),
            active: true,
            muted: false,
            level: 17,
        });
        assert_eq!(devices.player(&track).unwrap().level, 17);
        assert!(devices.channels.iter().all(|channel| channel.level == 42));
        track.player = crate::captions::Player::Browser;
        track.source = "chrome.exe".into();
        assert_eq!(devices.player(&track).unwrap().name, "chrome");
    }
    #[test]
    fn read_audio_sessions() {
        let _apartment = super::Apartment::open().unwrap();
        if super::endpoint().is_ok() {
            let rows = super::sessions(None).unwrap();
            assert!(
                rows.iter()
                    .all(|channel| !channel.id.is_empty() && (0..=100).contains(&channel.level))
            );
        }
    }
}
