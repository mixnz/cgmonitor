Status: active

# Plan

| Milestone | Status | Note |
|---|---|---|
| M1: CPU and GPU usage and temperature | done 2026-12-25 | see `../modules/README.md` |
| CI and release | done 2026-12-25 | see `../ops/release.md` |
| M2: VRAM, RAM | done 2026-12-25 | see `../modules/README.md` |
| M3: power | done 2026-12-25 | see `../modules/rapl.md` |
| M4: Windows | done 2026-12-25 | see `../modules/windows.md` |
| M5: Windows CPU temperature | done 2026-12-25 | see `../modules/windows.md` |
| M6: top processes | done 2026-12-26 | see `../modules/procs.md` |

## Open items
- Check the process lists on a real Windows machine: names, GPU % and VRAM, and the monitor's own CPU use.
- Check on an idle, suspended GPU whether polling wakes it.
- Run the README group-permission commands for RAPL (untested).
