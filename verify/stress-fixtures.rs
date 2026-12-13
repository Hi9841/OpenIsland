use super::*;

const VALUES: &[&str] = &[
    "Q3 Board Deck — FINAL (revised) v12 [approved by legal].pdf",
    "IMG_20250914_183022_HDR_portrait_edited_edited.HEIC",
    "Aleksandra Wiśniewska-Kowalczyk",
    "نور الهدى عبد الرحمن",
    "Đặng Thị Ngọc Hân 👩🏽‍💻",
    "<b>Draft</b> &amp; **bold**\nSecond line",
    "王秀英",
    "J",
    "https://example.com/workspaces/acme/projects/q3-launch/docs/9f8e7d6c5b4a?tab=comments&filter=unresolved",
    "bartholomew.fitzgerald@northwind-industries-holdings.example.com",
    "",
];

pub(super) fn apply(state: &mut Island, scene: &str) {
    let mode = std::env::var("OPENISLAND_STRESS").unwrap_or_default();
    let n = match mode.as_str() {
        "worst" => VALUES.len(),
        "empty" => 0,
        "one" => 1,
        "large" => 1284,
        _ => return,
    };
    let value = |i: usize| -> String {
        if mode == "one" {
            "J".into()
        } else if mode == "large" {
            format!("Archive item {:04}", i + 1)
        } else {
            VALUES[i % VALUES.len()].into()
        }
    };
    let desk = &mut state.desk;
    match scene {
        "copies" => desk.clips = (0..n).map(|i| desktop::Clip::Text(value(i))).collect(),
        "shelf" => {
            desk.files = (0..n).map(|i| value(i).into()).collect();
            if mode == "worst" {
                let cache = rune::ImageCache::new(std::sync::Arc::new(|| {}));
                for (slot, name, w, h) in [(0, "Portrait.png", 40, 160), (1, "Wide.mp4", 320, 40)] {
                    let rgba = [248, 56, 88, 255].repeat((w * h) as usize);
                    desk.files[slot] = name.into();
                    desk.previews.insert(name.into(), Some(cache.rgba(w, h, rgba)));
                }
            }
        }
        "tasks" => desk.tasks = (0..n).map(|i| (value(i), i % 2 == 0)).collect(),
        "events" => desk.events = (0..n).map(value).collect(),
        "notes" | "tools" | "search" => {
            let input = match scene {
                "notes" => desktop::NOTES,
                "tools" => desktop::SCRATCH,
                _ => desktop::SEARCH,
            };
            let content = match mode.as_str() {
                "large" if scene != "search" => (0..100).map(value).collect::<Vec<_>>().join("\n"),
                "worst" if scene != "search" => VALUES.join("\n"),
                "worst" => "Benachrichtigungseinstellungen".into(),
                "empty" => String::new(),
                "large" => "Archive".into(),
                _ => value(0),
            };
            desk.inputs[input] = rune::TextEdit::new(content);
            if scene == "search" {
                desk.apps = (0..n).map(|i| (value(i), format!("C:/Fixture/{i}.exe"))).collect();
            }
        }
        "host" | "working" => {
            desk.agents = (0..n).map(|i| agents::Agent {
                pid: i as u32 + 1,
                host_pid: i as u32 + 1,
                provider: value(i),
                host: value(i + 2),
                cpu: if mode == "worst" { 100 } else { 1 },
                processes: if mode == "worst" { 1284 } else { 1 },
                ..sample_agent()
            }).collect();
        }
        "mixing" => desk.devices.channels = (0..n).map(|i| devices::Channel {
            active: true,
            name: value(i),
            id: format!("fixture-{i}"),
            level: [0, 1, 100][i % 3],
            muted: i % 2 == 1,
        }).collect(),
        "playing" | "timed" | "sync" | "unmatched" => {
            desk.track.title = if n == 0 { String::new() } else { value(0) };
            desk.track.artist = if n <= 1 { String::new() } else { value(2) };
            desk.track.duration = if mode == "worst" { 1284 * 3600 } else { n as u64 };
            desk.caption = (n > 0).then(|| captions::Lines {
                previous: String::new(),
                current: value(5),
                next: value(3),
            });
            desk.lyrics = (0..n).map(|i| (i as u64 * 5000, value(i))).collect();
        }
        "alarms" => desk.alarms = (0..n).map(|i| 1_893_456_000 + i as i64 * 3600).collect(),
        "resources" => desk.system = match mode.as_str() {
            "empty" => [None; 3],
            "one" => [Some(1); 3],
            _ => [Some(0), Some(100), None],
        },
        "settings" | "layout" | "language" | "localized" if mode == "worst" => {
            desk.settings.locale = 4;
            desk.settings.shortcuts = [0; 6];
        }
        "camera" if mode == "worst" => desk.devices.camera_error = true,
        _ => {}
    }
}
