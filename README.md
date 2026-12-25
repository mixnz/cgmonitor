# cgmonitor

Lightweight terminal monitor for CPU and NVIDIA GPU usage, temperature, memory and power.

```
      Usage    Temp            Memory   Power
CPU    23 %   45 °C    6.4 / 32.0 GiB    15 W
GPU    87 %   68 °C    5.1 /  8.0 GiB     N/A
```

## Install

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

## Usage

```bash
cgmonitor          # refresh every second
cgmonitor -n 0.5   # refresh every 0.5 s (minimum 0.1)
```

Stop with Ctrl+C. No root is needed, except for CPU power.

## CPU power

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

- CPU temperature needs the Intel `coretemp` driver; CPU power needs RAPL (first package only). Otherwise they show `N/A`.
- GPU values need the NVIDIA driver and cover the first GPU only. GPU power shows `N/A` on GPUs without a readable sensor, which includes many laptops.
- A full row is 45 columns; narrower terminals cut it off.

## License

MIT, see [LICENSE](LICENSE).
