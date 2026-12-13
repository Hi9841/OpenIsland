use super::icons::{Icon, icon};
use super::*;
use crate::devices::{Change, Channel};

fn label(s: &Island, value: impl Into<String>) -> El {
    text(value).font(BODY).color(s.paint(WHITE)).truncate()
}

fn detail(s: &Island, value: impl Into<String>) -> El {
    text(value).font(MICRO).color(s.paint(MUTED)).truncate()
}

fn heading(s: &Island, title: &str) -> El {
    row()
        .h(30.)
        .items_center()
        .px(LABEL_INSET)
        .child(detail(s, s.tr(title)))
}

fn action(s: &Island, title: &str, width: f32, primary: bool) -> El {
    let caption = s.tr(title);
    button(title, caption)
        .size(width, 32.)
        .fill(s.paint(if primary { ACTION } else { TRACK }))
        .child(text(caption).font(LABEL).truncate().color(if primary {
            Color::WHITE
        } else {
            s.paint(WHITE)
        }))
}

fn segments(
    s: &Island,
    names: &[&str],
    active: usize,
    width: f32,
    select: fn(&mut Island, usize),
) -> El {
    let mut strip = row()
        .size(width, 34.)
        .radius(CONTROL)
        .padding(2.)
        .fill(s.paint(TRACK));
    let slot = (width - 4.) / names.len() as f32;
    for (index, name) in names.iter().enumerate() {
        let selected = active == index;
        strip = strip.child(
            button(*name, s.tr(name))
                .size(slot, 30.)
                .checked(selected)
                .radius(8.)
                .child(
                    el().size(slot - 2., 28.)
                        .radius(CONTROL - 3.)
                        .center()
                        .fill(if selected {
                            s.paint(WHITE)
                        } else {
                            Color::TRANSPARENT
                        })
                        .child(
                            text(s.tr(name))
                                .font(LABEL)
                                .truncate()
                                .color(s.paint(if selected { BASE } else { WHITE })),
                        ),
                )
                .on_press(move |s: &mut Island| select(s, index)),
        );
    }
    strip
}

fn inspect_name(control: El, key: String, name: &str) -> El {
    let value = name.to_owned();
    control
        .key(key)
        .role("button")
        .label(name)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .focus_ring(1.5, -1., color(RED))
        .hover(Color::WHITE.alpha(0.075))
        .press_scale(0.97)
        .on_press(move |s: &mut Island| s.detail_text = Some(value.clone()))
}

fn field(s: &Island, index: usize, placeholder: &str, width: f32) -> El {
    let edit = &s.desk.inputs[index];
    let frame = |control: El| {
        control
            .fill(s.paint(TRACK))
            .radius(CONTROL)
            .border(1., s.paint(if edit.focused { WHITE } else { LINE }))
    };
    let input = text_input(edit, BODY)
        .key(format!("input-{index}"))
        .label(s.tr(placeholder))
        .on_edit(move |s: &mut Island| &mut s.desk.inputs[index])
        .placeholder(s.tr(placeholder), s.paint(MUTED))
        .color(s.paint(WHITE))
        .caret(s.paint(WHITE), s.paint(RED).alpha(0.32))
        .w(width)
        .px(LABEL_INSET)
        .on_input_change(move |s: &mut Island, _| {
            s.desk.offset = 0;
            s.desk.selected = 0;
            if index == NOTES {
                s.desk.save_journal();
            }
        });
    if matches!(index, SCRATCH | NOTES) {
        let height = if index == SCRATCH { PAD_HEIGHT } else { 146. };
        let input =
            input
                .min_h(height - 2. * INNER)
                .wrap_anywhere()
                .on_submit(move |s: &mut Island, _| {
                    s.desk.inputs[index].insert("\n");
                    if index == NOTES {
                        s.desk.save_journal();
                    }
                });
        frame(col().size(width, height).py(INNER)).child(
            col()
                .key(format!("editor-{index}"))
                .size(width, height - 2. * INNER)
                .scroll(rune::ScrollSpec {
                    stick_bottom: false,
                })
                .child(input),
        )
    } else {
        frame(input.h(34.).py(7.).single_line())
    }
}

fn toggle(s: &Island, title: &str, enabled: bool, change: fn(&mut Island)) -> El {
    button(title, s.tr(title))
        .checked(enabled)
        .role("switch")
        .size(300., 32.)
        .child(
            row()
                .w(284.)
                .items_center()
                .justify_between()
                .child(label(s, s.tr(title)))
                .child(
                    el().size(34., 18.)
                        .radius(9.)
                        .fill(s.paint(if enabled { ACTION } else { LINE }))
                        .child(
                            el().absolute(if enabled { 19. } else { 3. }, 3.)
                                .size(12., 12.)
                                .radius(6.)
                                .fill(if enabled {
                                    Color::WHITE
                                } else {
                                    s.paint(MUTED)
                                })
                                .motion(SETTLE),
                        ),
                ),
        )
        .on_press(move |s: &mut Island| {
            change(s);
            s.desk.persist();
        })
}

fn updates(s: &Island) -> El {
    use crate::update::Status;
    let version = env!("CARGO_PKG_VERSION");
    let (title, description, cta) = match &s.desk.updates.status {
        Status::Local => (
            "Local build".into(),
            "This build has no release channel.".into(),
            None,
        ),
        Status::Checking(_) => (
            "Checking for updates…".into(),
            "Looking for a stable Windows release.".into(),
            None,
        ),
        Status::Current => (
            "You're up to date".into(),
            "No newer stable release was found.".into(),
            Some("Check again"),
        ),
        Status::Available(pkg) if !s.desk.verify && !crate::update::Updates::installed() => (
            format!("OpenIsland {} is available", pkg.version),
            "Download the portable ZIP in your browser. Quit OpenIsland before replacing files."
                .into(),
            Some("Download ZIP"),
        ),
        Status::Available(pkg) => (
            format!("OpenIsland {} is available", pkg.version),
            format!(
                "Windows x64  /  {:.1} MB  /  OpenIsland will close when setup starts.",
                pkg.size as f64 / 1_000_000.
            ),
            Some("Download update"),
        ),
        Status::Downloading(_) => (
            "Preparing the update…".into(),
            "Downloading and verifying the Windows installer.".into(),
            None,
        ),
        Status::Failed(msg) => (
            "Update unavailable".into(),
            msg.to_string(),
            Some("Try again"),
        ),
    };
    let mut actions = row().w_full().justify_between().child(
        action(
            s,
            if s.desk.updates.available() {
                "Later"
            } else {
                "Back"
            },
            UPDATE_ACTION,
            false,
        )
        .on_press(|s: &mut Island| s.show(Page::Settings)),
    );
    if let Some(name) = cta {
        actions = actions.child(
            action(s, name, WIDGET_WIDTH, true).on_press(|s: &mut Island| {
                if s.desk.verify {
                    s.desk.notify("Preview only");
                } else {
                    s.desk.updates.start();
                }
            }),
        );
    }
    card(s, CONTENT)
        .child(
            row()
                .items_center()
                .gap(INNER)
                .padding(INNER)
                .child(mark())
                .child(detail(s, format!("OPENISLAND  /  {version}"))),
        )
        .child(
            col()
                .gap(INNER)
                .px(LABEL_INSET)
                .child(label(s, title).font(TITLE))
                .child(label(s, description).color(s.paint(MUTED))),
        )
        .child(actions)
}

fn settings(s: &Island) -> El {
    let prefs = &s.desk.settings;
    let look = card(s, 312.)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(heading(s, "APPEARANCE").h(22.))
                .child(
                    action(s, "Customize", 110., false)
                        .h(22.)
                        .on_press(|s: &mut Island| s.show(Page::Layout)),
                ),
        )
        .child(segments(
            s,
            &["Dark", "Light"],
            prefs.light as usize,
            300.,
            |s, index| {
                s.desk.settings.light = index == 1;
                s.desk.persist();
            },
        ))
        .child(heading(s, "MOTION").h(22.))
        .child(
            segments(
                s,
                &["Full", "Balanced", "Minimal", "Still"],
                prefs.motion,
                300.,
                |s, index| {
                    s.desk.settings.motion = index;
                    s.desk.persist();
                },
            )
            .key("motion"),
        )
        .child(toggle(s, "Open on hover", prefs.hover, |s| {
            s.toggle_hover()
        }))
        .child(toggle(
            s,
            "Hide in full screen",
            prefs.hide_fullscreen,
            |s| s.desk.settings.hide_fullscreen ^= true,
        ));
    let mut controls = card(s, 312.).child(
        row()
            .w_full()
            .items_center()
            .justify_between()
            .child(heading(s, "KEYBOARD SHORTCUTS").h(SHORTCUT_HEADER))
            .child(
                action(
                    s,
                    if s.desk.updates.available() {
                        "Update ready"
                    } else {
                        "Updates"
                    },
                    UPDATE_ACTION,
                    s.desk.updates.available(),
                )
                .h(SHORTCUT_ROW)
                .on_press(|s: &mut Island| s.show(Page::Updates)),
            ),
    );
    for (index, name) in [
        "Toggle island",
        "Find apps",
        "Play or pause",
        "Start focus",
        "Previous",
        "Next",
    ]
    .iter()
    .enumerate()
    {
        let key = platform::binding_label(&s.desk, index);
        controls = controls.child(
            button(*name, s.tr(name))
                .size(300., 22.)
                .child(
                    row()
                        .w(284.)
                        .items_center()
                        .justify_between()
                        .child(label(s, s.tr(name)).max_w(145.))
                        .child(
                            row()
                                .h(20.)
                                .radius(7.)
                                .px(8.)
                                .gap(6.)
                                .items_center()
                                .fill(s.paint(TRACK))
                                .child(
                                    text(if s.desk.unavailable[index] {
                                        s.tr("Unavailable")
                                    } else {
                                        s.tr(&key)
                                    })
                                    .font(MICRO)
                                    .color(s.paint(
                                        if s.desk.unavailable[index] {
                                            RED
                                        } else {
                                            MUTED
                                        },
                                    )),
                                )
                                .child(detail(s, "›")),
                        ),
                )
                .on_press(move |s: &mut Island| {
                    let start = (s.desk.recording != Some(index)).then_some(index);
                    platform::record(&mut s.desk, start);
                }),
        );
    }
    controls = controls.child(
        row()
            .gap(6.)
            .child(
                action(s, "Restore defaults", 147., false).on_press(|s: &mut Island| {
                    s.desk.settings = Settings {
                        clipboard_history: s.desk.clipboard,
                        ..Settings::default()
                    };
                    platform::record(&mut s.desk, None);
                    platform::register(&mut s.desk);
                    s.desk.persist();
                }),
            )
            .child(
                action(s, "Quit OpenIsland", 147., false).on_press(|s: &mut Island| {
                    if let Some(app) = &s.app {
                        app.quit()
                    }
                }),
            ),
    );
    row().gap(8.).child(look).child(controls)
}

pub(super) fn timer_extras(s: &Island) -> El {
    let count = s.desk.alarms.len();
    let mut extra = row().gap(6.);
    if s.clock.minutes.is_some() {
        extra = extra
            .child(
                field(s, MINUTES, "Minutes", 94.)
                    .disabled(s.clock.running())
                    .on_submit(|s: &mut Island, _| s.custom_time()),
            )
            .child(
                action(s, "Set", 62., false)
                    .disabled(s.clock.running())
                    .on_press(Island::custom_time),
            );
    }
    extra.child(
        action(s, &format!("{} ({count})", s.tr("Alarms")), 110., false)
            .key("alarms")
            .on_press(|s: &mut Island| s.show(Page::Alarms)),
    )
}

fn alarms(s: &Island) -> El {
    let desk = &s.desk;
    let mut list = card(s, CONTENT).child(
        row()
            .w_full()
            .justify_between()
            .items_center()
            .child(heading(s, "ALARMS"))
            .child(pages(s, desk.alarms.len(), 3)),
    );
    if desk.alarms.is_empty() {
        list = list.child(empty(s, "No alarms", "Enter a time in 24-hour format."));
    }
    for (slot, stamp) in desk.alarms.iter().enumerate().skip(desk.offset).take(3) {
        let Some(date) = chrono::DateTime::from_timestamp(*stamp, 0) else {
            continue;
        };
        list = list.child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    label(
                        s,
                        date.with_timezone(&Local)
                            .format("%a %d %b    %H:%M")
                            .to_string(),
                    )
                    .ml(8.),
                )
                .child(
                    action(s, "Cancel", 88., false)
                        .key(format!("cancel-{slot}"))
                        .on_press(move |s: &mut Island| s.desk.remove_alarm(slot)),
                ),
        );
    }
    list.child(
        row()
            .gap(6.)
            .child(
                field(s, ALARM, "HH:MM", 304.).on_submit(|s: &mut Island, _| s.desk.toggle_alarm()),
            )
            .child(
                action(s, "Set alarm", 152., true).on_press(|s: &mut Island| s.desk.toggle_alarm()),
            )
            .child(action(s, "Timer", 152., false).on_press(|s: &mut Island| s.show(Page::Timer))),
    )
}

fn timer(s: &Island) -> El {
    let mut mode = card(s, 144.).child(heading(s, "MODE"));
    for (index, name) in ["Focus", "Stopwatch"].into_iter().enumerate() {
        let selected = s.clock.minutes.is_none() == (index == 1);
        mode = mode.child(
            button(name, name)
                .size(132., 30.)
                .checked(selected)
                .fill(s.paint(if selected { WHITE } else { TRACK }))
                .child(text(s.tr(name)).font(LABEL).color(s.paint(if selected {
                    BASE
                } else {
                    WHITE
                })))
                .on_press(move |s: &mut Island| {
                    if !selected {
                        if s.clock.running() {
                            s.desk.notify("Pause before switching modes");
                        } else {
                            std::mem::swap(&mut s.clock, &mut s.other_clock);
                            s.desk.settings.stopwatch = s.clock.minutes.is_none();
                            s.desk.persist();
                        }
                    }
                }),
        );
    }
    mode = mode
        .child(field(s, ALARM, "HH:MM", 132.).on_submit(|s: &mut Island, _| s.desk.toggle_alarm()))
        .child(
            action(s, "Set alarm", 132., false).on_press(|s: &mut Island| s.desk.toggle_alarm()),
        );
    row()
        .gap(8.)
        .child(readout(s))
        .child(options(s))
        .child(mode)
}

fn meter(s: &Island, width: f32, level: i32, muted: bool) -> El {
    el().size(width, 5.).radius(2.5).fill(s.paint(LINE)).child(
        el().size(width * (level.clamp(0, 100) as f32 / 100.), 5.)
            .radius(2.5)
            .fill(s.paint(if muted { MUTED } else { RED })),
    )
}
fn volume(s: &Island, channel: &Channel, key: String, width: f32) -> El {
    let id = channel.id.clone();
    button(key, "Adjust volume")
        .size(width, 32.)
        .press_scale(1.)
        .child(meter(s, width - 12., channel.level, channel.muted))
        .on_drag(move |state: &mut Island, drag, _| {
            if drag.cancelled() {
                return;
            }
            let level = (((drag.x - 6.) / (drag.w - 12.)).clamp(0., 1.) * 100.).round() as i32;
            let devices = &mut state.desk.devices;
            if let Some(current) = devices
                .channels
                .iter_mut()
                .chain(devices.spotify_slider.iter_mut())
                .find(|item| item.id == id)
                && current.level != level
            {
                current.level = level;
                state.desk.devices.send(Change::Volume(id.clone(), level));
            }
        })
}
fn playback_volume(s: &Island) -> El {
    let desk = &s.desk;
    let Some(channel) = desk.devices.player(&desk.track) else {
        return el().size(324., 32.).center().child(detail(
            s,
            if desk.track.title.is_empty() {
                ""
            } else {
                "Player volume unavailable"
            },
        ));
    };
    let target = channel.id.clone();
    let muted = channel.muted;
    row()
        .items_center()
        .gap(6.)
        .child(
            button("player-mute", s.tr(if muted { "Unmute" } else { "Mute" }))
                .size(32., 32.)
                .fill(s.paint(TRACK))
                .child(icon(
                    if muted { Icon::Mute } else { Icon::Volume },
                    s.paint(if muted { RED } else { WHITE }),
                ))
                .on_press(move |state: &mut Island| {
                    state
                        .desk
                        .devices
                        .send(Change::Mute(target.clone(), !muted))
                }),
        )
        .child(volume(s, channel, "player-volume".into(), 234.))
        .child(detail(s, format!("{}%", channel.level)).w(46.))
}
fn resources(s: &Island) -> El {
    let mut rows = col().gap(6.).px(8.);
    for ((name, symbol), usage) in [("CPU", Icon::Cpu), ("GPU", Icon::Gpu), ("RAM", Icon::Ram)]
        .into_iter()
        .zip(s.desk.system)
    {
        rows = rows.child(
            row()
                .h(28.)
                .items_center()
                .gap(8.)
                .child(icon(symbol, s.paint(WHITE)))
                .child(label(s, name).w(36.))
                .child(meter(s, 140., usage.unwrap_or_default() as i32, false))
                .child(
                    detail(
                        s,
                        usage.map_or_else(|| "--".into(), |value| format!("{value}%")),
                    )
                    .w(42.),
                ),
        );
    }
    rows
}
fn display_time(state: &Island) -> chrono::NaiveDateTime {
    if state.desk.verify {
        chrono::NaiveDate::from_ymd_opt(2026, 1, 15)
            .unwrap()
            .and_hms_opt(12, 34, 56)
            .unwrap()
    } else {
        // Use the same second that triggered the redraw, even across a frame boundary.
        chrono::DateTime::from_timestamp(state.desk.last_second, 0)
            .filter(|_| state.desk.last_second != 0)
            .map_or_else(Local::now, |stamp| stamp.with_timezone(&Local))
            .naive_local()
    }
}

fn clock_face(s: &Island, now: chrono::NaiveDateTime) -> El {
    use chrono::Timelike;
    let mut ticks = row()
        .w(WIDGET_WIDTH)
        .justify_between()
        .items_center()
        .motion(Spring::NONE);
    for second in 0..60 {
        let active = second <= now.second();
        ticks = ticks.child(
            el().size(INNER / 3., if second % 5 == 0 { INSET } else { INNER })
                .radius(INNER / 6.)
                .fill(s.paint(if active { RED } else { LINE })),
        );
    }
    col()
        .px(LABEL_INSET)
        .gap(LABEL_INSET)
        .child(
            text(now.format("%H:%M:%S").to_string())
                .motion(Spring::NONE)
                .font(CLOCK_FACE)
                .color(s.paint(WHITE)),
        )
        .child(ticks)
        .child(detail(s, now.format("%A, %B %e").to_string()))
}

fn week(s: &Island, now: chrono::NaiveDateTime) -> El {
    use chrono::Datelike;
    let monday = now.date() - chrono::Duration::days(now.weekday().num_days_from_monday().into());
    let mut days = row().w(WIDGET_WIDTH).justify_between();
    for offset in 0..7 {
        let day = monday + chrono::Duration::days(offset);
        let today = day == now.date();
        days = days.child(
            col()
                .items_center()
                .gap(INNER)
                .child(detail(s, day.format("%a").to_string()))
                .child(
                    el().size(WEEK_CELL, WEEK_CELL)
                        .radius(WEEK_CELL / 2.)
                        .center()
                        .fill(if today {
                            s.paint(ACTION)
                        } else {
                            Color::TRANSPARENT
                        })
                        .child(text(day.day().to_string()).font(BODY).color(if today {
                            Color::WHITE
                        } else if day.month() != now.month() {
                            s.paint(MUTED)
                        } else {
                            s.paint(WHITE)
                        })),
                ),
        );
    }
    col()
        .px(LABEL_INSET)
        .gap(INSET)
        .child(
            text(now.format("%B %Y").to_string())
                .font(MONTH)
                .color(s.paint(WHITE)),
        )
        .child(days)
}

fn media_time(seconds: u64) -> String {
    if seconds < 3600 {
        return digits(seconds);
    }
    format!(
        "{}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn home(s: &Island) -> El {
    let desk = &s.desk;
    let track = &desk.track;
    let art = if let Some(image) = &desk.artwork {
        el().size(66., 66.)
            .clip_rounded(CONTROL)
            .pixels(image.pixels())
    } else {
        el().size(66., 66.)
            .radius(CONTROL)
            .center()
            .fill(s.paint(TRACK))
            .child(mark())
    };
    let mut controls = row().gap(6.);
    for (index, name, width) in [
        (0, "Previous", 72.),
        (3, "-10s", 44.),
        (1, if track.playing { "Pause" } else { "Play" }, 76.),
        (4, "+10s", 44.),
        (2, "Next", 64.),
    ] {
        let control = action(s, name, width, index == 1);
        controls = controls.child(
            if track.title.is_empty() || (index >= 3 && track.duration == 0) {
                control.disabled(true).opacity(0.48).cursor(Cursor::Default)
            } else {
                control.on_press(move |s: &mut Island| s.desk.send(Command::Playback(index)))
            },
        );
    }
    let elapsed = track.elapsed();
    let fraction = elapsed as f32 / track.duration.max(1) as f32;
    let levels = if track.playing && desk.settings.motion < 2 && !desk.reduced.get() {
        waveform(s, false)
    } else {
        el().h(24.)
    };
    let playback = card(s, 336.)
        .child(
            row()
                .h(28.)
                .px(8.)
                .items_center()
                .justify_between()
                .child(detail(s, s.tr("PLAYBACK")))
                .child(levels)
                .child(
                    detail(
                        s,
                        format!("{} / {}", media_time(elapsed), media_time(track.duration)),
                    )
                    .motion(Spring::NONE)
                    .instant_changes(),
                ),
        )
        .child(
            row().px(8.).gap(12.).items_center().child(art).child(
                col()
                    .w(230.)
                    .gap(4.)
                    .child(if track.title.is_empty() {
                        label(s, s.tr("No media playing")).font(TITLE).w(230.)
                    } else {
                        inspect_name(
                            label(s, &track.title).font(TITLE).w(230.),
                            "track-title".into(),
                            &track.title,
                        )
                    })
                    .child(
                        detail(
                            s,
                            if track.title.is_empty() {
                                s.tr("Start music in another app")
                            } else {
                                &track.artist
                            },
                        )
                        .w(230.),
                    ),
            ),
        )
        .child(if track.duration > 0 {
            row().px(8.).child(
                el().size(308., 3.)
                    .radius(1.5)
                    .fill(s.paint(LINE))
                    .motion(Spring::NONE)
                    .instant_changes()
                    .child(
                        el().size(308. * fraction.min(1.), 3.)
                            .radius(1.5)
                            .fill(s.paint(RED)),
                    ),
            )
        } else {
            el().h(3.)
        })
        .child(playback_volume(s))
        .child(controls);
    let index = desk.settings.widget;
    let names = ["Lyrics", "Clock", "Calendar", "System", "Focus"];
    let now = display_time(s);
    let timestamp = track.elapsed_ms();
    let lyric = desk.lyrics.partition_point(|line| line.0 <= timestamp);
    let unavailable = desk.spotify_pane == crate::captions::SpotifyPane::Unavailable;
    let missing = "We couldn't find lyrics for this one";
    let value = match index {
        0 if unavailable => s.tr(missing).to_owned(),
        0 if let Some(line) = &desk.caption => line.current.clone(),
        0 if lyric == 0 && !desk.lyrics.is_empty() => s.tr("Waiting for lyrics").to_owned(),
        0 => desk
            .lyrics
            .get(lyric.saturating_sub(1))
            .map(|line| line.1.clone())
            .unwrap_or_else(|| {
                s.tr(match track.player {
                    _ if track.title.is_empty() => "Play a song to see lyrics",
                    _ if desk.syncing => "Finding timed lyrics...",
                    crate::captions::Player::Spotify if desk.sync_enabled() => missing,
                    _ if desk.sync_enabled() => "No timed lyrics found",
                    crate::captions::Player::Browser => "Turn on YouTube captions",
                    _ => "Automatic lyrics are off",
                })
                .into()
            }),
        1..=3 => String::new(),
        _ => digits(s.clock.seconds(s.now)),
    };
    let mut header = heading(s, names[index].to_uppercase().as_str());
    if index == 0 {
        let source = if unavailable || desk.caption.is_some() {
            track.player.label()
        } else if !desk.lyrics.is_empty() {
            "LRCLIB"
        } else {
            ""
        };
        header = row()
            .h(28.)
            .px(8.)
            .items_center()
            .gap(8.)
            .child(icon(Icon::Lyrics, s.paint(RED)))
            .child(detail(s, s.tr("LYRICS")).grow(1.))
            .child(detail(s, source));
    }
    if matches!(index, 1 | 2) {
        header = row()
            .px(LABEL_INSET)
            .h(OUTER)
            .items_center()
            .justify_between()
            .child(detail(
                s,
                s.tr(if index == 1 { "CLOCK" } else { "CALENDAR" }),
            ))
            .child(detail(
                s,
                if index == 1 {
                    "LOCAL TIME".into()
                } else {
                    now.format("WEEK %V").to_string()
                },
            ));
    }
    let body = if index == 1 {
        clock_face(s, now)
    } else if index == 2 {
        week(s, now)
    } else if index == 3 {
        resources(s)
    } else if index == 0 {
        let (previous, next) = if unavailable {
            ("", "")
        } else if let Some(lines) = &desk.caption {
            (lines.previous.as_str(), lines.next.as_str())
        } else {
            let at = |pos: usize| desk.lyrics.get(pos).map_or("", |line| line.1.as_str());
            (if lyric >= 2 { at(lyric - 2) } else { "" }, at(lyric))
        };
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        (desk.track_id, &value).hash(&mut hash);
        let no_match = value == s.tr(missing);
        let lines = col()
            .key(format!("line-{}", hash.finish()))
            .px(LABEL_INSET)
            .gap(4.)
            .child(detail(s, previous).w(260.))
            .child(
                text(value)
                    .w(260.)
                    .wrap()
                    .max_lines(if no_match { 3 } else { 2 })
                    .font(if no_match {
                        TITLE
                    } else {
                        TextStyle::new(16., 590.)
                    })
                    .color(s.paint(WHITE)),
            )
            .child(detail(s, next).w(260.));
        if desk.settings.motion >= 2 || desk.reduced.get() {
            lines
        } else {
            let fade = Transition::opacity();
            let effect = if desk.settings.motion == 0 {
                fade.combined(Transition::offset(0., 5.))
            } else {
                fade
            };
            lines.transition(effect.springs(rune::SpringPair::new(SETTLE, FAST)))
        }
    } else if index == 4 {
        let status = s.clock.status(s.now);
        let name = match status {
            "RUNNING" => "Pause",
            "PAUSED" => "Resume",
            _ => "Start",
        };
        let seconds = s.clock.seconds(s.now);
        let duration = u64::from(s.clock.minutes.unwrap_or(0)) * 60;
        header = row()
            .items_center()
            .justify_between()
            .px(LABEL_INSET)
            .child(detail(
                s,
                s.tr(if duration == 0 { "STOPWATCH" } else { "FOCUS" }),
            ))
            .child(detail(s, s.tr(status)));
        let mut panel = col()
            .gap(INSET)
            .px(LABEL_INSET)
            .child(matrix(s, &value, 4.));
        if let Some(progress) = (100 * duration.saturating_sub(seconds)).checked_div(duration) {
            panel = panel.child(meter(s, 260., progress as i32, false));
        }
        panel.child(
            row()
                .gap(INNER)
                .child(
                    action(s, name, 114., true)
                        .key("focus-toggle")
                        .on_press_tx(Island::toggle),
                )
                .child(
                    action(s, "Reset", 66., false)
                        .key("focus-reset")
                        .on_press(|s: &mut Island| s.clock.reset()),
                )
                .child(
                    action(s, "Timer", 68., false)
                        .key("focus-edit")
                        .on_press(|s: &mut Island| s.show(Page::Timer)),
                ),
        )
    } else {
        col().px(8.).child(
            text(value)
                .w(260.)
                .wrap()
                .max_lines(3)
                .font(TITLE)
                .color(s.paint(WHITE)),
        )
    };
    let widget = card(s, 288.).child(header).child(body);
    let mut choices = row().gap(4.);
    let visible = desk.settings.visible.iter().filter(|&&on| on).count() as f32;
    let base = (280. - if desk.settings.visible[2] { 10. } else { 0. }) / visible - 4.;
    for slot in desk
        .settings
        .order
        .into_iter()
        .filter(|&slot| desk.settings.visible[slot])
    {
        let name = &names[slot];
        let width = base + if slot == 2 { 10. } else { 0. };
        choices = choices.child(
            button(*name, name)
                .size(width, 32.)
                .checked(index == slot)
                .fill(s.paint(if index == slot { WHITE } else { TRACK }))
                .child(
                    text(s.tr(name))
                        .max_w(width - 6.)
                        .truncate()
                        .font(TextStyle::new(11., 540.))
                        .color(s.paint(if index == slot { BASE } else { WHITE })),
                )
                .on_press(move |s: &mut Island| {
                    s.desk.settings.widget = slot;
                    s.desk.persist();
                }),
        );
    }
    row().gap(8.).child(playback).child(widget.child(choices))
}

fn pages(s: &Island, count: usize, per_page: usize) -> El {
    if count <= per_page {
        return el().size(0., 0.);
    }
    let start = s.desk.offset;
    row()
        .gap(4.)
        .items_center()
        .child(
            action(s, "Back", 52., false)
                .opacity(if start == 0 { 0.45 } else { 1. })
                .disabled(start == 0)
                .on_press(move |s: &mut Island| s.desk.offset = start.saturating_sub(per_page)),
        )
        .child(
            action(s, "More", 52., false)
                .opacity(if start + per_page >= count { 0.45 } else { 1. })
                .disabled(start + per_page >= count)
                .on_press(move |s: &mut Island| {
                    if start + per_page < count {
                        s.desk.offset = start + per_page;
                    }
                }),
        )
}

fn empty(s: &Island, title: &str, hint: &str) -> El {
    col()
        .grow(1.)
        .center()
        .gap(6.)
        .child(label(s, s.tr(title)).font(TITLE))
        .child(detail(s, s.tr(hint)))
}

fn layout(s: &Island) -> El {
    let prefs = &s.desk.settings;
    let mut widgets = card(s, 312.).child(heading(s, "DRAG TO REORDER").h(20.));
    for (slot, widget) in prefs.order.into_iter().enumerate() {
        let name = ["Lyrics", "Clock", "Calendar", "System", "Focus"][widget];
        let enabled = prefs.visible[widget];
        let target = s.desk.dragging == Some(slot);
        widgets = widgets.child(
            row()
                .gap(6.)
                .items_center()
                .child(
                    button(format!("move-{widget}"), &format!("Move {name}"))
                        .size(196., 30.)
                        .fill(s.paint(if target { ACTION } else { TRACK }))
                        .child(
                            row()
                                .w(174.)
                                .gap(10.)
                                .child(detail(s, ":::"))
                                .child(label(s, s.tr(name))),
                        )
                        .on_drag(move |s: &mut Island, drag, _| {
                            let to =
                                (slot as i32 + (drag.dy / 33.).round() as i32).clamp(0, 4) as usize;
                            if matches!(drag.phase, rune::Phase::Up) {
                                s.desk.dragging = None;
                                if !drag.cancelled() && slot != to {
                                    let order = &mut s.desk.settings.order;
                                    if slot < to {
                                        order[slot..=to].rotate_left(1);
                                    } else {
                                        order[to..=slot].rotate_right(1);
                                    }
                                    s.desk.persist();
                                }
                            } else {
                                s.desk.dragging = Some(to);
                            }
                        })
                        .on_key(move |s: &mut Island, event, tx| {
                            let to = match event.key {
                                Key::Up => slot.saturating_sub(1),
                                Key::Down => (slot + 1).min(4),
                                _ => return false,
                            };
                            s.desk.settings.order.swap(slot, to);
                            tx.instant();
                            s.desk.persist();
                            true
                        }),
                )
                .child(
                    action(s, if enabled { "Hide" } else { "Show" }, 98., false)
                        .h(30.)
                        .key(format!("visible-{widget}"))
                        .on_press(move |s: &mut Island| {
                            let settings = &mut s.desk.settings;
                            if enabled && settings.visible.iter().filter(|&&on| on).count() == 1 {
                                s.desk.notify("Keep one widget visible");
                                return;
                            }
                            settings.visible[widget] = !enabled;
                            if !settings.visible[settings.widget] {
                                settings.widget = settings
                                    .order
                                    .into_iter()
                                    .find(|&id| settings.visible[id])
                                    .unwrap_or(0);
                            }
                            s.desk.persist();
                        }),
                ),
        );
    }
    let options = card(s, 312.)
        .child(heading(s, "PREFERENCES"))
        .child(
            action(
                s,
                &format!(
                    "{}: {}",
                    s.tr("Language"),
                    crate::locale::NAMES[prefs.locale]
                ),
                300.,
                false,
            )
            .key("locale")
            .on_press(|s: &mut Island| s.show(Page::Language)),
        )
        .child(toggle(s, "Agent companions", prefs.companions, |s| {
            s.desk.settings.companions ^= true
        }))
        .child(toggle(
            s,
            "Auto lyrics via LRCLIB",
            prefs.auto_lyrics || prefs.spotify_sync,
            |s| {
                let desk = &mut s.desk;
                desk.settings.auto_lyrics =
                    !(desk.settings.auto_lyrics || desk.settings.spotify_sync);
                desk.settings.spotify_sync = false;
                if desk.settings.auto_lyrics {
                    desk.fetch_lyrics();
                } else {
                    desk.lyrics.clear();
                    desk.syncing = false;
                }
            },
        ))
        .child(
            action(s, "Settings", 300., false)
                .key("back-to-settings")
                .on_press(|s: &mut Island| s.show(Page::Settings)),
        );
    row().gap(8.).child(widgets).child(options)
}

fn language(s: &Island) -> El {
    let mut panel = card(s, CONTENT).child(heading(s, "LANGUAGE").h(22.));
    for start in (0..17).step_by(4) {
        let mut line = row().gap(4.);
        for index in start..(start + 4).min(17) {
            line = line.child(
                action(
                    s,
                    crate::locale::NAMES[index],
                    152.,
                    s.desk.settings.locale == index,
                )
                .h(29.)
                .on_press(move |s: &mut Island| {
                    s.desk.settings.locale = index;
                    s.desk.persist();
                    s.show(Page::Layout);
                }),
            );
        }
        panel = panel.child(line);
    }
    panel
}

fn widgets(s: &Island) -> El {
    let desk = &s.desk;
    let tab = desk.settings.widget_tab;
    let tasks = tab == 0;
    let index = if tasks { TASK } else { EVENT };
    let count = if tasks {
        desk.tasks.len()
    } else {
        desk.events.len()
    };
    let top = row()
        .w_full()
        .justify_between()
        .items_center()
        .child(segments(
            s,
            &["Tasks", "Events", "Notes"],
            tab,
            282.,
            |s, index| {
                s.desk.blur();
                s.desk.settings.widget_tab = index;
                s.desk.persist();
                if let Some((field, _)) = s.desk.edit.take() {
                    s.desk.inputs[field].replace_text("");
                }
                s.desk.offset = 0;
            },
        ))
        .child(detail(s, display_time(s).format("%a, %b %e").to_string()).mr(8.));
    let mut panel = card(s, CONTENT).child(top);
    if tab == 2 {
        return panel.child(field(s, NOTES, "Notes", 620.));
    }
    let mut list = col().h(108.).gap(3.);
    if count == 0 {
        list = list.child(empty(
            s,
            if tasks { "No tasks" } else { "No events" },
            "Add an item below. Saved on this PC.",
        ));
    }
    for slot in desk.offset..(desk.offset + 3).min(count) {
        let mut line = row().gap(6.);
        if tasks {
            let (name, done) = &desk.tasks[slot];
            line = line.child(
                button(format!("task-{slot}"), name)
                    .size(466., 34.)
                    .checked(*done)
                    .child(
                        row()
                            .w(450.)
                            .items_center()
                            .gap(10.)
                            .child(
                                el().size(14., 14.)
                                    .radius(7.)
                                    .border(1., s.paint(MUTED))
                                    .fill(if *done {
                                        s.paint(RED)
                                    } else {
                                        Color::TRANSPARENT
                                    }),
                            )
                            .child(
                                label(s, name)
                                    .w(422.)
                                    .opacity(if *done { 0.55 } else { 1. }),
                            ),
                    )
                    .on_press(move |s: &mut Island| {
                        if let Some(task) = s.desk.tasks.get_mut(slot) {
                            task.1 ^= true;
                            s.desk.save_journal();
                        }
                    }),
            );
        } else {
            line = line.child(label(s, &desk.events[slot]).w(458.).ml(8.));
        }
        list = list.child(
            line.items_center()
                .child(
                    action(
                        s,
                        if desk.edit == Some((index, slot)) {
                            "Cancel"
                        } else {
                            "Edit"
                        },
                        66.,
                        false,
                    )
                    .key(format!("edit-{slot}"))
                    .on_press(move |s: &mut Island| {
                        let desk = &mut s.desk;
                        if desk.edit == Some((index, slot)) {
                            desk.edit = None;
                            desk.inputs[index].replace_text("");
                        } else {
                            let value = if tasks {
                                desk.tasks[slot].0.clone()
                            } else {
                                desk.events[slot].clone()
                            };
                            desk.edit = Some((index, slot));
                            desk.inputs[index].replace_text(value);
                        }
                    }),
                )
                .child(
                    action(s, "Remove", 76., false)
                        .key(format!("remove-{slot}"))
                        .on_press(move |s: &mut Island| {
                            if tasks {
                                s.desk.tasks.remove(slot);
                            } else {
                                s.desk.events.remove(slot);
                            }
                            if count == s.desk.offset + 1 {
                                s.desk.offset = s.desk.offset.saturating_sub(3);
                            }
                            if let Some((field, edited)) = s.desk.edit
                                && field == index
                            {
                                if edited == slot {
                                    s.desk.edit = None;
                                    s.desk.inputs[index].replace_text("");
                                } else if edited > slot {
                                    s.desk.edit = Some((field, edited - 1));
                                }
                            }
                            s.desk.save_journal();
                        }),
                ),
        );
    }
    panel = panel.child(list).child(
        row()
            .gap(6.)
            .items_center()
            .child(
                field(
                    s,
                    index,
                    if tasks { "New task" } else { "Event and time" },
                    426.,
                )
                .on_submit(move |s: &mut Island, _| s.desk.add_entry(index)),
            )
            .child(
                action(
                    s,
                    if desk.edit.is_some_and(|(field, _)| field == index) {
                        "Save"
                    } else {
                        "Add"
                    },
                    70.,
                    true,
                )
                .on_press(move |s: &mut Island| s.desk.add_entry(index)),
            )
            .child(pages(s, count, 3)),
    );
    panel
}

fn grouped_count(count: usize, locale: usize) -> String {
    let separator = match locale {
        1 | 3 | 6 | 7 | 12 | 15 => '.',
        2 => '\u{202f}',
        5 => '٬',
        13 | 14 | 16 => '\u{a0}',
        _ => ',',
    };
    let digits = count.to_string();
    let mut result = String::new();
    for (i, digit) in digits.chars().enumerate() {
        let remaining = digits.len() - i;
        if i > 0
            && (remaining == 3
                || (remaining > 3
                    && (remaining - 3).is_multiple_of(if locale == 11 { 2 } else { 3 })))
        {
            result.push(separator);
        }
        result.push(digit);
    }
    result
}

fn shelf(s: &Island) -> El {
    let desk = &s.desk;
    let files = desk.page == Page::Files;
    let query = desk.inputs[FILTER].text.to_lowercase();
    let mut clips = desk
        .clips
        .iter()
        .enumerate()
        .filter(|(_, item)| item.matches(desk.settings.category, &query))
        .collect::<Vec<_>>();
    if desk.settings.alphabetical {
        clips.sort_by_cached_key(|(index, item)| {
            (
                *index >= desk.pinned_count,
                match item {
                    Clip::Text(value) => value.to_lowercase(),
                    Clip::Picture(..) => String::new(),
                },
            )
        });
    }
    let count = if files { desk.files.len() } else { clips.len() };
    let mut top = row().w_full().items_center().gap(6.);
    if files {
        top = top.child(heading(s, "FILE SHELF").grow(1.)).child(
            action(s, "Add files", 98., false)
                .on_press(|s: &mut Island| s.desk.send(Command::Files)),
        );
    } else {
        top = top
            .child(segments(
                s,
                &["All", "Text", "Images"],
                desk.settings.category,
                180.,
                |s, index| {
                    s.desk.settings.category = index;
                    s.desk.persist();
                    s.desk.offset = 0;
                },
            ))
            .child(field(
                s,
                FILTER,
                "Search clipboard",
                if count > 4 { 184. } else { 298. },
            ))
            .child(
                action(
                    s,
                    if desk.clipboard {
                        "Turn off history"
                    } else {
                        "Enable history"
                    },
                    130.,
                    !desk.clipboard,
                )
                .on_press(|s: &mut Island| platform::toggle_clipboard(&mut s.desk)),
            );
    }
    let mut panel = card(s, CONTENT).child(if count > 4 {
        top.child(pages(s, count, 4))
    } else {
        top
    });
    if count == 0 {
        return panel.child(if files {
            empty(
                s,
                "Drop files here",
                "Drag them into another app. Originals stay in place.",
            )
        } else if !desk.clipboard {
            empty(
                s,
                "Clipboard history is off",
                "Import up to 12 Win+V items and follow new copies.",
            )
        } else {
            empty(s, "No matching copies", "New text and images appear here.")
        });
    }
    let mut items = row().gap(8.);
    for slot in desk.offset..(desk.offset + 4).min(count) {
        let mut tile = col()
            .size(149., 110.)
            .radius(CONTROL)
            .padding(5.)
            .justify_between()
            .fill(s.paint(TRACK));
        if files {
            let path = desk.files[slot].clone();
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let symbol = match platform::media_kind(&path) {
                Some(platform::MediaKind::Image) => Icon::Image,
                Some(platform::MediaKind::Video) => Icon::Video,
                None => Icon::Document,
            };
            let ext = path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("File")
                .to_uppercase();
            let preview = if let Some(Some(image)) = desk.previews.get(&path) {
                el().size(139., 42.)
                    .clip_rounded(5.)
                    .pixels_fit(image.pixels(), rune::SurfaceFit::Fit)
            } else {
                row()
                    .size(139., 42.)
                    .radius(5.)
                    .fill(s.paint(SURFACE))
                    .center()
                    .gap(8.)
                    .child(icon(symbol, s.paint(WHITE)))
                    .child(detail(s, ext).max_w(86.))
            };
            tile = tile
                .child(
                    button(format!("file-{slot}"), &name)
                        .size(139., 66.)
                        .radius(5.)
                        .child(
                            col()
                                .gap(4.)
                                .items_center()
                                .child(preview)
                                .child(label(s, &name).w(127.).truncate_middle()),
                        )
                        .on_drag(move |s: &mut Island, drag, _| {
                            if matches!(drag.phase, rune::Phase::Move)
                                && drag.data == 0.
                                && drag.dx.hypot(drag.dy) > 5.
                            {
                                drag.data = 1.;
                                if !path.exists() {
                                    s.desk.notify("File not found");
                                } else {
                                    platform::drag_file(&s.desk, &path);
                                }
                            }
                        }),
                )
                .child(
                    action(s, "Remove", 139., false)
                        .fill(s.paint(SURFACE))
                        .key(format!("remove-{slot}"))
                        .radius(5.)
                        .on_press(move |s: &mut Island| {
                            s.desk.files.remove(slot);
                            if slot == s.desk.files.len() && slot == s.desk.offset {
                                s.desk.offset = slot.saturating_sub(4);
                            }
                        }),
                );
        } else {
            let (index, item) = clips[slot];
            let preview = match item {
                Clip::Text(value) => {
                    let kind = if value.starts_with("https://") || value.starts_with("http://") {
                        "LINK"
                    } else {
                        "TEXT"
                    };
                    col()
                        .w(127.)
                        .gap(INNER)
                        .child(
                            row()
                                .w_full()
                                .justify_between()
                                .child(detail(s, kind))
                                .child(detail(s, format!("{} chars", value.chars().count()))),
                        )
                        .child(
                            text(value)
                                .font(LABEL)
                                .color(s.paint(WHITE))
                                .w(127.)
                                .wrap_anywhere()
                                .max_lines(2),
                        )
                }
                Clip::Picture(_, image) => el()
                    .size(139., 62.)
                    .clip_rounded(INNER - 1.)
                    .pixels_fit(image.pixels(), rune::SurfaceFit::Fit),
            };
            tile = tile
                .child(el().size(139., 62.).center().child(preview))
                .child(
                    row()
                        .gap(5.)
                        .child(
                            action(
                                s,
                                if index < desk.pinned_count {
                                    "Unpin"
                                } else {
                                    "Pin"
                                },
                                64.,
                                false,
                            )
                            .key(format!("pin-clip-{index}"))
                            .fill(s.paint(if index < desk.pinned_count {
                                ACTION
                            } else {
                                SURFACE
                            }))
                            .radius(5.)
                            .on_press(move |s: &mut Island| s.desk.pin_clip(index)),
                        )
                        .child(
                            action(s, "Copy", 70., false)
                                .key(format!("copy-{index}"))
                                .fill(s.paint(SURFACE))
                                .radius(5.)
                                .on_press(move |s: &mut Island| {
                                    platform::copy_clip(&mut s.desk, index)
                                }),
                        ),
                );
        }
        items = items.child(tile.key(format!("item-{slot}")));
    }
    panel = panel.child(items).child(
        row()
            .w_full()
            .items_center()
            .justify_between()
            .child(
                detail(
                    s,
                    format!(
                        "{} {}",
                        grouped_count(count, desk.settings.locale),
                        if count == 1 { "item" } else { "items" }
                    ),
                )
                .ml(8.),
            )
            .child(if files {
                el()
            } else {
                action(
                    s,
                    if desk.settings.alphabetical {
                        "Sort: A-Z"
                    } else {
                        "Sort: recent"
                    },
                    118.,
                    false,
                )
                .on_press(|s: &mut Island| {
                    s.desk.settings.alphabetical ^= true;
                    s.desk.persist();
                    s.desk.offset = 0;
                })
            })
            .child(
                action(
                    s,
                    if files { "Clear shelf" } else { "Clear local" },
                    116.,
                    false,
                )
                .on_press(move |s: &mut Island| {
                    if files {
                        s.desk.files.clear()
                    } else {
                        s.desk.clear_copies()
                    }
                    s.desk.offset = 0;
                }),
            ),
    );
    panel
}

fn agents(s: &Island) -> El {
    let desk = &s.desk;
    let panel = card(s, CONTENT).child(
        row()
            .items_center()
            .justify_between()
            .child(heading(s, "LOCAL AGENTS"))
            .child(pages(s, desk.agents.len(), 4)),
    );
    if desk.agents.is_empty() {
        return panel.child(empty(
            s,
            "No active agents",
            "Claude Code, Codex, Grok and other local sessions appear here.",
        ));
    }
    let mut list = col().h(146.).gap(2.);
    for (index, agent) in desk.agents.iter().enumerate().skip(desk.offset).take(4) {
        let host_pid = agent.host_pid;
        let detail_text = if !agent.tool.is_empty() {
            agent.tool.clone()
        } else if agent.pid == 0 {
            "Hook".into()
        } else {
            format!("{}% CPU / {} proc", agent.cpu, agent.processes)
        };
        list = list.child(
            row()
                .size(CONTENT - 2. * INNER, 34.)
                .items_center()
                .pl(LABEL_INSET)
                .gap(12.)
                .child(icons::harness(s, agent.harness(), &agent.state))
                .child(inspect_name(
                    label(s, agent.harness()).w(110.),
                    format!("agent-name-{index}"),
                    agent.harness(),
                ))
                .child(inspect_name(
                    detail(s, agent.application()).w(110.),
                    format!("agent-host-{index}"),
                    agent.application(),
                ))
                .child(inspect_name(
                    detail(s, &detail_text).w(126.),
                    format!("agent-info-{index}"),
                    &detail_text,
                ))
                .child(label(s, s.tr(&agent.state)).grow(1.))
                .child(
                    action(
                        s,
                        if agent.state == "Waiting" {
                            "Review"
                        } else {
                            "Open"
                        },
                        88.,
                        agent.state == "Waiting",
                    )
                    .key(format!("review-{index}"))
                    .label(format!(
                        "Open {} in {}",
                        agent.harness(),
                        agent.application()
                    ))
                    .disabled(host_pid == 0)
                    .opacity(if host_pid == 0 { 0.45 } else { 1. })
                    .on_press(move |s: &mut Island| {
                        if !s.desk.verify && platform::review_host(host_pid) {
                            s.collapse();
                        } else {
                            s.desk.notify("Open the agent in its host app");
                        }
                    }),
                ),
        );
    }
    panel.child(list)
}

fn search(s: &Island) -> El {
    let desk = &s.desk;
    let results = desk.hits();
    let count = results.len();
    let input = field(s, SEARCH, "Find apps", 406.)
        .on_submit(|s: &mut Island, tx| {
            tx.instant();
            s.launch_selected()
        })
        .on_input_key(move |s: &mut Island, event, tx| {
            tx.instant();
            match event.key {
                Key::Up => s.desk.selected = s.desk.selected.saturating_sub(1),
                Key::Down => s.desk.selected = (s.desk.selected + 1).min(count.saturating_sub(1)),
                _ => return false,
            }
            true
        });
    let panel = card(s, CONTENT).child(
        row()
            .gap(6.)
            .items_center()
            .child(input)
            .child(
                action(s, "Open", 80., true)
                    .disabled(count == 0)
                    .on_press(Island::launch_selected),
            )
            .child(
                action(s, "Pick color", 122., false).on_press(|s: &mut Island| {
                    if !s.desk.verify {
                        s.desk.pick_at = Some(std::time::Instant::now() + Duration::from_secs(3));
                        s.desk.notify("Point at a color • 3s");
                        s.collapse();
                    }
                }),
            ),
    );
    let mut list = col().h(146.).gap(2.);
    if count == 0 {
        list = list.child(empty(s, "No results", "Try a different app name"));
    }
    for (index, (name, _)) in results
        .iter()
        .enumerate()
        .skip(desk.selected.saturating_sub(3))
        .take(4)
    {
        let selected = index == desk.selected;
        list = list.child(
            button(format!("app-{index}"), name)
                .size(620., 34.)
                .checked(selected)
                .fill(if selected {
                    s.paint(TRACK)
                } else {
                    Color::TRANSPARENT
                })
                .child(
                    row()
                        .w(604.)
                        .justify_between()
                        .items_center()
                        .child(label(s, name).w(498.))
                        .child(detail(s, if selected { "ENTER" } else { "" })),
                )
                .on_press(move |s: &mut Island| {
                    s.desk.selected = index;
                    s.launch_selected();
                }),
        );
    }
    panel.child(list)
}

fn camera(s: &Island) -> El {
    let devices = &s.desk.devices;
    let active = devices.camera.is_some();
    let mut preview = el()
        .size(400., 188.)
        .radius(CONTROL)
        .center()
        .fill(s.paint(TRACK));
    if let Some(image) = &devices.frame {
        preview = preview.pixels_fit(image.pixels(), rune::SurfaceFit::Fit);
    } else {
        preview = preview.child(label(
            s,
            if devices.camera_error {
                s.tr("No camera or permission")
            } else if active {
                s.tr("Starting camera...")
            } else {
                s.tr("Camera off")
            },
        ));
    }
    card(s, CONTENT).child(
        row().gap(8.).child(preview).child(
            col()
                .w(212.)
                .h(188.)
                .justify_between()
                .child(heading(s, "CAMERA"))
                .child(
                    detail(s, s.tr("Video only. No recording."))
                        .ml(LABEL_INSET)
                        .max_w(196.),
                )
                .child(
                    action(
                        s,
                        if active {
                            "Stop camera"
                        } else {
                            "Start camera"
                        },
                        212.,
                        !active,
                    )
                    .on_press(|s: &mut Island| {
                        let desk = &mut s.desk;
                        if desk.devices.camera.is_some() {
                            desk.devices.stop();
                            return;
                        }
                        if desk.verify {
                            desk.devices.camera_error = true;
                            return;
                        }
                        let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
                        desk.devices.camera = Some(flag.clone());
                        desk.devices.camera_error = false;
                        desk.send(Command::Camera(flag));
                    }),
                )
                .child(
                    action(s, "Back to tools", 212., false)
                        .on_press(|s: &mut Island| s.show(Page::Tools)),
                ),
        ),
    )
}

fn mixer(s: &Island) -> El {
    let desk = &s.desk;
    let devices = &desk.devices;
    let mut panel = card(s, CONTENT).child(
        row()
            .w_full()
            .items_center()
            .gap(if devices.channels.len() > 4 { 8. } else { 0. })
            .child(heading(s, "VOLUME MIXER").grow(1.))
            .child(
                action(s, "Back to tools", 138., false)
                    .on_press(|s: &mut Island| s.show(Page::Tools)),
            )
            .child(if devices.channels.len() > 4 {
                pages(s, devices.channels.len(), 4)
            } else {
                el().w(0.)
            }),
    );
    if devices.channels.is_empty() {
        return panel.child(empty(
            s,
            if devices.audio_error {
                "No audio device"
            } else {
                "No audio sessions"
            },
            "Play audio in an app to adjust its volume.",
        ));
    }
    let mut channels = col().gap(6.);
    for (slot, channel) in devices
        .channels
        .iter()
        .enumerate()
        .skip(desk.offset)
        .take(4)
    {
        let mut line = row().w_full().gap(6.).items_center().child(inspect_name(
            label(s, &channel.name).grow(1.).ml(LABEL_INSET),
            format!("channel-name-{slot}"),
            &channel.name,
        ));
        for delta in [-5, 5] {
            let id = channel.id.clone();
            let level = channel.level;
            line = line.child(
                action(s, if delta < 0 { "-" } else { "+" }, 38., false)
                    .key(format!("volume-{slot}-{delta}"))
                    .on_press(move |s: &mut Island| {
                        s.desk
                            .devices
                            .send(Change::Volume(id.clone(), level + delta))
                    }),
            );
        }
        let target = channel.id.clone();
        let muted = channel.muted;
        line = line
            .child(volume(s, channel, format!("slider-{slot}"), 200.))
            .child(detail(s, format!("{}%", channel.level)).w(44.))
            .child(
                button(
                    format!("mute-{slot}"),
                    s.tr(if muted { "Unmute" } else { "Mute" }),
                )
                .size(96., 32.)
                .fill(s.paint(TRACK))
                .child(
                    row()
                        .gap(6.)
                        .items_center()
                        .child(icon(
                            if muted { Icon::Mute } else { Icon::Volume },
                            s.paint(if muted { RED } else { WHITE }),
                        ))
                        .child(label(s, s.tr(if muted { "Unmute" } else { "Mute" }))),
                )
                .on_press(move |s: &mut Island| {
                    s.desk.devices.send(Change::Mute(target.clone(), !muted))
                }),
            );
        channels = channels.child(line);
    }
    panel = panel.child(channels.grow(1.).mt(6.));
    panel
}

fn tools(s: &Island) -> El {
    let value = &s.desk.inputs[SCRATCH].text;
    let empty = value.is_empty();
    let header = row()
        .items_center()
        .justify_between()
        .w_full()
        .child(heading(s, "SCRATCHPAD"))
        .child(
            action(s, "Undo", 64., false)
                .disabled(s.desk.undo_tool.is_none())
                .opacity(if s.desk.undo_tool.is_none() { 0.45 } else { 1. })
                .on_press(|state: &mut Island| {
                    if let Some(old) = state.desk.undo_tool.take() {
                        state.desk.inputs[SCRATCH] = rune::TextEdit::new(&old);
                    }
                }),
        )
        .child(
            action(s, "Clear", 64., false)
                .disabled(empty)
                .opacity(if empty { 0.45 } else { 1. })
                .cursor(if empty {
                    Cursor::Default
                } else {
                    Cursor::Pointer
                })
                .on_press(|state: &mut Island| {
                    state.desk.undo_tool =
                        Some(std::mem::take(&mut state.desk.inputs[SCRATCH].text));
                    state.desk.inputs[SCRATCH] = rune::TextEdit::new("");
                }),
        )
        .child(
            action(s, "Copy", 80., true)
                .disabled(empty)
                .opacity(if empty { 0.45 } else { 1. })
                .cursor(if empty {
                    Cursor::Default
                } else {
                    Cursor::Pointer
                })
                .on_press(|state: &mut Island| {
                    if !state.desk.verify {
                        let copied = arboard::Clipboard::new()
                            .and_then(|mut clip| {
                                clip.set_text(state.desk.inputs[SCRATCH].text.as_str())
                            })
                            .is_ok();
                        state.desk.notify(if copied {
                            "Copied"
                        } else {
                            "Clipboard unavailable"
                        });
                    }
                }),
        );
    let pad = card(s, PAD_WIDTH + 2. * INNER).child(header).child(field(
        s,
        SCRATCH,
        "Paste text or JSON here",
        PAD_WIDTH,
    ));
    let mut actions = card(s, CONTENT - PAD_WIDTH - 2. * INNER - LABEL_INSET).child(
        row()
            .w_full()
            .items_center()
            .justify_between()
            .child(heading(s, "LOCAL TOOLS"))
            .child(detail(s, format!("{} bytes", value.len())).mr(LABEL_INSET)),
    );
    for pair in crate::tools::OPS.as_chunks::<2>().0 {
        let mut line = row().gap(INNER);
        for &(key, title) in pair {
            line = line.child(
                action(s, title, 112., false)
                    .key(key)
                    .disabled(empty)
                    .opacity(if empty { 0.45 } else { 1. })
                    .cursor(if empty {
                        Cursor::Default
                    } else {
                        Cursor::Pointer
                    })
                    .on_press(move |state: &mut Island| {
                        let desk = &mut state.desk;
                        let value = &desk.inputs[SCRATCH].text;
                        match crate::tools::run(key, value) {
                            Ok(result) if result != *value => {
                                desk.undo_tool =
                                    Some(std::mem::take(&mut desk.inputs[SCRATCH].text));
                                desk.inputs[SCRATCH] = rune::TextEdit::new(&result);
                            }
                            Ok(_) => desk.notify("Already formatted"),
                            Err(reason) => desk.notify(reason),
                        }
                    }),
            );
        }
        actions = actions.child(line);
    }
    row().gap(LABEL_INSET).child(pad).child(actions)
}

pub(super) fn body(s: &Island) -> El {
    if let Some(value) = &s.detail_text {
        return card(s, CONTENT)
            .child(
                col()
                    .key("full-label")
                    .w_full()
                    .grow(1.)
                    .min_h(0.)
                    .scroll(rune::ScrollSpec {
                        stick_bottom: false,
                    })
                    .padding(LABEL_INSET)
                    .child(text(value).font(BODY).color(s.paint(WHITE)).wrap_anywhere()),
            )
            .child(action(s, "Back", 88., false).on_press(|s: &mut Island| s.detail_text = None));
    }
    match s.desk.page {
        Page::Home => home(s),
        Page::Timer => timer(s),
        Page::Rail => rail(s),
        Page::Widgets => widgets(s),
        Page::Clips | Page::Files => shelf(s),
        Page::Agents => agents(s),
        Page::Tools => tools(s),
        Page::Search => search(s),
        Page::Settings => settings(s),
        Page::Updates => updates(s),
        Page::Alarms => alarms(s),
        Page::Layout => layout(s),
        Page::Language => language(s),
        Page::Camera => camera(s),
        Page::Mixer => mixer(s),
    }
}

#[cfg(test)]
mod panel_tests {
    use super::*;

    #[test]
    fn media_time_uses_hours_only_for_long_tracks() {
        assert_eq!(media_time(3599), "59:59");
        assert_eq!(media_time(3600), "1:00:00");
        assert_eq!(media_time(1284 * 3600 + 65), "1284:01:05");
    }

    #[test]
    fn count_grouping_respects_locale() {
        assert_eq!(grouped_count(1, 0), "1");
        assert_eq!(grouped_count(1284, 0), "1,284");
        assert_eq!(grouped_count(1284, 3), "1.284");
        assert_eq!(grouped_count(1234567, 11), "12,34,567");
    }
}
