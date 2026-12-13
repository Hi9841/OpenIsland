from pathlib import Path
import os
import re
import subprocess
import tempfile

from PIL import Image, ImageChops
from gallery import ROOT, EXE, TARGET, STORIES, THEMES, shot, design_tokens

GOLDENS = ROOT / 'verify/goldens'
PAGES = set('Home Timer Rail Widgets Clips Files Agents Tools Search Settings Layout Alarms Camera Mixer Language Updates'.split())
LIMITS = {'icons.rs': (0,1,0), 'panels.rs': (0,154,2)}
PATTERNS = (r'#[\da-fA-F]{6}',r'\.(?:w|h|size|gap|radius|padding|px|py|mt|mr|ml|mb)\(\d',r'(?:TextStyle|Spring)::new\(')


def tokens(source, limits):
    for pattern, limit in zip(PATTERNS,limits):
        count = len(re.findall(pattern,source))
        assert count <= limit, f'{pattern}: {count} literals, limit {limit}'


def compare(actual, reference):
    assert reference.is_file(), f'Missing reference: {reference}'
    with Image.open(actual) as current, Image.open(reference) as saved:
        assert current.size == saved.size, f'Size changed: {actual}'
        channels = ImageChops.difference(current.convert('RGBA'),saved.convert('RGBA')).split()
        mask = channels[0]
        for channel in channels[1:]:
            mask = ImageChops.lighter(mask,channel)
        fraction = sum(mask.histogram()[6:])/(current.width*current.height)
        assert fraction <= .0005, f'{actual.name}: {fraction:.3%} of pixels changed'


def rejects(operation, *args):
    try:
        operation(*args)
    except AssertionError:
        return
    raise RuntimeError(f'{operation.__name__} missed a deliberate regression')


def coverage(pages, scenes):
    assert pages == PAGES, pages ^ PAGES
    assert scenes == set(STORIES), scenes ^ set(STORIES)


def check(update):
    for args in [['fmt','--check'],['test','--locked'],['clippy','--locked','--all-targets','--','-D','warnings'],['build','--release','--locked']]:
        subprocess.run(['cargo',*args], cwd=ROOT/'rune', check=True,
                       env={**os.environ,'CARGO_TARGET_DIR':str(TARGET)})
    for theme in THEMES:
        colors, radii, motion = design_tokens(theme)
        assert len(colors) >= 8 and radii and motion
    assert design_tokens('dark')[0]['BASE'] != design_tokens('light')[0]['BASE']
    source = ROOT/'rune/src'
    variants = (source/'desktop.rs').read_text(encoding='utf8').split('pub enum Page {')[1].split('}')[0]
    pages = set(re.findall(r'\w+',variants))
    scenes = set(subprocess.check_output([EXE,'--list-scenes'],creationflags=subprocess.CREATE_NO_WINDOW).decode().split()) | {'compact'}
    coverage(pages,scenes)
    rejects(coverage,pages|{'Unmapped'},scenes)
    rejects(coverage,pages,scenes-{'playing'})
    for file in (source/'view').rglob('*.rs'):
        tokens(file.read_text(encoding='utf8'),LIMITS.get(file.name,(0,0,0)))
    for example in ['#123456','.gap(8.)','Spring::new(1.,0.)']:
        rejects(tokens,example,(0,0,0))
    with tempfile.TemporaryDirectory() as folder:
        temp = Path(folder)
        for theme in THEMES:
            for story in ['compact','working','playing','settings','expanded','resources','host','focus','tools','disabled','clock','calendar','copies','sync','timed','unmatched','update']:
                actual = temp/f'{theme}-{story}.png'
                reference = GOLDENS/theme/f'{story}.png'
                shot(story,theme,actual)
                if update:
                    reference.parent.mkdir(parents=True,exist_ok=True)
                    reference.write_bytes(actual.read_bytes())
                compare(actual,reference)
        original = temp/'dark-playing.png'
        repeat = temp/'repeat.png'
        shot('playing','dark',repeat)
        assert original.read_bytes() == repeat.read_bytes(), 'Non-deterministic screenshot'
        rejects(compare,original,temp/'missing.png')
        rejects(compare,original,temp/'light-playing.png')
        with Image.open(original) as image:
            image.crop((0,0,50,50)).save(repeat)
            rejects(compare,repeat,original)
            image.paste('#00ff00',(180,120,320,160))
            image.save(repeat)
            rejects(compare,repeat,original)
    print(f'PASS: {len(pages)} pages, {len(scenes)} scenes, 34 references, repeatability and negative controls')
