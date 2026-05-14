# Operational Protocols

## Setup
1. Install the nightly Rust toolchain (pinned by `rust-toolchain.toml`):
   `rustup toolchain install nightly --component rust-src`
2. Install the bare-metal RISC-V target for ESP32-C5:
   `rustup target add riscv32imac-unknown-none-elf`
3. Install the flashing tool: `cargo install espflash` (or `cargo install cargo-espflash`)

## Build & Run
- **Build the project:** `cargo build --release`
- **Flash and open serial monitor:** `cargo espflash flash --monitor`
