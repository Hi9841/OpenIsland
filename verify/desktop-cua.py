import argparse
import base64
import ctypes
from ctypes import wintypes
import json
from pathlib import Path
import re
import subprocess
import time


class Driver:
    def __init__(self, pid, window, screenshots):
        self.window = {"pid": pid, "window_id": window, "session": f"openisland-{pid}"}
        self.screenshots = screenshots

    @staticmethod
    def call(tool, params):
        result = subprocess.run(["cua-driver", "call", tool, json.dumps(params)], capture_output=True, encoding="utf-8")
        if result.returncode != 0:
            raise RuntimeError(result.stderr.strip() or result.stdout.strip() or tool)
        return json.loads(result.stdout)

    def state(self, screenshot=None, capture=False):
        save = screenshot is not None and self.screenshots is not None
        capture = capture or save
        result = self.call("get_window_state", self.window | {"include_screenshot": capture, "max_image_dimension": 0})
        if save:
            (self.screenshots / f"{screenshot}.png").write_bytes(base64.b64decode(result["screenshot_png_b64"]))
        return result

    def perform(self, label, tool="click", **params):
        state = self.state()
        match = re.search(rf'^\s*- \[(\d+)\] \w+ "{re.escape(label)}"(?:\s|$)', state["tree_markdown"], re.MULTILINE)
        if match is None:
            raise RuntimeError(f"Missing control {label!r}:\n{state['tree_markdown']}")
        return self.call(tool, self.window | params | {"element_token": f"{state['snapshot_id']}:{match[1]}"})

    def expect(self, label, screenshot=None):
        for attempt in range(4):
            state = self.state()
            if label in state["tree_markdown"]:
                return self.state(screenshot) if screenshot else state
            time.sleep(0.09)
        raise RuntimeError(f"Missing state {label!r}:\n{state['tree_markdown']}")

    def move(self, position):
        return self.call("move_cursor", {"target": {"kind": "desktop", "display_id": "primary"}, "x": position[0], "y": position[1], "session": self.window["session"]})


def pill_edges(driver):
    for relative_x, relative_y in ((0.08, 0.48), (0.92, 0.48), (0.5, 0.89)):
        driver.expect('Button "Expand OpenIsland"')
        time.sleep(0.2)
        snapshot = driver.state(capture=True)
        driver.call("click", driver.window | {
            "delivery_mode": "background", "capture_id": snapshot["capture_id"],
            "x": round(snapshot["screenshot_width"] * relative_x), "y": round(snapshot["screenshot_height"] * relative_y),
        })
        driver.expect('Button "Collapse OpenIsland"')
        driver.perform("Collapse OpenIsland")


def hover(driver):
    user = ctypes.windll.user32
    user.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    original = wintypes.POINT()
    user.GetCursorPos(ctypes.byref(original))
    window = wintypes.HWND(driver.window["window_id"])
    position = wintypes.POINT()
    bounds = wintypes.RECT()
    window_bounds = driver.state()["window_bounds"]
    center = window_bounds["x"] + window_bounds["width"] // 2
    top = window_bounds["y"]
    away = (center, top + 420)
    results = []
    try:
        for label, x_offset, y_offset in (("center", 0, 14), ("left edge", -119, 18), ("right edge", 119, 18), ("lower edge", 0, 34)):
            driver.move(away)
            start_state = driver.expect("Expand OpenIsland")
            width = start_state["window_bounds"]["width"]
            target = (center + x_offset, top + y_offset)
            payload = {"target": {"kind": "desktop", "display_id": "primary"}, "x": target[0], "y": target[1], "session": driver.window["session"]}
            move = subprocess.Popen(["cua-driver", "call", "move_cursor", json.dumps(payload)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            start = None
            latency = None
            deadline = time.perf_counter() + 1.4
            while time.perf_counter() < deadline:
                user.GetCursorPos(ctypes.byref(position))
                if start is None and abs(position.x - target[0]) <= 2 and abs(position.y - target[1]) <= 2:
                    start = time.perf_counter()
                user.GetWindowRect(window, ctypes.byref(bounds))
                if start is not None and bounds.right - bounds.left > width + 20:
                    latency = round((time.perf_counter() - start) * 1000)
                    break
                time.sleep(0.002)
            if move.wait() != 0:
                raise RuntimeError("CUA Driver could not move the pointer.")
            results.append({"area": label, "expanded_ms": latency})
            if latency is not None:
                driver.expect('Button "Collapse OpenIsland"', f"hover-{label.replace(' ', '-')}")
        return results
    finally:
        driver.move(away)
        driver.expect("Expand OpenIsland")
        driver.move((original.x, original.y))


def controls(driver):
    driver.perform("Expand OpenIsland")
    driver.expect('Button "Play or pause"', "home")
    driver.perform("Customize Home")
    driver.expect('Text "DRAG ONTO HOME"', "customize")
    driver.perform("Clock")
    driver.perform("Done")
    driver.expect('Text "Clock"')
    driver.perform("Clipboard")
    driver.expect("Clipboard history is off.", "clipboard")
    for label in ("Links", "Colors", "Images", "All"):
        driver.perform(label)
    driver.perform("Widgets")
    driver.expect("Notepad", "widgets")
    driver.perform("Start")
    driver.expect('Text "RUNNING"')
    driver.perform("Pause")
    driver.expect('Text "PAUSED"')
    driver.perform("Reset")
    driver.perform("Timer")
    driver.perform("Stopwatch")
    driver.expect('Text "RUNNING"')
    driver.perform("Pause")
    driver.perform("Reset")
    driver.perform("Alarm")
    driver.perform("Alarm time", "set_value", value="23:58")
    driver.perform("Set")
    driver.expect("ALARM 23:58")
    driver.perform("Cancel")
    driver.perform("Utilities")
    driver.expect('Button "Audio"', "utilities")
    driver.perform("Agents")
    driver.expect("LOCAL STATUS", "agents")
    driver.perform("Files")
    driver.expect("File shelf", "files")
    driver.perform("Search and settings")
    driver.perform("Find an installed app", "set_value", value="Calculator")
    driver.expect("Calculator", "search")
    driver.perform("Collapse OpenIsland")
    driver.expect('Button "Expand OpenIsland"', "compact")
    return ["Home and customization", "Clipboard filters", "Focus, stopwatch and alarm", "Utilities and agents", "File shelf", "Launcher search", "Collapse"]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("executable", type=Path)
    parser.add_argument("--screenshots", type=Path)
    parser.add_argument("--physical-hover-only", action="store_true", help="Move the real pointer to measure hover. Use only on a test desktop.")
    parser.add_argument("--edges-only", action="store_true")
    parser.add_argument("--max-hover-ms", type=int)
    args = parser.parse_args()
    if args.screenshots:
        args.screenshots.mkdir(parents=True, exist_ok=True)
    with subprocess.Popen([str(args.executable.resolve(strict=True)), "--verify"]) as app:
        try:
            driver = None
            for attempt in range(12):
                windows = Driver.call("list_windows", {})["windows"]
                window = next((row for row in windows if row["pid"] == app.pid and row["title"] == "OpenIsland"), None)
                if window:
                    driver = Driver(app.pid, window["window_id"], args.screenshots)
                    break
                if app.poll() is not None:
                    raise RuntimeError(f"OpenIsland exited with code {app.returncode}.")
                time.sleep(0.08)
            if driver is None:
                raise RuntimeError("CUA Driver did not find the window.")
            if args.physical_hover_only:
                results = hover(driver)
                print(json.dumps({"hover": results}, indent=2), flush=True)
                if args.max_hover_ms is not None and any(row["expanded_ms"] is None or row["expanded_ms"] > args.max_hover_ms for row in results):
                    raise RuntimeError("An edge failed to open or exceeded the hover limit.")
            elif args.edges_only:
                pill_edges(driver)
                print(json.dumps({"controls": ["Left, right and lower pill edges"]}), flush=True)
            else:
                results = controls(driver)
                pill_edges(driver)
                results.append("Left, right and lower pill edges")
                print(json.dumps({"controls": results}, indent=2), flush=True)
        finally:
            if app.poll() is None:
                app.terminate()


if __name__ == "__main__":
    main()
