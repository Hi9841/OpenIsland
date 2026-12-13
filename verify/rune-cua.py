"""Check the native Rune window without moving the system pointer."""
import ctypes
import importlib
import json
import subprocess
import sys
import time
from ctypes import wintypes
from pathlib import Path

Driver = importlib.import_module("desktop-cua").Driver
user = ctypes.windll.user32
user.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
user.GetForegroundWindow.restype = wintypes.HWND
user.SendMessageW.restype = ctypes.c_ssize_t
SHOULDER = 16
WINDOW_WIDTH = 656 + 2 * SHOULDER


def check_motion(executable, folder):
    script = Path(__file__).with_name("rune-hover.json")
    trace = folder / "motion.jsonl"
    subprocess.run([executable, "--script", script, "--frames", "145", "--trace", trace],
                   creationflags=subprocess.CREATE_NO_WINDOW, check=True, timeout=25)
    names, layout, widths = {}, {}, {}
    with trace.open(encoding="utf-8") as lines:
        for line in lines:
            frame = json.loads(line)
            if "t" not in frame:
                continue
            for item in frame.get("m", []):
                names[item["id"]] = item["nm"].split("/")[-1]
            for row in frame.get("e", []):
                name = names[row[0]]
                layout[name] = row
                if name in ("island", "compact", "frame"):
                    assert abs(row[1] + row[3] / 2 - WINDOW_WIDTH / 2) < 1, f"{name} drifted off center"
                    assert abs(row[2]) < 0.01, f"{name} separated from screen top"
            left, _, width, _ = layout["island"][1:5]
            for name, edge in [("shoulder-left", left - SHOULDER), ("shoulder-right", left + width - 1)]:
                shoulder = layout[name]
                assert abs(shoulder[1] - edge) < .1 and shoulder[2] == 0, (name, frame["t"], shoulder)
            widths[round(frame["t"])] = width

    assert widths[0] == 246 and widths[100] > 246, "Left-edge hover did not open promptly"
    assert min(width for ms, width in widths.items() if 300 <= ms <= 1000) >= 655, "Brief exit collapsed panel"
    assert 246 < widths[1083] < 400 and widths[1350] >= 655, "Re-entry did not reverse collapse"
    assert abs(widths[2100] - 246) < 1, "Shell did not settle"
    subprocess.run([executable, "--scene", "expanded", "--frames", "2", "--trace", folder / "timer.jsonl"],
                   creationflags=subprocess.CREATE_NO_WINDOW, check=True, timeout=25)
    timer = json.loads((folder / "timer.jsonl").read_text().splitlines()[1])
    names = {item["id"]: item["nm"].split("/")[-1] for item in timer["m"]}
    layout = {names[row[0]]: row for row in timer["e"]}
    for parent, child in [("readout", "start"), ("options", "long")]:
        card, control = layout[parent], layout[child]
        inset = control[1] - card[1]
        assert inset == 6 and control[6] == card[6] - inset, f"{child} corners are not concentric"
    print("PASS: virtual hover, brief exit, reversal, centering, nested radii", flush=True)


def check_controls(executable, folder):
    script = folder / "toolbar-input.json"
    tree = folder / "toolbar.json"

    def controls(at):
        subprocess.run([executable, "--scene", "home", "--script", script, "--at", str(at), "--tree", tree],
                       creationflags=subprocess.CREATE_NO_WINDOW, check=True, timeout=20)
        return {node.get("key"): node for node in json.loads(tree.read_text(encoding="utf-8"))["elements"]}

    script.write_text(json.dumps([{"type": "move", "x": left + SHOULDER, "y": top, "t": stamp}
                                  for left, top, stamp in [(541, 28, .1), (571, 28, .64), (600, 28, .75), (310, 180, .92)]]))
    assert "tool-tip" not in controls(.3)
    for stamp, left in [(.55, 490), (.67, 520), (.8, 542)]:
        tip = controls(stamp)["tool-tip"]
        assert abs(tip["rect"][0] - left - SHOULDER) <= 1 and tip["opacity"] == 1
    assert "tool-tip" not in controls(1.0)
    for key, left, top, scale in [("Settings", 571, 28, .97), ("Play", 184, 230, 1.)]:
        script.write_text(json.dumps([{"type": event, "x": left + SHOULDER, "y": top, "t": stamp}
                                      for event, stamp in [("move", .04), ("down", .1), ("up", .34)]]))
        assert abs(controls(.31)[key]["scale"] - scale) < .001, key
    print("PASS: first tooltip delay, immediate transfer and dismissal, enabled and disabled press scale", flush=True)


def check_pages(executable, folder):
    edits = {
        "playing": [{"t":.1,"type":"drag","key":"player-volume","dx":55.5,"dur":.3}],
        "mixing": [{"t":.1,"type":"drag","key":"slider-0","dx":-47,"dur":.3}],
        "copies": [{"t":.1,"type":"tap","key":"More"}],
        "focus": [{"t":.1,"type":"tap","key":"focus-toggle"}],
        "settings": [{"t":.1,"type":"tap","key":"Open on hover"},{"t":.3,"type":"tap","key":"Hide in full screen"}],
        "tools": [{"t":0.1,"type":"tap","key":"pretty"}],
        "layout": [{"t":0.1, "type":"drag", "key":"move-0", "dy":68, "dur":0.3}],
        "alarms": [{"t":0.1,"type":"tap","key":"Set alarm"}],
        "expanded": [{"t":0.1,"type":"tap","key":"input-7"},
                     {"t":0.25,"type":"type","text":"37"},
                     {"t":0.5,"type":"tap","key":"Set"}],
        "widgets": [{"t": 0.1, "type": "tap", "key": "input-2"},
                    {"t": 0.2, "type": "type", "text": "Review draft", "every": 0.01},
                    {"t": 0.5, "type": "key", "name": "Enter"}],
        "search": [{"t": 0.1, "type": "tap", "key": "input-0"},
                   {"t": 0.2, "type": "type", "text": "calc", "every": 0.01}],
        "files": [{"t": 0.1, "drop_files": {"paths": ["example.txt", "second.png"], "at": [100, 114]}}],
    }
    for scene in ["focus","host","playing","unmatched", "mixing", "resources", "copies", "home", "expanded", "rail", "stopwatch", "settings", "light", "widgets", "clipboard", "files", "agents", "tools", "search", "camera", "mixer", "layout", "alarms", "language", "localized"]:
        tree = folder / f"{scene}.json"
        args = [executable, "--scene", scene, "--tree", tree, "--scale", "1"]
        if scene in edits:
            script = folder / f"{scene}-input.json"
            script.write_text(json.dumps(edits[scene]), encoding="utf-8")
            args.extend(["--script", script, "--at", "0.9"])
        subprocess.run(args, creationflags=subprocess.CREATE_NO_WINDOW, check=True, timeout=20)
        snapshot = json.loads(tree.read_text(encoding="utf-8"))
        assert not snapshot["warnings"], (scene, snapshot["warnings"])
        nodes = {node.get("key"): node for node in snapshot["elements"]}
        bounds = [SHOULDER + 61, 0, 534, 60] if scene == "rail" else [SHOULDER, 0, 656, 264]
        assert nodes["island"]["rect"] == bounds, scene
        if scene != "rail":
            toolbar = {node.get("key"): node for node in snapshot["elements"]
                       if "/panel/" in node["path"] and "/page-" not in node["path"]}
            for group in [["Home", "Timer", "Widgets", "Clipboard", "Files", "Agents", "Tools"],
                          ["Search", "Settings", "pin", "collapse"]]:
                previous = None
                for key in group:
                    left, top, width, height = toolbar[key]["rect"]
                    assert abs(top + height / 2 - 28) <= 1, (scene, key)
                    assert previous is None or abs(left - previous) <= 1, (scene, key)
                    previous = left + width
        for element in snapshot["elements"]:
            if not element["focusable"]:
                continue
            left, top, width, height = element["rect"]
            assert bounds[0] + 12 <= left and left + width <= bounds[0] + bounds[2] - 12, (scene, element)
            assert 12 <= top and top + height <= bounds[3] - 12, (scene, element)
        if scene == "unmatched":
            content = str(snapshot["accessibility"])
            assert "We couldn't find lyrics for this one" in content
            assert all(word not in content for word in ("Stale", "LRCLIB", "Load lyrics", "Open lyrics"))
        if scene == "playing":
            assert "75%" in str(snapshot["accessibility"]) and "player-mute" in nodes
        if scene == "host":
            actions = {node.get("key") for node in snapshot["elements"]
                       if "/page-Agents/" in node["path"] and node["focusable"]}
            assert actions == {"review-0", "review-1", "review-2"}, actions
        if scene == "mixing":
            assert "25%" in str(snapshot["accessibility"]) and "slider-3" in nodes
        if scene == "copies":
            assert "copy-4" in nodes and "copy-0" not in nodes
        if scene == "resources":
            assert all(label in str(snapshot["accessibility"]) for label in ("CPU", "GPU", "RAM"))
        if scene == "focus":
            assert "Pause" in str(nodes["focus-toggle"]), nodes["focus-toggle"]
        if scene == "settings":
            def switches(node):
                if isinstance(node, list):
                    for item in node:
                        yield from switches(item)
                elif isinstance(node, dict):
                    if node.get("role") == "switch":
                        yield node["key"], node["states"]
                    yield from switches(node.get("children", []))
            states = dict(switches(snapshot["accessibility"]))
            for key in ["Open on hover", "Hide in full screen"]:
                assert "unchecked" in states[key], states
        if scene == "tools":
            assert "46 bytes" in str(snapshot["accessibility"]), snapshot["accessibility"]
        if scene == "widgets":
            assert "task-0" in nodes and "Review draft" in str(nodes["task-0"]), nodes.keys()
        if scene == "layout":
            assert nodes["move-1"]["rect"][1] < nodes["move-2"]["rect"][1] < nodes["move-0"]["rect"][1], "Widget drag failed"
        if scene == "alarms":
            assert "cancel-0" in nodes, "Alarm missing"
        if scene == "expanded":
            assert "37:00" in str(snapshot["accessibility"]), "Custom countdown missing"
        if scene == "localized":
            assert "בית" in str(snapshot["accessibility"]), "Missing Hebrew navigation"
        if scene == "search":
            assert "Calculator" in str(nodes["app-0"]) and "app-1" not in nodes, nodes.keys()
        if scene == "files":
            assert "file-0" in nodes and "file-1" in nodes, nodes.keys()
    for scene, key in [("playing","track-title"), ("mixing","channel-name-0")]:
        script = folder / f"{scene}-detail.json"
        output = folder / f"{scene}-detail-tree.json"
        events = [{"type":"tap", "key":key, "t":0.1}]
        for opened in [True, False]:
            script.write_text(json.dumps(events), encoding="utf8")
            subprocess.run([executable, "--scene", scene, "--script", script, "--at", "1.1",
                            "--tree", output], check=True, timeout=20, creationflags=subprocess.CREATE_NO_WINDOW)
            keys = {item.get("key") for item in json.loads(output.read_text(encoding="utf8"))["elements"]}
            assert ("full-label" in keys) == opened and (key in keys) != opened, (scene, keys)
            events.append({"type":"tap", "key":"Back", "t":0.65})
    print("PASS: agent labels are static, track and mixer labels open and return", flush=True)
    print("PASS: 25 Rune layouts, task submission, file drop, search filtering", flush=True)


def check(executable, folder):
    folder.mkdir(parents=True, exist_ok=True)
    check_motion(executable.resolve(strict=True), folder)
    check_controls(executable.resolve(strict=True), folder)
    check_pages(executable.resolve(strict=True), folder)
    with subprocess.Popen([str(executable.resolve(strict=True)), "--verify"],
                          creationflags=subprocess.CREATE_NO_WINDOW) as proc:
        try:
            def background():
                pid = wintypes.DWORD()
                user.GetWindowThreadProcessId(wintypes.HWND(user.GetForegroundWindow()), ctypes.byref(pid))
                assert pid.value != proc.pid, "Rune took keyboard focus"

            def wait(seconds):
                until = time.monotonic() + seconds
                while time.monotonic() < until:
                    background()
                    time.sleep(0.01)

            for _ in range(40):
                background()
                windows = Driver.call("list_windows", {})["windows"]
                window = next((w for w in windows if w["pid"] == proc.pid and w["title"] == "OpenIsland"), None)
                if window:
                    break
                if proc.poll() is not None:
                    raise RuntimeError(f"Early exit {proc.returncode}")
                wait(0.1)
            else:
                raise RuntimeError("No visible Rune overlay")
            handle = wintypes.HWND(window["window_id"])
            driver = Driver(proc.pid, window["window_id"], folder)
            style = user.GetWindowLongW(handle, -20)
            assert style & 0x08000000 and style & 8, "Expected WS_EX_NOACTIVATE and WS_EX_TOPMOST"
            wait(0.5)
            driver.state()
            wait(0.25)
            assert user.GetWindowLongW(handle, -20) & 16, "Native drop target not installed"

            def hit(x, y):
                bounds = wintypes.RECT()
                assert user.GetWindowRect(handle, ctypes.byref(bounds))
                assert bounds.top == 0, f"Island starts at y={bounds.top}"
                sx = bounds.left + round((x + SHOULDER) * (bounds.right - bounds.left) / WINDOW_WIDTH)
                sy = bounds.top + round(y * (bounds.right - bounds.left) / WINDOW_WIDTH)
                return user.SendMessageW(handle, 0x84, 0, (sx & 65535) | ((sy & 65535) << 16))

            def click(x, y):
                state = driver.state(capture=True)
                result = driver.call("click", driver.window | {
                    "delivery_mode": "background", "capture_id": state["capture_id"],
                    "x": round((x + SHOULDER) * state["screenshot_width"] / WINDOW_WIDTH),
                    "y": round(y * state["screenshot_width"] / WINDOW_WIDTH)})
                assert result["delivery"]["mode"] == "background"
                background()
                wait(0.12)

            def capture(name, ready=None):
                deadline = time.monotonic() + 2.5
                while True:
                    driver.state(name)
                    data = subprocess.check_output([
                        "ffmpeg", "-v", "error", "-i", str(folder / (name + ".png")),
                        "-vf", f"scale={WINDOW_WIDTH}:-1,pad={WINDOW_WIDTH}:264:0:0,crop=656:264:{SHOULDER}:0",
                        "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
                    background()
                    if ready is None or ready(data):
                        return data
                    if time.monotonic() >= deadline:
                        raise AssertionError(f"Did not reach {name}; inspect {folder / (name + '.png')}")
                    wait(0.08)

            def pixel(data, x, y):
                at = (656 * y + x) * 3
                return tuple(data[at:at+3])

            def display(data):
                return b"".join(data[i*1968+210:i*1968+780] for i in range(100, 155))

            def panel_open(data):
                return hit(20, 100) == 1 and pixel(data, 38, 228)[0] > 155

            def split_text(data):
                return b"".join(data[i*1968+1008:i*1968+1380] for i in range(90, 190))

            def rail_visible(data):
                return hit(328, 0) == 1 and hit(328, 64) == -1 and pixel(data, 80, 30)[0] > 155

            def rail_digits(data):
                return b"".join(data[row*1968+360:row*1968+624] for row in range(18, 42))

            assert hit(20, 100) == -1, "Transparent area blocks input"
            assert all(hit(x, y) == 1 for x, y in [(207, 0), (449, 0), (328, 0), (207, 19), (449, 19), (328, 36)])
            def surface_height():
                bounds = wintypes.RECT()
                assert user.GetWindowRect(handle, ctypes.byref(bounds))
                return round((bounds.bottom-bounds.top)*WINDOW_WIDTH/(bounds.right-bounds.left))

            assert abs(surface_height()-40) <= 1, surface_height()
            capture("compact")

            def hover_at(x, y):
                bounds = wintypes.RECT()
                assert user.GetWindowRect(handle, ctypes.byref(bounds))
                scale = (bounds.right-bounds.left)/WINDOW_WIDTH
                point = round(x*scale) | (round(y*scale) << 16)
                assert user.PostMessageW(handle, 0x200, 0, point)

            hover_at(344, 16)
            wait(.15)
            hover_at(10, 16)
            assert user.PostMessageW(handle, 0x2A3, 0, 0)
            wait(4.5)
            assert abs(surface_height()-40) <= 1
            started = time.perf_counter()
            hover_at(342, 16)
            while hit(44, 100) != 1 and time.perf_counter()-started < .25:
                wait(.004)
            elapsed = time.perf_counter()-started
            assert elapsed < .25 and hit(44, 100) == 1, f"Cold hover took {elapsed:.3f}s"
            print(f"PASS: post-idle panel hit-test ready in {elapsed*1000:.0f} ms", flush=True)
            hover_at(10, 16)
            assert user.PostMessageW(handle, 0x2A3, 0, 0)
            wait(1)
            assert abs(surface_height()-40) <= 1
            click(328, 0)
            capture("home", lambda data: hit(20, 100) == 1 and min(pixel(data, 24, 28)) > 210)
            assert abs(surface_height()-264) <= 1, surface_height()
            assert hit(-8, 18) == hit(664, 18) == -1, "Transparent shoulder margins block input"
            for name, center, edge in [("widgets", 163, 136), ("clipboard", 236, 206), ("files", 300, 285),
                                       ("agents", 357, 335), ("tools", 413, 396), ("search", 541, 531), ("settings", 571, 562)]:
                click(center, 28)
                capture(name, lambda data: min(pixel(data, edge, 28)) > 210)
            click(228, 100)
            capture("light", lambda data: min(pixel(data, 328, 150)) > 200)
            click(402, 230)
            capture("reset", lambda data: max(pixel(data, 328, 150)) < 25)
            click(101, 28)
            expanded = capture("expanded", lambda data: panel_open(data) and min(pixel(data, 350, 173)) > 210)
            click(408, 143)
            short = capture("short", lambda data: min(pixel(data, 350, 143)) > 210 and display(data) != display(expanded))
            click(112, 229)
            wait(1)
            capture("running", lambda data: panel_open(data) and display(data) != display(short))
            click(112, 229)
            paused = capture("paused", panel_open)
            wait(1.1)
            assert display(capture("still")) == display(paused), "Paused clock advanced"
            click(272, 229)
            rail = capture("rail", rail_visible)
            assert all(max(pixel(rail, column, row)) < 20 for column in range(100, 550, 15)
                       for row in range(50, 58)), "Unexpected line under the rail"
            click(91, 30)
            capture("rail-running", lambda data: rail_visible(data) and rail_digits(data) != rail_digits(rail))
            click(91, 30)
            rest = capture("rail-paused", rail_visible)
            wait(1.1)
            assert rail_digits(capture("rail-still")) == rail_digits(rest), "Rail did not pause"
            click(328, 30)
            capture("rail-tasks", lambda data: hit(20, 100) == 1 and min(pixel(data, 136, 28)) > 210)
            click(101, 28)
            capture("return-timer", panel_open)
            click(272, 229)
            capture("return-rail", rail_visible)
            click(163, 30)
            capture("rail-expanded", lambda data: panel_open(data) and min(pixel(data, 350, 143)) > 210)
            print("PASS: rail edges, no underline, resume, pause, tasks, return to timer", flush=True)
            click(572, 148)
            watch = capture("stopwatch", lambda data: min(pixel(data, 518, 148)) > 210 and display(data) != display(paused))
            click(112, 229)
            wait(1)
            capture("elapsed", lambda data: panel_open(data) and display(data) != display(watch))
            click(400, 229)
            capture("split", lambda data: panel_open(data) and split_text(data) != split_text(watch))
            click(628, 28)
            capture("collapsed", lambda data: hit(20, 100) == -1 and hit(328, 0) == 1)
            wait(.6)
            assert abs(surface_height()-40) <= 1, surface_height()
            click(328, 18)
            capture("reopened", panel_open)
            click(571, 28)
            capture("quit", lambda data: min(pixel(data, 562, 28)) > 210)
            click(556, 229)
            assert proc.wait(timeout=4) == 0
            print("PASS: top row, no activation, all nine tabs, themes, click-through, preset, countdown, pause, stopwatch, split, collapse, reopen, quit")
        finally:
            if proc.poll() is None:
                proc.terminate()


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]))
