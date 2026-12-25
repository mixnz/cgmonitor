Status: active

# Decisions

- 2026-12-25: Rust, chosen over C (lightest, harder to extend safely) and Python (no install, about 20 MB RAM, slower start). Reason: future extension. By: owner.
- 2026-12-25: VRAM, RAM and power are deferred to a later milestone. By: owner.
- 2026-12-25: Plain ANSI output, not `ratatui`. Reason: four values need no TUI framework; revisit for graphs. By: author, approved by owner.
- 2026-12-25: Parse `-n` with `std::env`, no argument-parsing crate. Reason: one option. By: author, approved by owner.
- 2026-12-25: Second sample after at most 200 ms, so CPU usage does not stay `N/A` for a long interval. By: author, approved by owner.
- 2026-12-25: `ctrlc` with `termination`, so SIGTERM and SIGHUP also restore the cursor. By: author, approved by owner.
