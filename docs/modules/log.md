Status: implemented

# --log

`cgmonitor --log file.csv` appends every sample to a CSV file, next to the normal screen.

```
time,cpu_usage_percent,cpu_temp_c,cpu_memory_mib,cpu_power_w,gpu_usage_percent,gpu_temp_c,gpu_memory_mib,gpu_power_w
2026-01-02 03:04:05,23.4,45,2048,15.0,98.0,62,6800,175.0
```

## Rules
- One row per sample at the `-n` interval; the first sample is skipped, it has no CPU usage.
- Local time; a missing value is an empty field.
- A new or empty file gets the header. A file with another first line is refused and left alone.
- A path that cannot be opened ends the program before anything is drawn (exit 1).
- A failed write never stops the app: a hint line says so, the next sample tries again on a new line.
- Each row is one write, so Ctrl+C or a closed window keeps whole rows. Logging continues in the background.

## Interface (`src/log.rs`)
- `Log::open(path)`, `Log::write(time, cpu, gpu)`, `timestamp(..)`; `platform::local_time()` (`localtime_r`, `GetLocalTime`).

## Required tests
- `src/log.rs`: header and append, foreign file, CRLF header, failed write, time format.
- `tests/terminal_test.py`: a real log, refused files, an unwritable log.
- CI on Windows: rows are written with the local time.
