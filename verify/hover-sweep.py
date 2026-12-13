import json
import subprocess
import sys
from pathlib import Path

exe = Path(sys.argv[1]).resolve(strict=True)
folder = Path(sys.argv[2]).resolve()
folder.mkdir(parents=True, exist_ok=True)
scenes = "home playing sync unmatched timed clock calendar focus host resources mixing copies expanded stopwatch rail light settings layout alarms language localized camera mixer clipboard files agents widgets tools search update".split()
count = 0
for scene in scenes:
    tree = folder / f"{scene}.json"
    script = folder / f"{scene}-hover.json"
    trace = folder / f"{scene}.jsonl"
    args = [exe, "--scene", scene, "--scale", "1"]
    def run(*options):
        subprocess.run([*args, *options], check=True, capture_output=True, timeout=30,
                       creationflags=subprocess.CREATE_NO_WINDOW)
    run("--tree", tree)
    snapshot = json.loads(tree.read_text(encoding="utf-8"))
    assert not snapshot["warnings"], (scene, snapshot["warnings"])
    events = []
    for element in snapshot["elements"]:
        if not element["focusable"] or element["inert"]:
            continue
        left, top, width, height = element["rect"]
        assert width > 0 and height > 0, (scene, element["path"])
        for fraction in (.06, .5, .94):
            events.append(dict(type="move", x=left+width*fraction, y=top+height/2, t=(len(events)+1)/20))
        count += 1
    script.write_text(json.dumps(events), encoding="utf-8")
    run("--script", script, "--frames", str(6 * len(events)+30), "--fps", "120", "--trace", trace,
        "--tree", tree, "--snap", folder / f"{scene}.png")
    result = json.loads(tree.read_text(encoding="utf-8"))
    assert not result["warnings"], (scene, result["warnings"])
    names = {}
    frames = 0
    for line in trace.read_text(encoding="utf-8").splitlines():
        frame = json.loads(line)
        if "t" not in frame:
            continue
        frames += 1
        for item in frame.get("m", []):
            names[item["id"]] = item["nm"].split("/")[-1]
        for row in frame.get("e", []):
            if names[row[0]] == "island":
                assert abs(row[2]) < .01 and abs(row[1]+row[3]/2-344) < 1, scene
    assert frames >= 6 * len(events), (scene, frames)
    print(scene, len(events)//3, flush=True)
print(f"PASS: {len(scenes)} scenes, {count} focusable instances, {3*count} virtual pointer positions")
