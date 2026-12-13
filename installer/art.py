"""Rebuild the setup artwork with uv run --with numpy --with pillow installer/art.py."""
from pathlib import Path
import numpy as np
from PIL import Image

here = Path(__file__).parent
rng = np.random.default_rng(400)
w, h = 1008, 408
y, x = np.mgrid[0:h, 0:w]
gray = 16 + 40 * (y/h)**2 + rng.normal(0, 5, (h,w))
sky = np.stack([gray, gray, gray+1], axis=-1)
for a, b in rng.integers([0,0], [w,250], (195,2)):
    sky[b:b+2,a:a+2] += rng.uniform(30, 150)
moon = np.hypot(x-w*.54, y-203)
sky[moon < 111] = np.stack([250-0.06*y, 54-0.12*y, 65-0.04*y], axis=-1)[moon<111]
sky += rng.normal(0, 6, (h,w,1))
for i, height in enumerate([190,218,248,285,332]):
    ridge = height + 42*np.sin(x/129+2*i-2)+21*np.sin(x/71+i)
    for scale in [95,52,23,11,5,2]:
        ridge += np.interp(x, np.arange(0,w+scale,scale), rng.normal(0,scale**.67,len(range(0,w+scale,scale))))
    depth = y-ridge
    shade = np.clip(0.58+np.gradient(ridge,axis=1)*.24,0,1)
    brightness = (215-i*21)*np.exp(-depth/65)*shade
    noise = rng.normal(0,28,(h,w))
    screen = (np.sin((x-y)*1.3)+np.cos((x+y)*1.3))*39
    tone = 12 + np.clip(brightness + noise + screen - 28,0,180)
    sky[depth>=0] = tone[depth>=0,None]
sky = 9 + (sky-9)*np.clip((h-y)/100,0,1)[:,:,None]
Image.fromarray(np.uint8(np.clip(sky,0,255))).save(here/'horizon.png',optimize=True)
