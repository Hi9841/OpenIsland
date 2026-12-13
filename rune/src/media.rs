use std::time::Instant;
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::DataReader,
    core::Result,
};

#[derive(Default)]
pub struct Track {
    pub source: String,
    pub player: crate::captions::Player,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub duration: u64,
    position: u64,
    sampled: Option<Instant>,
}

impl Track {
    pub fn elapsed(&self) -> u64 {
        self.elapsed_ms() / 1000
    }
    pub fn elapsed_ms(&self) -> u64 {
        let elapsed = if self.playing {
            self.sampled.map_or(0, |at| at.elapsed().as_millis() as u64)
        } else {
            0
        };
        let position = self.position.saturating_add(elapsed);
        if self.duration == 0 {
            position
        } else {
            position.min(self.duration * 1000)
        }
    }
}

fn position_ms(
    timeline: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionTimelineProperties,
    playing: bool,
) -> Result<i64> {
    let mut position = timeline.Position()?.Duration.max(0) / 10_000;
    if playing && let Ok(at) = timeline.LastUpdatedTime() {
        let elapsed = chrono::Utc::now().timestamp_millis()
            - (at.UniversalTime / 10_000 - 11_644_473_600_000);
        if (0..=86_400_000).contains(&elapsed) {
            position += elapsed;
        }
    }
    Ok(position)
}

pub struct Media(Manager);
impl Media {
    pub fn connect() -> Result<Self> {
        Ok(Self(Manager::RequestAsync()?.join()?))
    }
    pub fn control(&self, index: usize) -> Result<bool> {
        let session = self.0.GetCurrentSession()?;
        match index {
            0 => session.TrySkipPreviousAsync()?,
            1 => session.TryTogglePlayPauseAsync()?,
            3 | 4 => {
                let timeline = session.GetTimelineProperties()?;
                let playing = session.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;
                let position = position_ms(&timeline, playing)?
                    .saturating_mul(10_000)
                    .saturating_add(if index == 3 {
                        -100_000_000
                    } else {
                        100_000_000
                    });
                session.TryChangePlaybackPositionAsync(
                    position.clamp(0, timeline.EndTime()?.Duration.max(0)),
                )?
            }
            _ => session.TrySkipNextAsync()?,
        }
        .join()
    }
    pub fn read(&self, previous: &(String, String)) -> Result<(Track, Option<Vec<u8>>)> {
        let session = self.0.GetCurrentSession()?;
        let meta = session.TryGetMediaPropertiesAsync()?.join()?;
        let title = meta.Title()?.to_string();
        let artist = meta.Artist()?.to_string();
        let playing = session.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;
        let timeline = session.GetTimelineProperties()?;
        let duration = timeline.EndTime()?.Duration.max(0) as u64 / 10_000_000;
        let position = position_ms(&timeline, playing)? as u64;
        let source = session
            .SourceAppUserModelId()?
            .to_string()
            .to_ascii_lowercase();
        let player = crate::captions::Player::identify(&source);
        let artwork = if title != previous.0 || artist != previous.1 {
            (|| {
                let stream = meta.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
                let size = stream.Size().ok()?;
                if !(1..=4_194_304).contains(&size) {
                    return None;
                }
                let reader =
                    DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
                if reader.LoadAsync(size as u32).ok()?.join().ok()? != size as u32 {
                    return None;
                }
                let mut bytes = vec![0; size as usize];
                reader.ReadBytes(&mut bytes).ok()?;
                Some(bytes)
            })()
        } else {
            None
        };
        Ok((
            Track {
                source,
                player,
                title,
                artist,
                playing,
                duration,
                position,
                sampled: Some(Instant::now()),
            },
            artwork,
        ))
    }
}

impl crate::desktop::Desktop {
    pub fn sync_enabled(&self) -> bool {
        self.settings.auto_lyrics
            || (self.settings.spotify_sync && self.track.player == crate::captions::Player::Spotify)
    }
    pub fn finish_lyrics(&mut self, id: u64, lines: Vec<(u64, String)>) {
        if id != self.track_id {
            return;
        }
        self.syncing = false;
        if self.sync_enabled() && !lines.is_empty() {
            self.caption = None;
            self.lyrics = lines;
        }
    }
    pub fn fetch_lyrics(&mut self) {
        if self.sync_enabled()
            && !self.syncing
            && self.service.is_some()
            && !self.verify
            && !self.track.title.is_empty()
            && !self.track.artist.is_empty()
            && self.lyrics.is_empty()
        {
            self.syncing = true;
            self.send(crate::platform::Command::OnlineLyrics(
                self.track_id,
                self.track.title.clone(),
                self.track.artist.clone(),
                self.track.duration,
            ));
        }
    }
}

fn lookup_names<'a>(title: &'a str, artist: &'a str) -> (&'a str, &'a str) {
    let artist = artist
        .trim()
        .trim_end_matches(" - Topic")
        .trim_end_matches("VEVO");
    let mut title = title.trim();
    if let Some((prefix, rest)) = title.split_once(" - ")
        && prefix.trim().eq_ignore_ascii_case(artist)
    {
        title = rest.trim();
    }
    for marker in [" (", " ["] {
        if let Some((name, suffix)) = title.rsplit_once(marker) {
            let lower = suffix.to_ascii_lowercase();
            if [
                "official",
                "lyrics",
                "lyric video",
                "music video",
                "audio)",
                "audio]",
            ]
            .iter()
            .any(|tag| lower.starts_with(tag))
            {
                title = name.trim();
            }
        }
    }
    (title, artist)
}

pub fn online_lyrics(title: &str, artist: &str, duration: u64) -> Option<Vec<(u64, String)>> {
    let (title, artist) = lookup_names(title, artist);
    if title.is_empty() || artist.is_empty() {
        return None;
    }
    let client: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(8)))
        .build()
        .into();
    let result: serde_json::Value = client
        .get("https://lrclib.net/api/search")
        .header(
            "User-Agent",
            concat!("OpenIsland/", env!("CARGO_PKG_VERSION"), " Windows"),
        )
        .query("track_name", title)
        .query("artist_name", artist)
        .call()
        .ok()?
        .body_mut()
        .read_json()
        .ok()?;
    select_lyrics(&result, title, artist, duration)
}

fn select_lyrics(
    result: &serde_json::Value,
    title: &str,
    artist: &str,
    duration: u64,
) -> Option<Vec<(u64, String)>> {
    let artist = artist.trim().to_lowercase();
    let mut candidates = result
        .as_array()?
        .iter()
        .filter(|record| {
            record["trackName"]
                .as_str()
                .is_some_and(|name| name.trim().eq_ignore_ascii_case(title.trim()))
                && record["artistName"]
                    .as_str()
                    .is_some_and(|name| name.trim().to_lowercase() == artist)
                && (duration == 0
                    || record["duration"]
                        .as_f64()
                        .is_some_and(|seconds| duration.abs_diff(seconds.round() as u64) <= 12))
        })
        .collect::<Vec<_>>();
    if duration != 0 {
        candidates.sort_by_key(|record| {
            record["duration"].as_f64().map_or(u64::MAX, |seconds| {
                duration.abs_diff(seconds.round() as u64)
            })
        });
    }
    candidates
        .into_iter()
        .filter_map(|record| record["syncedLyrics"].as_str())
        .map(parse_lyrics)
        .find(|lines| !lines.is_empty())
}

pub fn parse_lyrics(contents: &str) -> Vec<(u64, String)> {
    let mut lines = Vec::new();
    for line in contents.lines() {
        let Some((tags, text)) = line.trim_start_matches('\u{feff}').rsplit_once(']') else {
            continue;
        };
        for tag in tags.trim_start_matches('[').split("][") {
            let Some((min, sec)) = tag.split_once(':') else {
                continue;
            };
            let (Ok(min), Ok(sec)) = (min.parse::<u32>(), sec.parse::<f64>()) else {
                continue;
            };
            if (0.0..60.0).contains(&sec) {
                lines.push((
                    min as u64 * 60000 + (sec * 1000.).round() as u64,
                    text.trim().to_owned(),
                ));
            }
        }
    }
    lines.sort_by_key(|line| line.0);
    lines
}

#[cfg(test)]
mod tests {
    #[test]
    fn cleans_video_tags_but_preserves_song_names() {
        assert_eq!(
            super::lookup_names("Artist - Title [Official Music Video]", "Artist - Topic"),
            ("Title", "Artist")
        );
        assert_eq!(
            super::lookup_names("Song (Live)", "Band"),
            ("Song (Live)", "Band")
        );
    }
    #[test]
    fn spotify_lookup_starts_once_without_a_button_and_respects_opt_out() {
        let mut desk = crate::desktop::Desktop::new();
        let (send, receive) = std::sync::mpsc::channel();
        desk.service = Some(send);
        desk.verify = false;
        desk.track.player = crate::captions::Player::Spotify;
        desk.track.title = "Song".into();
        desk.track.artist = "Band".into();
        desk.fetch_lyrics();
        desk.fetch_lyrics();
        assert!(
            matches!(receive.try_recv(), Ok(crate::platform::Command::OnlineLyrics(_, title, artist, _)) if title == "Song" && artist == "Band")
        );
        assert!(receive.try_recv().is_err());
        desk.settings.spotify_sync = false;
        desk.finish_lyrics(desk.track_id, vec![(0, "ignore".into())]);
        desk.fetch_lyrics();
        assert!(desk.lyrics.is_empty() && receive.try_recv().is_err());
    }

    #[test]
    fn synced_track_replaces_frozen_caption_and_ignores_old_results() {
        let mut desk = crate::desktop::Desktop::new();
        desk.track_id = 3;
        desk.settings.spotify_sync = true;
        desk.track.player = crate::captions::Player::Spotify;
        desk.caption = Some(Default::default());
        desk.syncing = true;
        desk.finish_lyrics(2, vec![(0, "old".into())]);
        assert!(desk.syncing && desk.lyrics.is_empty());
        let data = serde_json::json!([
            {"trackName":"other","artistName":"Band","duration":203,"syncedLyrics":"[00:00]wrong"},
            {"trackName":"Demo","artistName":"Other","duration":203,"syncedLyrics":"[00:00]wrong artist"},
            {"trackName":"demo","artistName":"Band","duration":315,"syncedLyrics":"[00:00]wrong version"},
            {"trackName":"Demo","artistName":"Band","duration":204,"syncedLyrics":"[00:01]first\n[00:04]second"}]);
        desk.finish_lyrics(3, super::select_lyrics(&data, "demo", "band", 203).unwrap());
        assert_eq!(desk.lyrics[0].1, "first");
        assert!(!desk.syncing && desk.caption.is_none());
        for (position, expected) in [(1500, 1), (4200, 2), (0, 0), (2000, 1)] {
            desk.track.position = position;
            assert_eq!(
                desk.lyrics
                    .partition_point(|line| line.0 <= desk.track.elapsed_ms()),
                expected
            );
        }
    }

    #[test]
    fn timed_lines() {
        let lines = super::parse_lyrics("[ar:test]\n[00:04.1][00:02]repeat\n[00:01.25]first");
        assert_eq!(
            lines,
            vec![
                (1250, "first".into()),
                (2000, "repeat".into()),
                (4100, "repeat".into())
            ]
        );
    }
}
