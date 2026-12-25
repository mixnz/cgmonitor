# cgmonitor

Lightweight terminal monitor for CPU and NVIDIA GPU usage and temperature.

```
      Usage    Temp
CPU    23 %   45 °C
GPU     5 %   41 °C
```

## Install

Download the archive from [Releases](https://github.com/mixnz/cgmonitor/releases) (Linux x86_64, glibc 2.35 or newer):

```bash
tar -xzf cgmonitor-*-x86_64-linux.tar.gz
./cgmonitor-*-x86_64-linux/cgmonitor
```

Or build from source with `cargo build --release`.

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
