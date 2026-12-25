Status: workflows written, not yet run on GitHub

# CI and release

Repository: `github.com/mixnz/cgmonitor`, branch `master`.

- `.github/workflows/ci.yml`: on pushes to `master` and on pull requests; format check, clippy, tests, release build.
- `.github/workflows/release.yml`: on `v*` tags; publishes a GitHub Release with a `.tar.gz` and its SHA-256.
- Target: Linux x86_64 only, built on `ubuntu-22.04` (glibc 2.35).
- No static musl build: it could not load the NVML library.
- Not provided: arm64, `.deb`, crates.io.

## Making a release
1. Set `version` in `Cargo.toml`, run `cargo build` to update `Cargo.lock`, commit and push.
2. Wait for CI to pass.
3. `git tag v<version> && git push origin v<version>`. The tag must equal the version.
