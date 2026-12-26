Status: implemented; Windows part not yet run on real hardware

# cgmonitor update

`cgmonitor update` (or `upgrade`) replaces the running binary with the latest release.

## Rules
- It runs the published installer (`install.sh` / `install.ps1` from `master`), so download, checksum and `sudo` handling exist once.
- `CGMONITOR_INSTALL_DIR` is the folder of the running binary; `CGMONITOR_CURRENT` is its version. An up-to-date binary downloads nothing.
- Only a binary named `cgmonitor` (`cgmonitor.exe`) updates itself: the installer writes that name.
- Linux: `sh` and `curl` from `PATH`. The script is fetched in full before it runs, so a failed download is an error.
- Windows: PowerShell from System32 by full path. `CGMONITOR_VERSION` and `PSModulePath` (breaks Windows PowerShell when started from PowerShell 7) are removed; the user `PATH` is not changed.
- Windows cannot overwrite a running program: the binary is renamed to `cgmonitor.exe.old` first, renamed back if nothing new was installed, and deleted on a later start. Ctrl+C is ignored meanwhile, so that step always runs.
- Exit code: 0 when updated or up to date, 1 otherwise.

## Interface (`src/update.rs`)
- `update() -> Result<(), String>`, `clean_up()`, `with_old_aside(exe, install)`.

## Required tests
- `src/update.rs`: the binary name check, the rename and restore around an installer.
- `tests/install_test.sh` / `.ps1`: already latest, older version updates.
