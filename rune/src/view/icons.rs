use super::*;
#[derive(Clone, Copy)]
pub(super) enum Icon {
    Cpu,
    Gpu,
    Ram,
    Volume,
    Mute,
    Document,
    Image,
    Video,
    Lyrics,
}
pub(crate) fn has_logo(name: &str) -> bool {
    logo(name, false).is_some()
}
fn logo(name: &str, light: bool) -> Option<&'static rune::Pixels> {
    macro_rules! mark {
        ($file:literal) => {{
            static CACHE: [std::sync::OnceLock<rune::Pixels>; 2] =
                [const { std::sync::OnceLock::new() }; 2];
            CACHE[light as usize].get_or_init(|| {
                let pixels = rune::Pixels::new();
                let ink = if light { 21 } else { 244 };
                let data = include_bytes!(concat!("../../marks/", $file, ".mask"));
                pixels.set(
                    48,
                    48,
                    data.iter()
                        .flat_map(|&alpha| [ink, ink, ink, alpha])
                        .collect(),
                );
                pixels
            })
        }};
    }
    Some(match name {
        "Claude Code" => mark!("claude"),
        "Codex" => mark!("codex"),
        "Gemini CLI" => mark!("gemini"),
        "Grok Build" => mark!("grok"),
        "Cursor Agent" => mark!("cursor"),
        "OpenCode" => mark!("opencode"),
        "Copilot CLI" => mark!("githubcopilot"),
        "Qwen Code" => mark!("qwen"),
        "Kimi CLI" => mark!("kimi"),
        "Cline" => mark!("cline"),
        _ => return None,
    })
}
pub(super) fn harness(s: &Island, name: &str, status: &str) -> El {
    let Some(pixels) = logo(name, s.desk.settings.light) else {
        if s.desk.settings.companions {
            return companion(s, status);
        }
        return text(name.chars().take(2).collect::<String>())
            .font(LABEL)
            .color(s.paint(WHITE))
            .w(INSET * 2.);
    };
    el().size(CONTROL * 2., CONTROL * 2.).pixels(pixels)
}

pub(super) fn icon(kind: Icon, ink: Color) -> El {
    let mut shape = Shape::new();
    match kind {
        Icon::Cpu => {
            shape = shape
                .stroke(
                    [[3., 3.], [13., 3.], [13., 13.], [3., 13.], [3., 3.]],
                    1.4,
                    ink,
                )
                .stroke(
                    [[6., 6.], [10., 6.], [10., 10.], [6., 10.], [6., 6.]],
                    1.2,
                    ink,
                );
            for pos in [5., 8., 11.] {
                shape = shape
                    .stroke([[pos, 1.], [pos, 3.]], 1.2, ink)
                    .stroke([[pos, 13.], [pos, 15.]], 1.2, ink)
                    .stroke([[1., pos], [3., pos]], 1.2, ink)
                    .stroke([[13., pos], [15., pos]], 1.2, ink);
            }
        }
        Icon::Gpu => {
            shape = shape
                .stroke([[1., 2.], [1., 13.]], 1.4, ink)
                .stroke([[1., 4.], [15., 4.], [15., 12.], [1., 12.]], 1.4, ink)
                .stroke([[5., 14.], [11., 14.]], 1.4, ink);
            for center in [5., 11.] {
                shape = shape.stroke(
                    [
                        [center - 1.8, 8.],
                        [center - 1., 6.4],
                        [center + 1., 6.4],
                        [center + 1.8, 8.],
                        [center + 1., 9.6],
                        [center - 1., 9.6],
                        [center - 1.8, 8.],
                    ],
                    1.1,
                    ink,
                );
            }
        }
        Icon::Ram => {
            shape = shape.stroke(
                [[1., 4.], [15., 4.], [15., 11.], [1., 11.], [1., 4.]],
                1.4,
                ink,
            );
            for pos in [4., 8., 12.] {
                shape = shape.stroke([[pos, 6.], [pos, 9.]], 1.7, ink).stroke(
                    [[pos, 11.], [pos, 13.]],
                    1.4,
                    ink,
                );
            }
        }
        Icon::Volume | Icon::Mute => {
            shape = shape.stroke(
                [
                    [1., 6.],
                    [4., 6.],
                    [8., 3.],
                    [8., 13.],
                    [4., 10.],
                    [1., 10.],
                    [1., 6.],
                ],
                1.4,
                ink,
            );
            shape = if matches!(kind, Icon::Mute) {
                shape.stroke([[11., 6.], [15., 10.]], 1.4, ink).stroke(
                    [[11., 10.], [15., 6.]],
                    1.4,
                    ink,
                )
            } else {
                shape
                    .stroke([[10., 6.], [11., 8.], [10., 10.]], 1.3, ink)
                    .stroke([[12., 4.], [14., 6.], [14., 10.], [12., 12.]], 1.3, ink)
            };
        }
        Icon::Document => {
            shape = shape
                .stroke(
                    [
                        [3., 1.],
                        [9., 1.],
                        [13., 5.],
                        [13., 15.],
                        [3., 15.],
                        [3., 1.],
                    ],
                    1.4,
                    ink,
                )
                .stroke([[9., 1.], [9., 5.], [13., 5.]], 1.2, ink)
                .stroke([[5., 8.], [11., 8.]], 1.3, ink)
                .stroke([[5., 11.], [9., 11.]], 1.3, ink)
        }
        Icon::Video => {
            shape = shape
                .stroke(
                    [[2., 3.], [14., 3.], [14., 13.], [2., 13.], [2., 3.]],
                    1.4,
                    ink,
                )
                .fill([[6., 5.], [11., 8.], [6., 11.]], ink)
        }
        Icon::Image => {
            shape = shape
                .stroke(
                    [[1., 3.], [15., 3.], [15., 13.], [1., 13.], [1., 3.]],
                    1.4,
                    ink,
                )
                .stroke(
                    [[1., 12.], [6., 7.], [10., 11.], [12., 9.], [15., 12.]],
                    1.3,
                    ink,
                )
                .stroke([[10., 6.], [12., 6.]], 2., ink)
        }
        Icon::Lyrics => {
            shape = shape
                .stroke([[1., 3.], [15., 3.]], 1.4, ink)
                .stroke([[1., 8.], [11., 8.]], 2., ink)
                .stroke([[1., 13.], [13., 13.]], 1.4, ink)
        }
    }
    canvas(shape).size(16., 16.)
}
