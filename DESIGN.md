# Design policy

## Layout lines

Use `verify/rune-cua.py` to check the Rune layout trees, hover trace and native screenshots. At y=0, two concave 16px arcs join the screen edge to the shell. They follow the shell spring and overlap the fill by 1px to prevent seams. Transparent margins pass clicks through. The shell and wordmark stay centered through expansion and collapse.

| Container | Box line | Text line | Trailing line |
| --- | --- | --- | --- |
| Panel (island content) | 12px from the panel edge: cards, tab groups, fields, list rows, button rows | 26px: page headings, section readouts, list labels, toggles | 12px (boxes); 26px (text) |
| Cards | 6px: inputs, switches, buttons | 14px from the card edge | 6px (boxes), 14px (text) |

Rules:

- A boxed control at a leading edge nests in the corner: its own label sits on the text line. Inputs and buttons set their padding so this holds.
- Bare icons (gear, headphones, status dots, toggles) sit on the text line. The label after an icon starts the label line.
- Gutters between cards are 8px. Card radius is 16px.

Keep all navigation targets connected. Show a distinct selection, hover and keyboard focus state. Use plain labels without numeric prefixes.

Use the outer radius minus the distance between edges. The 28px shell contains 16px cards at a 12px inset. A 6px inset gives a 10px control radius. A 3px inset gives a 7px segment inside a control.


## Native design map

Build the locked release into `.release/rune-local/target`. Run these commands from the OpenIsland folder on Windows. The gallery uses the release executable's Rune renderer, not a second set of UI components. The Python viewer is a development tool, not a background service. Close it when you finish reviewing the design.

```powershell
uv run --with pillow python verify/gallery.py check
uv run --with pillow python verify/gallery.py open playing dark
uv run --with pillow python verify/gallery.py open tooltip light --bare --size 960x460 --zoom 1.25 --reduced
uv run --with pillow python verify/gallery.py shot resources light .release/resources.png
uv run --with pillow python verify/gallery.py shots dark .release/stories
uv run --with pillow python verify/gallery.py motion .release/hover.mp4
```

Use Ctrl+F to filter by group or scene. Select a row to render it. Preview images are static. Use the running island for interactions. `light` is the legacy settings shortcut. `working` and `host` show the same sample agent in compact and expanded modes. The clock reads 12:34:56 on January 15, 2026 in preview mode only. The motion export requires FFmpeg.

`check` runs formatting, tests, Clippy, a release build, scene coverage, token limits and screenshot comparisons. Review intentional visual changes before `check --update`. Inspect both themes and rerun `check`. References are 2x Windows Rune snapshots. Changes above five channel levels on more than 0.05% of pixels fail. Do not update references to hide differences between machines.
