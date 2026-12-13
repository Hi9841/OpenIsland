"""Draw the DESIGN.md panel guides on saved native Rune screenshots."""
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw


SOURCE = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".release/clock/hover-sweep")
if not SOURCE.is_dir():
    raise SystemExit(f"Missing hover sweep: {SOURCE}")
OUTPUT = Path(".gridlines/clock-audit")
OUTPUT.mkdir(parents=True, exist_ok=True)
report = ["# OpenIsland gridlines", "", "Native hover-sweep captures at scale 1. Measurements use layout rectangles.", "",
          "| Scene | Panel width | Full-width row box misses (left/right inset in px) |",
          "| --- | ---: | --- |"]

for tree_path in sorted(SOURCE.glob("*.json")):
    snapshot = tree_path.with_suffix(".png")
    if not snapshot.exists():
        continue
    tree = json.loads(tree_path.read_text(encoding="utf-8-sig"))
    panel = next((item for item in tree["elements"] if item.get("key") == "panel"), None)
    with Image.open(snapshot) as source:
        image = source.convert("RGBA")
    misses = []
    width_label = "Compact"
    if panel:
        x, y, width, height = panel["rect"]
        width_label = f"{width:g}"
        overlay = Image.new("RGBA", image.size)
        draw = ImageDraw.Draw(overlay)
        for inset, color in ((12, (255, 90, 105, 210)), (26, (90, 170, 255, 210))):
            for guide_x in (x + inset, x + width - inset):
                for dash_y in range(round(y), round(y + height), 10):
                    draw.line((guide_x, dash_y, guide_x, min(dash_y + 5, y + height)), fill=color)
        image = Image.alpha_composite(image, overlay)
        for item in tree["elements"]:
            if item["path"].rsplit("/", 1)[0] != panel["path"]:
                continue
            left, top, row_width, _ = item["rect"]
            right = x + width - left - row_width
            if row_width >= width - 48 and (abs(left - x - 12) > 1 or abs(right - 12) > 1):
                misses.append(f"y={top:g} ({left - x:g}/{right:g})")
    image.save(OUTPUT / snapshot.name)
    result = ", ".join(misses) or ("None detected" if panel else "No panel")
    report.append(f"| [{tree_path.stem}]({OUTPUT.as_posix()}/{snapshot.name}) | {width_label} | {result} |")

if len(report) == 5:
    raise SystemExit("No paired screenshots and trees")
report.extend(["", "Red marks the 12px box inset. Blue marks the 26px text inset.",
               "Images are in `.gridlines/clock-audit/`.",
               "", "The table checks direct, near-full-width panel rows. It does not measure glyph ink, card interiors, icon centres or partial-width controls.",
               "The captures use native scene dimensions. Alternate widths, setup, and interactive states absent from the sweep were not checked."])
Path("GRIDLINES.md").write_text("\n".join(report) + "\n", encoding="utf-8")
