# cgmonitor

Lightweight terminal monitor for CPU and NVIDIA GPU usage, temperature and memory.

```
      Usage    Temp            Memory
CPU    23 %   45 °C    6.4 / 32.0 GiB
GPU     5 %   41 °C    0.4 /  8.0 GiB
```

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/mixnz/cgmonitor/master/install.sh | sh
```

This installs the latest release to `~/.local/bin` (Linux x86_64, glibc 2.35 or newer). For a specific version, append `-s -- <version>`:

```bash
curl -fsSL https://raw.githubusercontent.com/mixnz/cgmonitor/master/install.sh | sh -s -- v0.1.0
```

Set `CGMONITOR_INSTALL_DIR` for `sh` to install elsewhere. To build from source, run `cargo build --release`.

## Usage

```bash
cgmonitor          # refresh every second
cgmonitor -n 0.5   # refresh every 0.5 s (minimum 0.1)
```

Stop with Ctrl+C.

## Limits

- CPU temperature needs the Intel `coretemp` driver; otherwise it shows `N/A`.
- GPU values need the NVIDIA driver and cover the first GPU only; otherwise they show `N/A`.

## License

MIT, see [LICENSE](LICENSE).
