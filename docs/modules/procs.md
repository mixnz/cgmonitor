Status: implemented (M6); checked on real hardware

# Process lists

Shown with `--top` only. Under the table: the 5 processes using the most CPU and the 5 using the most GPU, refreshed with it.

```
    PID  Top CPU                CPU       RAM
   4242  python              12.4 %   4.1 GiB

    PID  Top GPU                GPU      VRAM
   4242  python              98.0 %   6.6 GiB
```

## Rules
- One row per process, never grouped by name.
- CPU % is a share of the whole machine, like the CPU row above; one decimal, so small shares stay visible.
- Order: usage, then memory. A process needs two samples before it has a CPU %.
- Lists shrink together to fit the window height and disappear below one row each; the hint stays last.
- A list that cannot be read shows `N/A`.
- Process names are untrusted: control characters are dropped before drawing.
- No administrator or root rights, no external tools.

## Files
- `src/procs.rs`: `Proc`, `GpuUse`, `Row`, `Lists`, `Tracker` (CPU deltas), `gpu_rows`, `list_length`.
- `src/linux/procs.rs`: `/proc/<pid>/stat` (name, ticks, start time, RSS). The name is the kernel's `comm`: at most 15 characters, and some programs rename it.
- `src/gpu.rs` `processes()` (Linux): NVML compute and graphics process lists for memory, process utilization samples of the last 2 s.
- `src/win_procs.rs`: parsing of the Windows data, testable anywhere.
- `src/windows/procs.rs`: `NtQuerySystemInformation` (RAM = private working set), PDH `\GPU Engine(*)\Utilization Percentage` and `\GPU Process Memory(*)\Local Usage`, DXGI to keep NVIDIA adapters only.

## Windows notes
- NVML gives no per-process memory under WDDM.
- `Dedicated Usage` can report more than the card holds; `Local Usage` matches.
- GPU % of a process is the sum per engine type, then the busiest type (as Task Manager does).

## Required tests
- Ranking, first sample, reused PID, list length, row layout, name clean-up.
- Parsing of `stat`, of the Windows process buffer and of counter instance names.
- CI on Windows: DXGI adapter enumeration, process snapshot contains the test itself.
- `tests/terminal_test.py`: lists shown, short window shrinks them.
