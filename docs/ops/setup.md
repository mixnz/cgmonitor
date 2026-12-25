Status: active

# Setup

Requirements: Linux, Rust (via rustup), `build-essential`, NVIDIA driver (optional, for GPU values).

```bash
cargo build --release
./target/release/cgmonitor          # refresh every 1 s
./target/release/cgmonitor -n 0.5
cargo test
```

If `cargo` is not found, run `. ~/.cargo/env`. Stop the app with Ctrl+C.
