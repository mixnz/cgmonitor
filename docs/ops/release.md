Status: active; first release `v0.1.0` published 2026-12-25

# CI and release

Repository: `github.com/mixnz/cgmonitor`, branch `master`.

- `.github/workflows/ci.yml`: on pushes to `master` and on pull requests; format check, clippy, tests, release build.
- `.github/workflows/release.yml`: on `v*` tags; publishes a GitHub Release with a `.tar.gz` and its SHA-256.
- `install.sh` (repo root, served from `master`): installs the latest or a given release into `/usr/local/bin` after checking its SHA-256; `sudo` is used only for writing into a protected directory. It relies on the archive names above. Test: `sh tests/install_test.sh` (also run by CI).
- Target: Linux x86_64 only, built on `ubuntu-22.04` (glibc 2.35).
- No static musl build: it could not load the NVML library.
- Not provided: arm64, `.deb`, crates.io.

## Making a release
1. Set `version` in `Cargo.toml`, run `cargo build` to update `Cargo.lock`, commit and push.
2. Wait for CI to pass.
3. `git tag v<version> && git push origin v<version>`. The tag must equal the version.
