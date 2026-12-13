# OpenIsland UI checks

Use the shared Rune controls in `rune/src/view.rs` and `rune/src/view/`. Keep palette, typography, spacing, corners and springs in `view.rs`. Add a named sample scene in `rune/src/main.rs` and a gallery entry for new UI states. Do not use live user data in previews.

Run `uv run --with pillow python verify/gallery.py check` on Windows. Inspect both themes before refreshing intentional pixel changes with `check --update`. Include reviewed references with the change. Only lower literal budgets. For motion or input changes also run `verify/rune-cua.py` and `verify/hover-sweep.py` with the release executable and separate output directories. Never use the physical pointer for automated checks.
