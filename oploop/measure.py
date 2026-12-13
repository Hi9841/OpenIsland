import base64
import io
import ctypes as native
import hashlib
import importlib
import json
import msvcrt
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile
import time

import psutil
from PIL import Image

sys.path.insert(0, 'verify')
Driver = importlib.import_module('desktop-cua').Driver
pdh = native.windll.pdh
ref = native.byref


class Item(native.Structure):
    _fields_ = [('name', native.c_wchar_p), ('status', native.c_ulong), ('value', native.c_double)]


class GPU:
    def __init__(self, pid):
        self.prefix = f'pid_{pid}_'
        self.query = native.c_void_p()
        self.counter = native.c_void_p()
        assert not pdh.PdhOpenQueryW(None, 0, ref(self.query))
        assert not pdh.PdhAddEnglishCounterW(self.query, r'\GPU Engine(*)\Utilization Percentage', 0, ref(self.counter))
        pdh.PdhCollectQueryData(self.query)

    def sample(self):
        size, count = native.c_ulong(), native.c_ulong()
        if pdh.PdhCollectQueryData(self.query):
            return None
        args = self.counter, 0x200, ref(size), ref(count)
        pdh.PdhGetFormattedCounterArrayW(*args, None)
        data = native.create_string_buffer(size.value)
        if pdh.PdhGetFormattedCounterArrayW(*args, data):
            return None
        items = native.cast(data, native.POINTER(Item))[:count.value]
        return max((item.value for item in items if item.status <= 1 and item.name and item.name.startswith(self.prefix)), default=None)


def live(exe, folder, quiet=False):
    prefs = folder / 'OpenIsland'
    prefs.mkdir()
    (prefs / 'preferences.json').write_text(json.dumps(dict(hide_fullscreen=False, hover=False, widget=1, motion=3 if quiet else 0, shortcuts=[0]*6)))
    child = subprocess.Popen([exe], stderr=subprocess.PIPE, env={**os.environ, 'LOCALAPPDATA': str(folder), 'OPENISLAND_PROFILE':'1'}, creationflags=subprocess.CREATE_NO_WINDOW)
    meter = None
    try:
        process = psutil.Process(child.pid)
        for attempt in range(40):
            match = next((win for win in Driver.call('list_windows', {})['windows'] if win['pid'] == child.pid and win['title'] == 'OpenIsland'), None)
            if match:
                break
            assert child.poll() is None, 'Close the existing OpenIsland instance first'
            time.sleep(.15)
        assert match
        driver = Driver(child.pid, match['window_id'], None)
        meter = GPU(child.pid)

        def selected(left):
            state = driver.state(capture=True)
            with Image.open(io.BytesIO(base64.b64decode(state['screenshot_png_b64']))) as frame:
                image = frame.convert('RGB').resize((688,264))
                assert min(image.getpixel((left+16,28))) > 180, f'Tab at {left} is not active'

        def click(left, top):
            state = driver.state(capture=True)
            result = driver.call('click', driver.window | dict(delivery_mode='background', capture_id=state['capture_id'], x=round((left+16)*state['screenshot_width']/688), y=round(top*state['screenshot_width']/688)))
            assert result['delivery']['mode'] == 'background'

        def cpu():
            times = process.cpu_times()
            return times.user + times.system

        time.sleep(4)
        runs = {}
        for mode in (['quiet'] if quiet else ['compact', 'pinned', 'static', 'active']):
            if mode == 'pinned':
                click(328, 17)
                time.sleep(.6)
                click(40, 28)
                time.sleep(1)
                selected(24)
            if mode == 'static':
                click(100, 28)
                time.sleep(.7)
                selected(78)
            samples = []
            meter.sample()
            start = time.perf_counter()
            initial = cpu()
            for index in range(8 if mode == 'active' else 20):
                if mode == 'active':
                    click(40 if index % 2 == 0 else 100, 28)
                time.sleep(.4)
                if mode == 'active':
                    selected(24 if index % 2 == 0 else 78)
                info = process.memory_info()
                samples.append(dict(seconds=time.perf_counter()-start, cpu_s=cpu()-initial, rss=info.rss/2**20, private=info.private/2**20, gpu=meter.sample(), handles=process.num_handles(), threads=process.num_threads()))
            last = samples[-1]
            core = 100*last['cpu_s']/last['seconds']
            values = [row['gpu'] for row in samples if row['gpu'] is not None]
            runs[mode] = dict(core=core, machine=core/psutil.cpu_count(), rss=statistics.median(row['rss'] for row in samples), private=statistics.median(row['private'] for row in samples), gpu=statistics.mean(values) if values else None, samples=samples)
            print(mode, {key:round(value,4) for key,value in runs[mode].items() if isinstance(value,float)},flush=True)
        return runs
    finally:
        if meter:
            pdh.PdhCloseQuery(meter.query)
        if child.poll() is None:
            child.terminate()
        child.wait(5)
        trace = child.stderr.read().decode(errors='replace')
        if 'runs' in locals():
            runs['surface'] = [line.split()[1:] for line in trace.splitlines() if line.startswith('surface ')]


def motion(exe, folder):
    trace = folder / 'trace.jsonl'
    result = subprocess.run([exe, '--script','verify/rune-hover.json','--frames','288','--fps','120','--trace',trace], capture_output=True, creationflags=subprocess.CREATE_NO_WINDOW, check=True, timeout=30)
    message = result.stderr.decode()
    stats = re.search(r'frame cpu mean ([\d.]+) ms p50 ([\d.]+) p95 ([\d.]+) max ([\d.]+)',message)
    assert stats, message
    names, widths = {}, []
    for frame in map(json.loads, trace.read_text(encoding='utf8').splitlines()):
        if 't' not in frame:
            continue
        for item in frame.get('m',[]):
            names[item['id']] = item['nm'].split('/')[-1]
        for row in frame.get('e',[]):
            if names[row[0]] == 'island':
                assert abs(row[2]) < .01 and abs(row[1]+row[3]/2-344)<1
                width = row[3]
        widths.append(width)
    assert len(widths)==288 and widths[0]==246 and max(widths)>=655 and abs(widths[-1]-246)<1
    return dict(zip(['mean','p50','p95','max'],map(float,stats.groups())))


if __name__ == '__main__':
    target, repeats = sys.argv[1:3]
    exe = Path('.release',target,'OpenIsland.exe').resolve(strict=True)
    power = native.create_string_buffer(12)
    assert native.windll.kernel32.GetSystemPowerStatus(power) and power.raw[0] == 1
    with open('oploop/bench.lock','a+b') as lock:
        msvcrt.locking(lock.fileno(),msvcrt.LK_NBLCK,1)
        result = dict(sha256=hashlib.sha256(exe.read_bytes()).hexdigest(),cpus=psutil.cpu_count(),motion=[],live=[])
        output = Path('oploop/results',target+'.json')
        for trial in range(int(repeats)):
            with tempfile.TemporaryDirectory() as temp:
                folder = Path(temp)
                for repeat in range(2):
                    result['motion'].append(motion(exe,folder))
                    print(result['motion'][-1],flush=True)
                trial_result = live(exe,folder)
                with tempfile.TemporaryDirectory() as quiet_folder:
                    idle = live(exe,Path(quiet_folder),quiet=True)
                    trial_result['quiet'] = idle['quiet']
                    trial_result['quiet_surface'] = idle['surface']
                result['live'].append(trial_result)
                output.write_text(json.dumps(result,indent=2))
