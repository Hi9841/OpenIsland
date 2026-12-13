from measure import GPU, Path, hashlib, json, msvcrt, native, os, pdh, psutil, subprocess, sys, tempfile, time


def sample(target):
    exe = Path('.release',target,'OpenIsland.exe').resolve(strict=True)
    with tempfile.TemporaryDirectory() as folder:
        prefs = Path(folder)/'OpenIsland'
        agents = prefs/'agents'
        agents.mkdir(parents=True)
        (agents/'fixture.json').write_text(json.dumps(dict(Provider='Goose',State='Working')))
        (prefs/'preferences.json').write_text(json.dumps(dict(hide_fullscreen=False,hover=False,shortcuts=[0]*6,widget=1)))
        child = subprocess.Popen([exe], stderr=subprocess.PIPE,env={**os.environ,'LOCALAPPDATA':folder,'OPENISLAND_PROFILE':'1'},creationflags=subprocess.CREATE_NO_WINDOW)
        meter = None
        try:
            process = psutil.Process(child.pid)
            time.sleep(4)
            assert child.poll() is None
            meter = GPU(child.pid)
            process.cpu_percent()
            time.sleep(5)
            core = process.cpu_percent()
            gpu = meter.sample()
            assert gpu is not None and child.poll() is None
            row = dict(build=target,core=core,gpu=gpu,rss=process.memory_info().rss/2**20,sha256=hashlib.sha256(exe.read_bytes()).hexdigest())
        finally:
            if meter:
                pdh.PdhCloseQuery(meter.query)
            if child.poll() is None:
                child.terminate()
            child.wait(5)
            log = child.stderr.read().decode(errors="replace")
        frames = [line.split()[1:] for line in log.splitlines() if line.startswith('surface ')]
        assert len(frames) >= 3 and all(frame[2] == '0' and frame[3] == 'false' for frame in frames)
        row['frames'] = frames
        row['playing'] = all(frame[4] == 'true' for frame in frames[1:])
        assert all(frame[5] == 'true' for frame in frames[1:])
        return row


if __name__ == '__main__':
    first,second,count = sys.argv[1:4]
    power = native.create_string_buffer(12)
    assert native.windll.kernel32.GetSystemPowerStatus(power) and power.raw[0] == 1
    with open('oploop/bench.lock','a+b') as lock:
        msvcrt.locking(lock.fileno(),msvcrt.LK_NBLCK,1)
        rows = []
        for index in range(int(count)):
            for build in ([second,first] if index%2 else [first,second]):
                row = sample(build)
                rows.append(row)
                print(index,build,row['core'],round(row['gpu'],3),flush=True)
                Path(f'oploop/results/{first}-{second}.json').write_text(json.dumps(rows,indent=2))
