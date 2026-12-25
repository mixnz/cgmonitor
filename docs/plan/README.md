Status: active

# Plan

| Milestone | Status | Note |
|---|---|---|
| M1: CPU and GPU usage and temperature | done 2026-12-25 | see `../modules/README.md` |
| CI and release | done 2026-12-25 | see `../ops/release.md` |
| M2: VRAM, RAM | done 2026-12-25 | see `../modules/README.md` |
| M3: power | done 2026-12-25 | see `../modules/rapl.md` |
| M4: Windows | doing | code and CI written, waiting for a test on real hardware |

## Open items
- Check on an idle, suspended GPU whether polling wakes it.
- Check GPU power on a GPU that supports it.
- Run the README group-permission commands for RAPL (untested).
