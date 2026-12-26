Status: active; first release `v0.1.0` published 2026-12-25

# CI and release

Repository: `github.com/mixnz/cgmonitor`, branch `master`.

- `.github/workflows/ci.yml`: on pushes to `master` and on pull requests; a Linux and a Windows job. The Windows job uploads `cgmonitor.exe` as an artifact for manual testing.
- `.github/workflows/release.yml`: on `v*` tags; builds both, then publishes one GitHub Release with a `.tar.gz`, a `.zip` and their SHA-256 files.
- Targets: Linux x86_64 (built on `ubuntu-22.04`, glibc 2.35; no musl, it could not load NVML) and Windows x86_64 (static C runtime).
- Installers (repo root, served from `master`): `install.sh` (`/usr/local/bin`, `sudo` only to write there) and `install.ps1` (`%LOCALAPPDATA%`, no admin). Both check SHA-256 and rely on the archive names. Tests: `tests/install_test.sh`, `tests/install_test.ps1`. Neither uses the GitHub API (60 requests an hour per address): the latest version comes from the redirect of the releases page. The Windows CI job also installs for real.
- Not provided: arm64, `.deb`, crates.io.

## Making a release
1. Set `version` in `Cargo.toml`, run `cargo build` to update `Cargo.lock`, commit and push.
2. Wait for CI to pass: `sh scripts/wait_ci.sh`.
3. `git tag v<version> && git push origin v<version>`. The tag must equal the version.
4. `sh scripts/wait_ci.sh v<version> Release`.

`scripts/wait_ci.sh [commit] [workflow]` needs `gh` with `gh auth login`. It prints one line and exits 0 (success), 1 (failed) or 2 (unknown); run it in the background rather than polling by hand. Test: `tests/wait_ci_test.sh`.
