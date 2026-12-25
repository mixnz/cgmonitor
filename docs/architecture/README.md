Status: implemented (M4); diagram shows Linux, Windows sources are in `../modules/windows.md`

# Architecture

```
/proc/stat, /sys/class/hwmon -> cpu.rs --+   (cpu.rs takes RAM from mem.rs, power from rapl.rs)
                                         +-> main.rs (loop) -> ui.rs -> stdout
libnvidia-ml.so.1 (NVML)     -> gpu.rs --+
```

- Sampling and rendering run on one thread; it waits on a signal channel with a timeout.
- Every metric is an `Option`; `None` renders as `N/A`.
- Sources are opened or located once at startup.
- Dependencies: `nvml-wrapper` (NVML), `signal-hook` (signals), `libc` (keyboard echo).
