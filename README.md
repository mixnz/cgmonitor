# cgmonitor

Lightweight terminal monitor for CPU and NVIDIA GPU usage, temperature, memory and power, and optionally the busiest processes.

`cgmonitor --top`:

```
      Usage    Temp            Memory   Power
CPU    23 %   45 °C    6.4 / 32.0 GiB    15 W
GPU    87 %   68 °C    5.1 /  8.0 GiB     N/A

    PID  Top CPU                CPU       RAM
   4242  python              12.4 %   4.1 GiB
   ...

    PID  Top GPU                GPU      VRAM
   4242  python              86.0 %   4.8 GiB
   ...
```

## Install on Linux

```bash
curl -fsSL https://raw.githubusercontent.com/mixnz/cgmonitor/master/install.sh | sh
```

This installs the latest release to `/usr/local/bin` (Linux x86_64, glibc 2.35 or newer) and asks for your `sudo` password to write there.

**Without `sudo`**, install into `~/.local/bin` instead:

```bash
curl -fsSL https://raw.githubusercontent.com/mixnz/cgmonitor/master/install.sh | CGMONITOR_INSTALL_DIR="$HOME/.local/bin" sh
```

If `cgmonitor` is then not found, add `~/.local/bin` to your `PATH` or log in again.

**A specific version:** add `-s -- <version>` after `sh`, for example `| sh -s -- v0.1.0`. To build from source, run `cargo build --release`.

## Install on Windows

Windows 10 or 11, 64-bit. In PowerShell (no administrator rights needed):

```powershell
irm https://raw.githubusercontent.com/mixnz/cgmonitor/master/install.ps1 | iex
```

This installs to `%LOCALAPPDATA%\Programs\cgmonitor` and adds it to your `PATH`. For a specific version, run `$env:CGMONITOR_VERSION = "v0.4.0"` first; `$env:CGMONITOR_INSTALL_DIR` changes the directory.

CPU power needs no special rights on Windows.

## CPU temperature on Windows

Windows only lets a kernel driver read it, so cgmonitor uses [PawnIO](https://pawnio.eu) (Intel CPUs only):

1. Right-click `cgmonitor` and choose **Run as administrator**.
2. The first time, answer `y` to `Install PawnIO driver for CPU temperature?`. cgmonitor downloads the official PawnIO 2.2.0 installer, checks its SHA-256 and opens it.

Without administrator rights everything else still works, and the temperature shows `N/A`. The driver stays installed until you remove it under **Settings > Apps > PawnIO**.

The embedded PawnIO module is LGPL-2.1-or-later, see [assets/pawnio](assets/pawnio/README.md).

## Usage

```bash
cgmonitor          # refresh every second
cgmonitor -n 0.5   # refresh every 0.5 s (minimum 0.1)
cgmonitor --top    # also list the busiest processes
cgmonitor --peak   # also show the highest temperature and power since start
cgmonitor --log run.csv   # also append every sample to a CSV file
cgmonitor update   # install the latest release over this one
cgmonitor --help   # all options; --version shows the version
```

Temperatures turn yellow from 75 °C and red from 85 °C (`NO_COLOR=1` turns colors off). Stop with Ctrl+C. While it runs, `Ctrl+S` (Linux) and mouse selection (classic Windows console) are turned off, so they cannot freeze the screen. On Linux no root is needed, except for CPU power.

## CPU power on Linux

Linux lets only root read the CPU energy counter, so CPU power shows `N/A` for other users. Either run as root:

```bash
sudo "$(command -v cgmonitor)"
```

or allow one group to read the counter:

```bash
sudo groupadd -f cgmonitor
sudo usermod -aG cgmonitor "$USER"   # takes effect after logging in again
echo 'z /sys/class/powercap/intel-rapl:0/energy_uj 0440 root cgmonitor -' | sudo tee /etc/tmpfiles.d/cgmonitor.conf
sudo systemd-tmpfiles --create /etc/tmpfiles.d/cgmonitor.conf
```

Precise power readings can leak information about what other programs are computing ([CVE-2020-8694](https://nvd.nist.gov/vuln/detail/CVE-2020-8694)); grant access only to users you trust. To undo, delete the file and reboot.

## Limits

- The process lists (`--top`) show up to 5 rows each; a short window shows fewer. CPU % is a share of the whole machine.
- CPU temperature covers Intel only: the `coretemp` driver on Linux, PawnIO on Windows. CPU power needs RAPL (first package only). Otherwise they show `N/A`.
- GPU values need the NVIDIA driver and cover the first GPU only. GPU power shows `N/A` on GPUs without a readable sensor, which includes many laptops.
- A full row is 45 columns; narrower terminals cut it off.

## License

MIT, see [LICENSE](LICENSE).
