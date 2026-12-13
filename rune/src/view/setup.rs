//! Rune front end for the per-user NSIS installer. The payload owns all file changes.
use super::*;
use rune::{AppSpec, Image, ImageCache, Tx, WindowOptions, WindowSpec};
use std::{
    env,
    path::PathBuf,
    process::{Child, Command},
};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Step {
    #[default]
    Ready,
    Working,
    Done,
    Busy,
    Failed,
    Running,
}

#[derive(Default)]
struct Setup {
    art: Option<Image>,
    desktop: bool,
    remove: bool,
    update: bool,
    step: Step,
    child: Option<Child>,
    installed: PathBuf,
}

impl Setup {
    fn begin(&mut self, tx: &mut Tx) {
        if self.step == Step::Working {
            return;
        }
        if self.step == Step::Running || (self.remove && self.step == Step::Done) {
            tx.quit();
            return;
        }
        if self.step == Step::Done {
            if Command::new(self.installed.join("OpenIsland.exe"))
                .current_dir(&self.installed)
                .env_remove("OI_SETUP")
                .env_remove("OI_DEST")
                .env_remove("OI_LINK")
                .spawn()
                .is_ok()
            {
                tx.quit();
            } else {
                self.step = Step::Failed;
            }
            return;
        }
        let Some(engine) = env::var_os("OI_SETUP") else {
            self.step = Step::Failed;
            return;
        };
        let mut command = Command::new(engine);
        command.arg("/S");
        if self.remove {
            use std::os::windows::process::CommandExt;
            // The engine already lives in the temporary directory. Wait for
            // actual completion instead of the NSIS self-copy launcher.
            let mut directory = std::ffi::OsString::from("_?=");
            directory.push(&self.installed);
            command.raw_arg(directory);
        } else {
            command.arg(if self.desktop {
                "/DESKTOP=1"
            } else {
                "/DESKTOP=0"
            });
        }
        let child = command.spawn();
        if let Ok(child) = child {
            self.child = Some(child);
            self.step = Step::Working;
            tx.wake_after(Duration::from_millis(50));
        } else {
            self.step = Step::Failed;
        }
    }

    fn poll(&mut self, _: f64, tx: &mut Tx) -> bool {
        let Some(child) = &mut self.child else {
            return false;
        };
        match child.try_wait() {
            Ok(None) => {
                tx.wake_after(Duration::from_millis(65));
                return false;
            }
            Ok(Some(status)) if status.success() => {
                self.step = if self.remove || platform::instance(false).is_some() {
                    Step::Done
                } else {
                    Step::Running
                };
            }
            Ok(Some(status)) if status.code() == Some(2) => self.step = Step::Busy,
            _ => self.step = Step::Failed,
        }
        self.child = None;
        true
    }
}

fn copy(value: &str, font: TextStyle, ink: &str) -> El {
    text(value).font(font).color(color(ink))
}

fn screen(s: &Setup, cx: &mut Cx<Setup>) -> El {
    cx.reduced_motion(cx.system_reduced_motion());
    let (w, h) = SETUP_SIZE;
    let pad = SETUP_PAD;
    let content = w - 2. * pad;
    let busy = s.step == Step::Working;
    let done = matches!(s.step, Step::Done | Step::Running);
    let heading = match s.step {
        Step::Ready if s.remove => "Uninstall OpenIsland?",
        Step::Working if s.remove => "Removing OpenIsland",
        Step::Done if s.remove => "OpenIsland removed",
        Step::Busy if s.remove => "Close OpenIsland first",
        Step::Failed if s.remove => "Could not remove OpenIsland",
        Step::Ready if s.update => "Update OpenIsland",
        Step::Ready => "Install OpenIsland",
        Step::Working => "Installing OpenIsland",
        Step::Done | Step::Running => "OpenIsland is ready",
        Step::Busy => "Close OpenIsland to update",
        Step::Failed => "Installation interrupted",
    };
    let primary = match s.step {
        Step::Ready if s.remove => "Uninstall",
        Step::Working if s.remove => "Removing...",
        Step::Done if s.remove => "Done",
        Step::Ready if s.update => "Update",
        Step::Ready => "Install",
        Step::Working => "Installing...",
        Step::Done => "Launch OpenIsland",
        Step::Running => "Done",
        _ => "Try again",
    };
    let detail = match s.step {
        Step::Ready if s.remove => "This removes the app, command line tool and shortcuts.",
        Step::Working if s.remove => "Removing program files and shortcuts...",
        Step::Done if s.remove => "You can reinstall OpenIsland at any time.",
        Step::Busy if s.remove => "Quit OpenIsland and close the command line tool, then retry.",
        Step::Failed if s.remove => "Check folder permissions and try again.",
        Step::Running => "Quit the running copy before opening the installed one.",
        Step::Done => "Hover at the top of your screen to open the island.",
        Step::Busy => "Choose Quit OpenIsland in Settings, then try again.",
        Step::Failed => "Check available space and folder permissions, then retry.",
        Step::Working => "Setting up your Start menu and shortcuts...",
        _ => concat!(
            "Version ",
            env!("CARGO_PKG_VERSION"),
            "    /    Windows x64    /    Current user"
        ),
    };
    let mut art = el().size(w, SETUP_ART).window_drag();
    if let Some(image) = &s.art {
        art = art.pixels(image.pixels());
    }
    let chip_width = 184.;
    let chip = row()
        .size(chip_width, 38.)
        .absolute((w - chip_width) / 2., 0.)
        .fill(color(BASE))
        .corners([0., 0., CARD, CARD])
        .center()
        .gap(INSET)
        .child(mark())
        .child(matrix_ink("OPENISLAND", 2., color(WHITE)));
    art = art.child(chip);
    for left in [true, false] {
        let x = if left {
            (w - chip_width) / 2. - SHOULDER
        } else {
            (w + chip_width) / 2. - 1.
        };
        art = art.child(shoulder(left, chip_width, color(BASE), Spring::NONE).absolute(x, 0.));
    }
    let close = button("close", "Close setup")
        .absolute(w - 48., 16.)
        .size(SETUP_CLOSE, SETUP_CLOSE)
        .radius(CARD)
        .fill(color(TRACK))
        .disabled(busy)
        .child(
            canvas(
                Shape::new()
                    .stroke([[2., 2.], [12., 12.]], 1.5, color(WHITE))
                    .stroke([[12., 2.], [2., 12.]], 1.5, color(WHITE)),
            )
            .size(SETUP_DOT, SETUP_DOT),
        )
        .on_press_tx(|_: &mut Setup, tx| tx.quit());
    let mut options = col()
        .size(content, 104.)
        .radius(CARD)
        .fill(color(SURFACE))
        .border(1., color(LINE))
        .padding(INNER)
        .gap(INNER);
    let folder = Shape::new().stroke(
        [
            [1., 4.],
            [7., 4.],
            [9., 6.],
            [19., 6.],
            [19., 17.],
            [1., 17.],
            [1., 4.],
        ],
        1.6,
        color(MUTED),
    );
    options = options.child(
        row()
            .size(content - INSET, 43.)
            .items_center()
            .px(INSET)
            .gap(INSET)
            .child(canvas(folder).size(SETUP_ICON, SETUP_ICON))
            .child(copy(
                if s.remove {
                    r"Data folder kept in %LocalAppData%\OpenIsland"
                } else if done {
                    "Start menu  /  OpenIsland"
                } else {
                    r"%LocalAppData%\Programs\OpenIsland"
                },
                BODY,
                WHITE,
            )),
    );
    let switch = el()
        .size(SETUP_SWITCH, SETUP_ICON)
        .radius(CONTROL)
        .fill(color(if s.desktop { ACTION } else { LINE }))
        .motion(SETTLE)
        .child(
            el().absolute(if s.desktop { 19. } else { 3. }, 3.)
                .size(SETUP_DOT, SETUP_DOT)
                .radius(SETUP_DOT / 2.)
                .fill(Color::WHITE)
                .motion(SETTLE),
        );
    options = options.child(if done || s.remove {
        row()
            .size(content - INSET, 43.)
            .items_center()
            .px(INSET)
            .gap(INSET)
            .child(mark())
            .child(copy(
                if s.remove {
                    "Settings, tasks, notes and pinned copies stay on this PC."
                } else {
                    "Toggle the island with Ctrl + Alt + Space"
                },
                BODY,
                WHITE,
            ))
    } else {
        button("desktop", "Desktop shortcut")
            .role("switch")
            .checked(s.desktop)
            .size(content - INSET, 43.)
            .disabled(busy)
            .child(
                row()
                    .w(content - 3. * INSET)
                    .justify_between()
                    .items_center()
                    .child(copy("Add a desktop shortcut", BODY, WHITE))
                    .child(switch),
            )
            .on_press(|s: &mut Setup| s.desktop = !s.desktop)
    });
    let mut actions = row().size(content, 46.).gap(INSET);
    if !done {
        actions = actions.child(
            button("cancel", "Cancel")
                .size(SETUP_CANCEL, SETUP_BUTTON)
                .fill(color(TRACK))
                .disabled(busy)
                .child(copy("Cancel", SETUP_ACTION, WHITE))
                .on_press_tx(|_: &mut Setup, tx| tx.quit()),
        );
    }
    actions = actions.child(
        button("primary", primary)
            .grow(1.)
            .h(SETUP_BUTTON)
            .disabled(busy)
            .fill(color(ACTION))
            .child(copy(primary, SETUP_ACTION, WHITE))
            .on_press_tx(Setup::begin),
    );
    el().size(w, h)
        .radius(OUTER)
        .clip_rounded(OUTER)
        .fill(color(BASE))
        .child(art.absolute(0., 0.))
        .child(close)
        .child(copy(heading, SETUP_TITLE, WHITE).absolute(pad, SETUP_ART))
        .child(copy(detail, BODY, MUTED).absolute(pad, SETUP_ART + 44.))
        .child(options.absolute(pad, SETUP_ART + 82.))
        .child(actions.absolute(pad, h - pad - 46.))
        .child(
            el().absolute(0., 0.)
                .size(w, h)
                .radius(OUTER)
                .border(1., color(LINE)),
        )
}

pub(crate) fn run() {
    let args = env::args().skip(2);
    rune::run_windows_with_args(Default::default(), args, |displays| {
        let position = displays.iter().find(|d| d.primary).map(|d| {
            let center = |extent: u32, points: f32| {
                (extent as i32 - (f64::from(points) * d.scale) as i32).max(0) / 2
            };
            (
                d.position.0 + center(d.size.0, SETUP_SIZE.0),
                d.position.1 + center(d.size.1, SETUP_SIZE.1),
            )
        });
        let spec = AppSpec {
            scenes: &[
                ("desktop", |s: &mut Setup| s.desktop = true),
                ("remove", |s| s.remove = true),
                ("removed", |s| {
                    s.remove = true;
                    s.step = Step::Done;
                }),
                ("locked", |s| {
                    s.remove = true;
                    s.step = Step::Busy;
                }),
                ("working", |s| s.step = Step::Working),
                ("done", |s| s.step = Step::Done),
                ("busy", |s| s.step = Step::Busy),
                ("failed", |s| s.step = Step::Failed),
                ("running", |s| s.step = Step::Running),
                ("update", |s| s.update = true),
            ],
            setup: Some(|s, wake| {
                let bytes = include_bytes!("../../../installer/horizon.png");
                let image = ImageCache::new(wake).load(bytes.as_slice());
                let _ = image.wait();
                s.art = Some(image);
            }),
            poll: Some(Setup::poll),
            on_key: Some(|s, event, tx| {
                if event.key == Key::Escape && s.step != Step::Working {
                    tx.quit();
                    return true;
                }
                false
            }),
            ..AppSpec::new(
                if env::var_os("OI_REMOVE").is_some() {
                    "Uninstall OpenIsland"
                } else {
                    "OpenIsland Setup"
                },
                SETUP_SIZE,
                || {
                    let mut s = Setup {
                        remove: env::var_os("OI_REMOVE").is_some(),
                        ..Setup::default()
                    };
                    if let Some(dir) = env::var_os("OI_DEST") {
                        s.installed = dir.into();
                        s.update = s.installed.join("Uninstall.exe").is_file();
                        s.desktop = s.update
                            && env::var_os("OI_LINK")
                                .is_some_and(|link| PathBuf::from(link).exists());
                    }
                    s
                },
                screen,
            )
        };
        vec![WindowSpec::new("setup", spec).options(WindowOptions {
            position,
            transparent: true,
            borderless: true,
            resizable: false,
            ..Default::default()
        })]
    });
}
