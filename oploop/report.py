import json
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parent / 'results'
MODES = ['quiet','compact','static','pinned','active']


def numbers(rows):
    return [round(method(rows),4) for method in (median,min,max)]


def playback():
    runs = json.loads((ROOT/'meter-pixels.json').read_text())
    assert len(runs) == 16 and all(row['playing'] for row in runs)
    pairs = [{row['build']:row for row in runs[index:index+2]} for index in range(0,len(runs),2)]
    for key in ['core','gpu']:
        assert sum(pair['meter'][key] > pair['pixels'][key] for pair in pairs) >= 7
    result = {}
    for build in ['meter','pixels']:
        group = [pair[build] for pair in pairs]
        assert len({row['sha256'] for row in group}) == 1
        result[build] = {key:numbers([sample[key] for sample in group]) for key in ['core','gpu','rss']}
        frames = [sample['frames'][1:] for sample in group]
        result[build]['approx_submits_per_second'] = numbers([(int(trace[-1][0])-int(trace[0][0]))/(2*(len(trace)-1)) for trace in frames])
    assert result['pixels']['core'][0] < result['meter']['core'][0]*.9
    return result


def live(build):
    data = json.loads((ROOT/f'{build}.json').read_text())
    runs = data['live']
    assert len(runs) >= 3 and len(data['motion']) == 2*len(runs)
    assert all(row['p95'] < 1000/120 for row in data['motion'])
    result = {'sha256':data['sha256'],'hover_p95_ms':numbers([row['p95'] for row in data['motion']])}
    for mode in MODES:
        group = [trial[mode] for trial in runs]
        assert all(len(row['samples']) == (8 if mode=='active' else 20) for row in group)
        result[mode] = {key:numbers([row[key] for row in group]) for key in ['machine','core','gpu','rss','private']}
        result[mode]['peak_rss'] = max(sample['rss'] for row in group for sample in row['samples'])
    attempts = []
    for trial in runs:
        frames = trial['surface']
        assert frames and trial['quiet_surface'] and all(row[2]=='0' for row in frames+trial['quiet_surface'])
        result.setdefault('compact_media',[]).append(sorted({row[4] for row in frames[2:6]}))
        result.setdefault('home_media',[]).append(sorted({row[4] for row in frames[8:12]}))
        assert all(row[3]=='true' for row in frames[14:17]), 'Timer panel was closed'
        attempts.append((int(frames[16][1])-int(frames[14][1]))/4)
    result['static_redraws_per_second_estimate'] = attempts
    for mode in ['compact','pinned']:
        flags = result['compact_media' if mode == 'compact' else 'home_media']
        if len({str(flag) for flag in flags}) > 1:
            result[mode]['per_run'] = [dict(playing=flag,machine=trial[mode]['machine'],rss=trial[mode]['rss'],gpu=trial[mode]['gpu']) for flag,trial in zip(flags,runs)]
    return result


if __name__ == '__main__':
    summary = {'paired':playback(),'pixels':live('pixels'),'heartbeat':live('heartbeat')}
    before,after = summary['pixels'],summary['heartbeat']
    for mode in MODES:
        assert after[mode]['machine'][0] <= before[mode]['machine'][0]+.1,mode
        assert after[mode]['rss'][0] <= before[mode]['rss'][0]+10,mode
    key = 'static_redraws_per_second_estimate'
    assert max(after[key]) < min(before[key])*.2, (before[key],after[key])
    (ROOT/'summary.json').write_text(json.dumps(summary,indent=2))
    for mode in MODES:
        print(mode,after[mode])
    print('Estimated static attempts/s:',before[key],after[key])
    print('Hover p95 ms:',after['hover_p95_ms'])
