Status: implemented (M2)

# mem.rs

## Rules
- Read `/proc/meminfo`; `used = MemTotal - MemAvailable`, so reclaimable cache does not count. No swap.
- A missing or unreadable field gives `None`. Shown on the CPU row.

## Interface
- `parse_meminfo(meminfo: &str) -> Option<Memory>`, `sample() -> Option<Memory>`.

## Required tests
- Used is total minus available; missing or bad fields give `None`; no underflow.
