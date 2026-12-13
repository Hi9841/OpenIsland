use super::{
    Island, SHOULDER, SIZE, WINDOW,
    desktop::*,
    platform::{self, Command},
    timer::digits,
};
use chrono::Local;
use rune::{Key, text_input};
mod icons;
pub(crate) use icons::has_logo;
mod panels;
pub(crate) mod setup;
use rune::{
    Color, Cursor, Cx, El, Shape, Spring, TextStyle, Transition, canvas, col, el, row, text,
};
use std::time::{Duration, Instant};

const OUTER: f32 = 28.;
const INSET: f32 = 12.;
const CARD: f32 = OUTER - INSET;
const INNER: f32 = 6.;
const CONTROL: f32 = CARD - INNER;
const LABEL_INSET: f32 = 8.;
const PAD_WIDTH: f32 = 370.;
const PAD_HEIGHT: f32 = 142.;
const WEEK_CELL: f32 = 36.;
const WIDGET_WIDTH: f32 = 260.;
const CLOCK_FACE: TextStyle = TextStyle::new(44., 620.).mono();
const MONTH: TextStyle = TextStyle::new(22., 610.);
const FAST: Spring = Spring::new(0.08, 0.);
const SETTLE: Spring = Spring::new(0.16, 0.);
const OPEN: Spring = Spring::new(0.20, 0.04);
const LABEL: TextStyle = TextStyle::new(12., 550.);
const MICRO: TextStyle = TextStyle::new(11., 500.).mono();
const WHITE: &str = "#F4F3F0";
const MUTED: &str = "#A9A9A6";
const RED: &str = "#FF526A";
const BASE: &str = "#090909";
const TRACK: &str = "#242424";
const BODY: TextStyle = TextStyle::new(13., 500.);
const TITLE: TextStyle = TextStyle::new(20., 620.);
const SURFACE: &str = "#141414";
const LINE: &str = "#353534";
const ACTION: &str = "#C8102E";
const SETUP_SIZE: (f32, f32) = (504., 498.);
const SHORTCUT_HEADER: f32 = 20.;
const SHORTCUT_ROW: f32 = 22.;
const UPDATE_ACTION: f32 = 128.;
const SETUP_ART: f32 = 204.;
const SETUP_CLOSE: f32 = 32.;
const SETUP_DOT: f32 = 14.;
const SETUP_ICON: f32 = 20.;
const SETUP_SWITCH: f32 = 36.;
const SETUP_BUTTON: f32 = 46.;
const SETUP_CANCEL: f32 = 128.;
const SETUP_PAD: f32 = 24.;
const SETUP_TITLE: TextStyle = TextStyle::new(28., 630.);
const SETUP_ACTION: TextStyle = TextStyle::new(14., 590.);
const CONTENT: f32 = SIZE.0 - INSET * 2.;
const HEIGHT: f32 = SIZE.1 - 64.;
pub(super) const RAIL: (f32, f32) = (534., 60.);

impl Island {
    fn paint(&self, token: &str) -> Color {
        color(if self.desk.settings.light {
            match token {
                BASE => "#E4E3E0",
                WHITE => "#151515",
                MUTED => "#585856",
                TRACK => "#E4E3E0",
                SURFACE => "#FBFAF8",
                LINE => "#CBCAC7",
                RED => "#B00E29",
                _ => token,
            }
        } else {
            token
        })
    }
}

fn color(code: &str) -> Color {
    rune::color::hex(code).expect("valid palette")
}

fn dot(size: f32, fill: &str) -> El {
    el().size(size, size).radius(size / 2.).fill(color(fill))
}

fn mark() -> El {
    static FOLD: std::sync::OnceLock<rune::Pixels> = std::sync::OnceLock::new();
    let image = FOLD.get_or_init(|| {
        let pixels = rune::Pixels::new();
        pixels.set(64, 64, include_bytes!("../marks/fold.rgba").to_vec());
        pixels
    });
    el().size(22., 22.).pixels(image)
}

// Each row is a five-bit mask. All values occupy the same advance.
fn glyph(c: char) -> [u8; 7] {
    match c {
        '0' | 'O' => [14, 17, 17, 17, 17, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'N' => [17, 25, 25, 21, 19, 19, 17],
        'I' => [31, 4, 4, 4, 4, 4, 31],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        ':' => [0, 0, 16, 0, 16, 0, 0],
        _ => [0; 7],
    }
}

fn matrix(s: &Island, value: &str, pitch: f32) -> El {
    matrix_ink(value, pitch, s.paint(WHITE))
}

fn matrix_ink(value: &str, pitch: f32, ink: Color) -> El {
    let mut display = el().role("image").label(value).instant_changes();
    let mut offset = 0;
    let diameter = pitch * 0.72;
    for c in value.chars() {
        let columns = if c == ':' { 1 } else { 5 };
        for (y, bits) in glyph(c).into_iter().enumerate() {
            for x in 0..columns {
                if bits & (16 >> x) != 0 {
                    display = display.child(
                        el().size(diameter, diameter)
                            .radius(diameter / 2.)
                            .fill(ink)
                            .absolute((offset + x) as f32 * pitch, y as f32 * pitch),
                    );
                }
            }
        }
        offset += columns + 1;
    }
    display.size(
        (offset - 2) as f32 * pitch + diameter,
        6. * pitch + diameter,
    )
}

fn button(key: impl Into<String>, name: &str) -> El {
    el().key(key)
        .role("button")
        .label(name)
        .focusable(true)
        .focus_ring(1.5, -2., color(RED))
        .cursor(Cursor::Pointer)
        .center()
        .radius(CONTROL)
        .motion(SETTLE)
        .hover(Color::WHITE.alpha(0.075))
        .press(Color::BLACK.alpha(0.15))
        .press_scale(0.97)
}

fn companion(s: &Island, status: &str) -> El {
    let mut face = el()
        .size(22., 22.)
        .radius(7.)
        .fill(s.paint(TRACK))
        .instant_changes();
    let beat = s.desk.beat % 2;
    let pixels = match status {
        "Working" if beat == 0 => [4, 14, 17, 21, 17, 10, 17],
        "Working" => [4, 14, 17, 21, 17, 10, 10],
        "Waiting" => [4, 4, 4, 4, 0, 4, 0],
        "Done" => [0, 0, 1, 2, 20, 8, 0],
        _ => [0, 14, 17, 27, 17, 14, 0],
    };
    for (row, bits) in pixels.into_iter().enumerate() {
        for col in 0..5 {
            if bits & (16 >> col) != 0 {
                let ink = if status == "Waiting" || (status == "Working" && row == 0) {
                    s.paint(RED)
                } else {
                    s.paint(WHITE)
                };
                face = face.child(
                    el().absolute(5. + col as f32 * 2.5, 2.5 + row as f32 * 2.5)
                        .size(2., 2.)
                        .radius(1.)
                        .fill(ink),
                );
            }
        }
    }
    face
}

fn waveform(s: &Island, compact: bool) -> El {
    let (width, height, count) = if compact {
        (22., 22., 5)
    } else {
        (46., 24., 12)
    };
    let mut bars = Shape::new();
    let ink = s.paint(RED);
    for index in 0..count {
        let sample = if compact {
            s.desk.devices.peaks[11 - index].clamp(3, 18)
        } else {
            s.desk.devices.peaks[index].max(2)
        };
        let center = if compact { 3. } else { 1. } + 4. * index as f32;
        let half = (f32::from(sample) - 2.).max(0.1) / 2.;
        bars = bars.stroke(
            [[center, height / 2. - half], [center, height / 2. + half]],
            2.,
            ink,
        );
    }
    canvas(bars).size(width, height)
}

fn compact(state: &Island) -> El {
    let desk = &state.desk;
    let status = desk
        .notice
        .as_ref()
        .map(|(text, _)| text.as_str())
        .or_else(|| {
            desk.agents
                .iter()
                .find(|agent| agent.state == "Waiting")
                .map(|agent| agent.provider.as_str())
        });
    let center = if state.clock.running() {
        row()
            .items_center()
            .gap(9.)
            .child(dot(6., RED))
            .child(matrix(state, &digits(state.clock.seconds(state.now)), 2.2))
    } else if let Some(message) =
        status.or_else(|| desk.track.playing.then_some(desk.track.title.as_str()))
    {
        text(message)
            .font(LABEL)
            .w(154.)
            .truncate()
            .color(state.paint(WHITE))
    } else {
        matrix(state, "OPENISLAND", 1.8)
    };
    let down = Shape::new().stroke([[1., 4.], [6., 9.], [11., 4.]], 1.4, color(MUTED));
    row()
        .key("compact")
        .size(246., 38.)
        .px(10.)
        .items_center()
        .justify_between()
        .role("button")
        .label("Expand OpenIsland")
        .press_scale(0.97)
        .motion(SETTLE)
        .cursor(Cursor::Pointer)
        .child(
            if desk.settings.companions
                && let Some(agent) = desk
                    .agents
                    .first()
                    .filter(|agent| matches!(agent.state.as_str(), "Waiting" | "Working"))
            {
                companion(state, &agent.state)
            } else if let Some(art) = desk.artwork.as_ref().filter(|_| desk.track.playing) {
                el().size(22., 22.).clip_rounded(6.).pixels(art.pixels())
            } else {
                mark()
            },
        )
        .child(center)
        .child(
            if !state.clock.running()
                && status.is_none()
                && desk.track.playing
                && !desk.reduced.get()
                && desk.settings.motion < 2
            {
                waveform(state, true)
            } else {
                el().size(22., 22.)
                    .center()
                    .child(canvas(down).size(12., 12.))
            },
        )
        .on_press(|s: &mut Island| {
            if s.desk.agents.iter().any(|agent| agent.state == "Waiting") {
                s.show(Page::Agents);
                return;
            }
            s.open = true;
            s.pinned = true;
        })
}

fn toolbar(s: &Island) -> El {
    let color = |token: &str| s.paint(token);
    let mut modes = row()
        .h(32.)
        .padding(2.)
        .radius(16.)
        .fill(color(TRACK))
        .on_hover_change(|state: &mut Island, inside, _| {
            if !inside {
                state.nav_hover = None;
            }
        });
    if let Some((left, width)) = s.nav_hover {
        modes = modes.child(
            el().key("nav-highlight")
                .absolute(left, 3.)
                .size(width - 2., 26.)
                .radius(13.)
                .fill(color(WHITE).alpha(0.1))
                .motion(FAST),
        );
    }
    let mut position = 3.;
    for (page, label, width) in [
        (Page::Home, "Home", 58.),
        (Page::Timer, "Timer", 56.),
        (Page::Widgets, "Widgets", 70.),
        (Page::Clips, "Clipboard", 78.),
        (Page::Files, "Files", 50.),
        (Page::Agents, "Agents", 62.),
        (Page::Tools, "Tools", 52.),
    ] {
        let active = match s.desk.page {
            Page::Alarms => page == Page::Timer,
            Page::Camera | Page::Mixer => page == Page::Tools,

            active => active == page,
        };
        let face = el()
            .size(width - 2., 26.)
            .radius(16. - 3.)
            .center()
            .fill(if active {
                color(WHITE)
            } else {
                Color::TRANSPARENT
            })
            .child(
                text(s.tr(label))
                    .font(if s.desk.settings.locale == 0 {
                        LABEL
                    } else {
                        TextStyle::new(11., 550.)
                    })
                    .max_w(width - 4.)
                    .truncate()
                    .color(color(if active { BASE } else { WHITE })),
            );
        let left = position;
        position += width;
        let mode = button(label, s.tr(label))
            .hover(Color::TRANSPARENT)
            .on_hover_change(move |state: &mut Island, inside, _| {
                if inside {
                    state.nav_hover = Some((left, width));
                }
            })
            .size(width, 28.)
            .radius(14.)
            .checked(active)
            .child(face)
            .on_press(move |s: &mut Island| s.show(page));
        modes = modes.child(mode);
    }
    row()
        .w_full()
        .items_center()
        .justify_between()
        .child(modes)
        .child(text(&s.desk.battery).font(MICRO).color(color(MUTED)))
        .child(toolbar_actions(s))
}

fn with_tip(control: El, s: &Island, index: usize) -> El {
    let delay = if s.tool_tip.is_some() {
        Duration::ZERO
    } else {
        Duration::from_millis(420)
    };
    control.hover_delays(delay, Duration::ZERO).on_hover_change(
        move |s: &mut Island, inside, tx| {
            if inside && s.open {
                tx.instant();
                s.tool_tip = Some(index);
            }
        },
    )
}

fn toolbar_actions(s: &Island) -> El {
    let color = |token: &str| s.paint(token);
    let ink = color(if s.pinned { RED } else { MUTED });
    let pin = Shape::new()
        .stroke(
            [
                [3., 2.],
                [11., 2.],
                [10., 3.],
                [10., 7.],
                [12., 9.],
                [2., 9.],
                [4., 7.],
                [4., 3.],
                [3., 2.],
            ],
            1.3,
            ink,
        )
        .stroke([[7., 9.], [7., 14.]], 1.3, ink);
    let up = Shape::new().stroke([[1., 9.], [7., 3.], [13., 9.]], 1.5, color(WHITE));
    let tool = |page, name: &'static str, shape| {
        let active = s.desk.page == page
            || page == Page::Settings
                && matches!(s.desk.page, Page::Layout | Page::Language | Page::Updates);
        let control = button(name, s.tr(name))
            .size(30., 28.)
            .radius(14.)
            .checked(active)
            .fill(if active {
                color(WHITE)
            } else {
                Color::TRANSPARENT
            })
            .child(canvas(shape).size(16., 16.))
            .on_press(move |s: &mut Island| s.show(page));
        if page == Page::Settings && s.desk.updates.available() {
            control.child(dot(6., RED).absolute(22., 2.).inert())
        } else {
            control
        }
    };
    let icon = |page| {
        color(
            if s.desk.page == page
                || page == Page::Settings
                    && matches!(s.desk.page, Page::Layout | Page::Language | Page::Updates)
            {
                BASE
            } else {
                WHITE
            },
        )
    };
    let ring = |cx: f32, cy: f32, radius: f32| {
        std::array::from_fn::<_, 25, _>(|index| {
            let angle = std::f32::consts::TAU * index as f32 / 24.;
            [cx + angle.cos() * radius, cy + angle.sin() * radius]
        })
    };
    let search = Shape::new()
        .stroke(ring(6.5, 6.5, 5.), 1.5, icon(Page::Search))
        .stroke([[10., 10.], [14.5, 14.5]], 1.5, icon(Page::Search));
    let mut gear = Shape::new()
        .stroke(ring(8., 8., 5.2), 1.6, icon(Page::Settings))
        .stroke(ring(8., 8., 1.8), 1.4, icon(Page::Settings));
    for index in 0..8 {
        let angle = index as f32 * std::f32::consts::FRAC_PI_4;
        let point = |r: f32| [8. + r * angle.cos(), 8. + r * angle.sin()];
        gear = gear.stroke([point(5.), point(7.4)], 2., icon(Page::Settings));
    }
    row()
        .size(120., 32.)
        .padding(2.)
        .radius(16.)
        .fill(color(TRACK))
        .on_hover_change(|s: &mut Island, inside, tx| {
            if !inside {
                tx.instant();
                s.tool_tip = None;
            }
        })
        .child(with_tip(tool(Page::Search, "Search", search), s, 0))
        .child(with_tip(tool(Page::Settings, "Settings", gear), s, 1))
        .child(with_tip(
            button("pin", s.tr(if s.pinned { "Unpin" } else { "Pin" }))
                .size(28., 28.)
                .radius(14.)
                .checked(s.pinned)
                .child(canvas(pin).size(14., 14.))
                .on_press(|s: &mut Island| {
                    s.tool_tip = None;
                    s.pinned = !s.pinned;
                    s.desk.settings.pin_open = s.pinned;
                    s.desk.persist();
                    if !s.pinned {
                        s.desk.blur();
                    }
                }),
            s,
            2,
        ))
        .child(with_tip(
            button("collapse", s.tr("Collapse OpenIsland"))
                .size(28., 28.)
                .radius(14.)
                .child(canvas(up).size(14., 14.))
                .on_press(|s: &mut Island| {
                    if s.desk.settings.pin_open {
                        s.desk.settings.pin_open = false;
                        s.desk.persist();
                    }
                    s.collapse();
                }),
            s,
            3,
        ))
}

fn rail(s: &Island) -> El {
    let running = s.clock.running();
    let symbol = if running {
        Shape::new()
            .stroke([[5., 3.], [5., 13.]], 3., Color::WHITE)
            .stroke([[11., 3.], [11., 13.]], 3., Color::WHITE)
    } else {
        Shape::new().stroke([[4., 2.], [14., 8.], [4., 14.], [4., 2.]], 2., Color::WHITE)
    };
    let task = s.desk.tasks.iter().find(|(_, done)| !done);
    let title = task.map_or(s.tr("Open tasks"), |(name, _)| name.as_str());
    let time = digits(s.clock.seconds(s.now));
    row()
        .key("rail")
        .size(RAIL.0, RAIL.1)
        .px(INSET)
        .items_center()
        .child(
            button(
                "rail-toggle",
                if running { "Pause" } else { "Start or resume" },
            )
            .size(36., 36.)
            .radius(18.)
            .fill(s.paint(ACTION))
            .child(canvas(symbol).size(16., 16.))
            .on_press_tx(Island::toggle),
        )
        .child(
            button("rail-time", "Expand timer")
                .size(110., 36.)
                .radius(18.)
                .child(matrix(s, &time, if time.len() > 5 { 2.4 } else { 3. }))
                .on_press(|s: &mut Island| s.show(Page::Timer)),
        )
        .child(
            button("rail-tasks", title)
                .size(238., 36.)
                .radius(18.)
                .fill(s.paint(SURFACE))
                .child(
                    row()
                        .gap(8.)
                        .items_center()
                        .child(dot(6., if task.is_some() { RED } else { MUTED }))
                        .child(
                            text(title)
                                .w(204.)
                                .truncate()
                                .font(BODY)
                                .color(s.paint(WHITE)),
                        ),
                )
                .on_press(|s: &mut Island| {
                    s.desk.settings.widget_tab = 0;
                    s.desk.persist();
                    s.show(Page::Widgets);
                }),
        )
        .child(toolbar_actions(s).ml(6.))
}

fn card(s: &Island, width: f32) -> El {
    col()
        .size(width, HEIGHT)
        .radius(CARD)
        .fill(s.paint(SURFACE))
        .border(1., s.paint(LINE))
        .padding(INNER)
        .justify_between()
}

fn readout(s: &Island) -> El {
    let color = |token: &str| s.paint(token);
    let now = s.now;
    let time = digits(s.clock.seconds(now));
    let status = s.clock.status(now);
    let action = match status {
        "RUNNING" => "Pause",
        "PAUSED" => "Resume",
        _ => "Start",
    };
    let header = row()
        .w_full()
        .px(8.)
        .h(22.)
        .items_center()
        .justify_between()
        .child(
            text(s.tr(if s.clock.minutes.is_some() {
                "FOCUS"
            } else {
                "STOPWATCH"
            }))
            .font(MICRO)
            .color(color(MUTED)),
        )
        .child(
            row()
                .gap(6.)
                .items_center()
                .child(dot(6., if s.clock.running() { RED } else { MUTED }))
                .child(text(s.tr(status)).font(MICRO).color(color(WHITE))),
        );
    let controls = row()
        .gap(6.)
        .child(
            button("start", action)
                .size(134., 34.)
                .fill(color(ACTION))
                .child(text(s.tr(action)).font(LABEL).color(Color::WHITE))
                .on_press_tx(Island::toggle),
        )
        .child(
            button("reset", "Reset")
                .size(74., 34.)
                .fill(color(TRACK))
                .child(text(s.tr("Reset")).font(LABEL).color(color(WHITE)))
                .on_press(|s: &mut Island| s.clock.reset()),
        )
        .child(
            button("show-rail", "Show timer rail")
                .size(74., 34.)
                .fill(color(TRACK))
                .child(text("Rail").font(LABEL).color(color(WHITE)))
                .on_press(|s: &mut Island| s.show(Page::Rail)),
        );
    card(s, 306.)
        .key("readout")
        .items_center()
        .child(header)
        .child(matrix(s, &time, if time.len() > 5 { 6. } else { 7. }))
        .child(panels::timer_extras(s))
        .child(controls)
}

fn options(s: &Island) -> El {
    let color = |token: &str| s.paint(token);
    let focus = s.clock.minutes.is_some();
    let mut panel = card(s, 166.).key("options").child(
        row().h(22.).px(8.).items_center().child(
            text(s.tr(if focus { "MINUTES" } else { "SPLITS" }))
                .font(MICRO)
                .color(color(MUTED)),
        ),
    );
    if let Some(current) = s.clock.minutes {
        let mut quick = row().gap(6.);
        for minutes in [1, 5] {
            let title = format!("{minutes} min");
            let selected = current == minutes;
            let preset = button(&title, &title)
                .size(74., 30.)
                .checked(selected)
                .fill(color(if selected { WHITE } else { TRACK }))
                .child(
                    text(title)
                        .font(LABEL)
                        .color(color(if selected { BASE } else { WHITE })),
                );
            quick = quick.child(if s.clock.running() {
                preset
                    .disabled(true)
                    .opacity(if selected { 1. } else { 0.5 })
                    .cursor(Cursor::Default)
            } else {
                preset.on_press(move |s: &mut Island| s.set_minutes(minutes))
            });
        }
        panel = panel.child(quick);
        for (key, minutes) in [("short", 15), ("standard", 25), ("long", 45)] {
            let selected = current == minutes;
            let title = format!("{minutes} min");
            let mut preset = button(key, &title)
                .size(154., 34.)
                .checked(selected)
                .fill(color(if selected { WHITE } else { TRACK }))
                .child(
                    text(title)
                        .font(LABEL)
                        .color(color(if selected { BASE } else { WHITE })),
                );
            if !s.clock.running() {
                preset = preset.on_press(move |s: &mut Island| {
                    if s.clock.minutes != Some(minutes) {
                        s.set_minutes(minutes);
                    }
                });
            } else {
                preset = preset
                    .disabled(true)
                    .cursor(Cursor::Default)
                    .opacity(if selected { 1. } else { 0.5 });
            }
            panel = panel.child(preset);
        }
    } else {
        let mut laps = col().gap(4.).px(8.);
        if s.clock.laps.is_empty() {
            laps = laps.child(text(s.tr("No splits yet")).font(LABEL).color(color(MUTED)));
        }
        for lap in &s.clock.laps {
            laps = laps.child(
                text(format!(
                    "{}.{:02}",
                    digits(lap.as_secs()),
                    lap.subsec_millis() / 10
                ))
                .font(MICRO)
                .color(color(WHITE)),
            );
        }
        let mut split = button("split", "Record split")
            .size(154., 34.)
            .fill(color(TRACK))
            .child(text(s.tr("Record split")).font(LABEL).color(color(WHITE)));
        if s.clock.running() {
            split = split.on_press(|s: &mut Island| s.clock.record_lap(Instant::now()));
        } else {
            split = split.disabled(true).opacity(0.5).cursor(Cursor::Default);
        }
        panel = panel.child(laps).child(split);
    }
    panel
}

fn shoulder(left: bool, width: f32, fill: Color, spring: Spring) -> El {
    let span = SHOULDER + 1.;
    let origin = (WINDOW.0 - width) / 2. - SHOULDER;
    let offset = if left {
        origin
    } else {
        WINDOW.0 - origin - span
    };
    let mirror = |distance| if left { distance } else { span - distance };
    let mut outline = vec![[mirror(span), 0.], [mirror(span), SHOULDER]];
    for step in 0..=24 {
        let angle = step as f32 * std::f32::consts::FRAC_PI_2 / 24.;
        outline.push([
            mirror(SHOULDER * angle.cos()),
            SHOULDER * (1. - angle.sin()),
        ]);
    }
    canvas(Shape::new().fill(outline, fill))
        .key(if left {
            "shoulder-left"
        } else {
            "shoulder-right"
        })
        .size(span, SHOULDER)
        .absolute(offset, 0.)
        .motion(spring)
}

pub fn island(s: &Island, cx: &mut Cx<Island>) -> El {
    let motion = s.desk.settings.motion;
    s.desk.reduced.set(cx.system_reduced_motion());
    cx.reduced_motion(cx.system_reduced_motion() || motion == 3);
    let show_rail = s.open && s.desk.page == Page::Rail;
    let (width, height, radius) = if show_rail {
        (RAIL.0, RAIL.1, OUTER)
    } else if s.open {
        (SIZE.0, SIZE.1, OUTER)
    } else {
        (crate::COMPACT.0, crate::COMPACT.1, 9.)
    };
    let corners = [0., 0., radius, radius];
    let content = if show_rail {
        panels::body(s)
    } else if s.open {
        col()
            .key("panel")
            .size(SIZE.0, SIZE.1)
            .padding(INSET)
            .gap(8.)
            .child(toolbar(s))
            .child({
                let body = panels::body(s).key(format!("page-{:?}", s.desk.page));
                if motion < 2 {
                    let transition = if motion == 0 {
                        Transition::opacity()
                            .combined(Transition::scale(0.985))
                            .combined(Transition::offset(0., -3.))
                    } else {
                        Transition::opacity()
                    };
                    body.transition(transition.springs(rune::SpringPair::new(SETTLE, FAST)))
                } else {
                    body
                }
            })
    } else {
        compact(s)
    };
    // Offset the fixed canvas by the inverse of the shell's animated left edge.
    // Only the mask grows. The wordmark and the controls stay on their own center lines.
    let content = if motion < 2 {
        content.transition(Transition::opacity().springs(rune::SpringPair::new(SETTLE, FAST)))
    } else {
        content
    };
    let frame = col()
        .key("frame")
        .size(SIZE.0, SIZE.1)
        .absolute((width - SIZE.0) / 2., 0.)
        .items_center()
        .child(content);
    let frame = if let Some(index) = s.tool_tip.filter(|_| s.open && !show_rail) {
        let name = [
            "Search",
            "Settings",
            if s.pinned { "Unpin" } else { "Pin" },
            "Collapse OpenIsland",
        ][index];
        let width = if index == 3 { 172. } else { 102. };
        let left = ([541., 571., 600., 628.][index] - width / 2.0_f32).min(SIZE.0 - INSET - width);
        frame.child(
            el().key("tool-tip")
                .absolute(left, 46.)
                .size(width, 26.)
                .center()
                .radius(CONTROL)
                .fill(s.paint(WHITE))
                .child(
                    text(s.tr(name))
                        .font(LABEL)
                        .max_w(width - 10.)
                        .truncate()
                        .color(s.paint(BASE)),
                ),
        )
    } else {
        frame
    };
    let frame = if let Some((message, _)) = s.desk.notice.as_ref().filter(|_| s.open) {
        frame.child(
            el().absolute(156., 52.)
                .key("notice")
                .transition(
                    (if motion >= 2 || s.desk.reduced.get() {
                        Transition::opacity()
                    } else {
                        Transition::scale(0.96)
                            .combined(Transition::opacity())
                            .combined(Transition::offset(0., -5.))
                    })
                    .springs(rune::SpringPair::new(SETTLE, FAST)),
                )
                .size(344., 32.)
                .center()
                .radius(16.)
                .fill(s.paint(WHITE))
                .child(
                    text(s.tr(message))
                        .w(316.)
                        .truncate()
                        .font(LABEL)
                        .color(s.paint(BASE)),
                ),
        )
    } else {
        frame
    };
    let spring = if motion >= 2 {
        FAST
    } else if s.open && motion == 0 {
        OPEN
    } else {
        SETTLE
    };
    let island = el()
        .key("island")
        .hover_motion_within(FAST, SETTLE)
        .size(width, height)
        .fill(s.paint(BASE))
        .corners(corners)
        .clip_corners(corners)
        .hit()
        .motion(spring)
        .on_drop_files(|s: &mut Island, files, _| {
            s.desk.add_files(files.to_vec());
            s.show(Page::Files);
        })
        .on_hover_change(|s: &mut Island, inside, tx| {
            s.hover(inside);
            if inside && s.open && s.surface.compact {
                tx.wake_after(Duration::ZERO);
            }
        })
        .hover_delays(Duration::ZERO, crate::HOVER_EXIT)
        .child(frame);
    let root = col().key("viewport").w_full().h_full().items_center();
    if s.open
        && cx
            .layout_with("viewport", |rect| rect[2] < SIZE.0)
            .unwrap_or(false)
    {
        return root.child(
            row()
                .key("narrow-panel")
                .w_full()
                .h_full()
                .scroll_x()
                .scroll_edge_fade(INSET)
                .child(island.min_w(width)),
        );
    }
    root.child(shoulder(true, width, s.paint(BASE), spring))
        .child(shoulder(false, width, s.paint(BASE), spring))
        .child(island)
}
