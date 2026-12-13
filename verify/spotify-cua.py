"""Run with Spotify paused on a synced track. The lyrics pane should stay as it was."""
import importlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

Driver = importlib.import_module("desktop-cua").Driver
exe = Path(sys.argv[1]).resolve()
folder = Path(sys.argv[2]).resolve()
folder.mkdir(exist_ok=True, parents=True)
windows = Driver.call("list_windows", {})["windows"]
player = next(win for win in windows if win["pid"] == int(sys.argv[3]) and win["window_id"] == int(sys.argv[4]))
spotify = Driver(player["pid"], player["window_id"], None)


def selected():
    tree = spotify.state()["tree_markdown"].split('Group "Now playing bar"')[1]
    assert 'Button "Lyrics" [selected=' in tree
    return 'Button "Lyrics" [selected=true' in tree


before = selected()
with tempfile.TemporaryDirectory(dir=folder) as tmp:
    root = Path(tmp) / 'OpenIsland'
    root.mkdir()
    (root / 'preferences.json').write_text(json.dumps({'shortcuts': [0]*6, 'hover': False, 'hide_fullscreen': False}))
    proc = subprocess.Popen([exe], env={**os.environ, 'LOCALAPPDATA': tmp}, creationflags=subprocess.CREATE_NO_WINDOW)
    try:
        for attempt in range(40):
            target = next((window for window in Driver.call('list_windows', {})['windows'] if window['pid'] == proc.pid and window['title'] == 'OpenIsland'), None)
            if target:
                break
            assert proc.poll() is None
            time.sleep(.12)
        driver = Driver(proc.pid, target['window_id'], folder)

        def click(left, top):
            state = driver.state(capture=True)
            result = driver.call('click', driver.window | {'delivery_mode': 'background', 'capture_id': state['capture_id'], 'x': round((left+16)*state['screenshot_width']/688), 'y': round(top*state['screenshot_width']/688)})
            assert result['delivery']['mode'] == 'background'
            time.sleep(.55)

        time.sleep(1)
        click(328, 17)
        click(40, 28)
        time.sleep(2)
        driver.state('source-check')
        assert selected() == before, 'Automatic sync changed Spotify lyrics visibility'
        click(570, 28)
        click(554, 229)
        assert proc.wait(timeout=4) == 0
        print('PASS: Automatic lookup preserved the Spotify lyrics pane')
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait()
