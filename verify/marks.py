from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from urllib.request import urlopen
from io import BytesIO
from PIL import Image
from resvg_py import svg_to_bytes

folder = Path(__file__).resolve().parents[1] / "rune/marks"
folder.mkdir(exist_ok=True)
def render(name):
    url = "https://raw.githubusercontent.com/lobehub/lobe-icons/master/packages/static-svg/icons/" + name + ".svg"
    with urlopen(url, timeout=15) as response:
        svg = response.read().decode("utf8")
    png = svg_to_bytes(svg_string=svg.replace("currentColor", "black"),width=48,height=48)
    alpha = Image.open(BytesIO(png)).convert("RGBA").getchannel("A")
    assert alpha.size == (48,48) and alpha.getextrema() == (0,255)
    (folder / (name+".mask")).write_bytes(alpha.tobytes())
    print(name)
with ThreadPoolExecutor(5) as pool:
    list(pool.map(render, "codex claude gemini grok cursor opencode githubcopilot qwen kimi cline".split()))
