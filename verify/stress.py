"""Build a temporary Rune fixture app and export its snapshots as standalone HTML."""
import base64
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

from gallery import ROOT, STORIES, TARGET

MODES = ("demo", "worst", "empty", "one", "large")
LAYOUTS = {"native": (688, 264), "narrow": (320, 264), "wide": (2560, 264)}
OUTPUT = ROOT / "prototypes/stress.html"


def build(folder):
    shutil.copytree(ROOT / "rune", folder / "rune", ignore=shutil.ignore_patterns("target"))
    (folder / "installer").mkdir()
    shutil.copyfile(ROOT / "installer/horizon.png", folder / "installer/horizon.png")
    shutil.copyfile(ROOT / "installer/setup.ico", folder / "installer/setup.ico")
    src = folder / "rune/src"
    (src / "stress.rs").write_text(
        (ROOT / "verify/stress-fixtures.rs").read_text(encoding="utf-8-sig"), encoding="utf8"
    )
    main = src / "main.rs"
    pattern = r'^            \("([\w-]+)", (\|\w+\|.*?)\),\n(?=^            \("|^        \],)'
    def wrap(match):
        scene, callback = match.groups()
        callback = re.sub(r'^\|(\w+)\|', r'|\1: &mut Island|', callback)
        return (
            f'            ("{scene}", |state| {{\n'
            f'                ({callback})(state);\n'
            f'                stress::apply(state, "{scene}");\n'
            '            }),\n'
        )

    source, count = re.subn(pattern, wrap, main.read_text(encoding="utf8"), flags=re.M | re.S)
    if count != len(STORIES) - 1:
        raise RuntimeError(f"Expected {len(STORIES) - 1} named scenes, got {count}")
    main.write_text(source.replace("mod agents;", "mod agents;\nmod stress;"), encoding="utf8")
    manifest = folder / "rune/Cargo.toml"
    manifest.write_text(
        manifest.read_text(encoding="utf8").replace('default-run = "openisland"', 'default-run = "openisland-stress"')
        + '\n[[bin]]\nname = "openisland-stress"\npath = "src/main.rs"\n',
        encoding="utf8",
    )
    subprocess.run(
        ["cargo", "build", "--offline", "--locked", "--release", "--bin", "openisland-stress",
         "--manifest-path", manifest, "--target-dir", TARGET],
        check=True,
    )
    return TARGET / "release/openisland-stress.exe"


def snapshot(exe, folder, case):
    scene, mode, theme, layout = case
    key = "/".join(case)
    path = folder / ("-".join(case) + ".png")
    width, height = LAYOUTS[layout]
    args = [] if scene == "compact" else ["--scene", "settings" if scene == "light" and theme == "dark" else scene]
    subprocess.run(
        [exe, *args, "--scale", "1", "--size", f"{width}x{height}", "--snap", path],
        env=dict(os.environ, OPENISLAND_STRESS=mode, OPENISLAND_THEME=theme),
        creationflags=subprocess.CREATE_NO_WINDOW, check=True, timeout=45,
    )
    return key, base64.b64encode(path.read_bytes()).decode("ascii")


def main():
    with tempfile.TemporaryDirectory(prefix="openisland-stress-") as tmp:
        folder = Path(tmp)
        exe = build(folder)
        cases = [(scene, mode, theme, layout)
                 for scene in STORIES for mode in MODES for theme in ("dark", "light")
                 for layout in LAYOUTS if layout == "native" or mode in ("demo", "worst")]
        with ThreadPoolExecutor(max_workers=4) as pool:
            images = dict(pool.map(lambda case: snapshot(exe, folder, case), cases))
        template = (ROOT / "verify/stress-template.html").read_text(encoding="utf8")
        OUTPUT.write_text(template.replace("__SNAPSHOTS__", json.dumps(images)), encoding="utf8")
        print(f"{len(images)} Rune snapshots in {OUTPUT}")


if __name__ == "__main__":
    main()
