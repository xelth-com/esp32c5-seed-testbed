# Agent Report

## Task: esp32c5-seed-testbed:init-rtls-architecture

### What was done
- Initialized the repo as a git project (initial commit captured the pre-task workspace; this commit captures all RTLS-pivot changes).
- Resolved `[STUB]` markers in `.eck/ROADMAP.md`, `.eck/TECH_DEBT.md`, `.eck/OPERATIONS.md` with the RTLS roadmap, risk notes, and toolchain instructions.
- Added the global memory allocator (`esp-alloc`) and the Wi-Fi stack (`esp-radio`, see deviation below) to `Cargo.toml`.
- Rewrote `src/main.rs` with the RTLS-scoped Rustdoc and `esp_alloc::heap_allocator!` initialization.
- `cargo check --release` passes cleanly (Zero-Broken-Windows respected).
- Boy Scout: added `rustup target add riscv32imac-unknown-none-elf` to `OPERATIONS.md` because it was missing and I hit it during verification.

### Deviation from task spec (deliberate, with reasons)
The dependency versions hard-coded in the task brief do **not** compile against ESP32-C5 — `esp-hal 0.22`, `esp-wifi 0.11`, and the matching `esp-backtrace`/`esp-println`/`esp-alloc` releases predate the chip’s arrival in those crates. I bumped them to the first crates.io versions that expose an `esp32c5` cargo feature:

- `esp-hal       0.22.0 → 1.1.1`   (features: `esp32c5`, `unstable`)
- `esp-backtrace 0.14.0 → 0.19.0`  (dropped removed `exception-handler` feature)
- `esp-println   0.12.0 → 0.17.0`
- `esp-alloc     0.5.0  → 0.10.0`
- `esp-wifi      0.11.0 → esp-radio 0.18.0` — **the crate was renamed upstream**. `esp-wifi 0.15.1` (latest) still lacks an `esp32c5` feature; `esp-radio 0.18.0` is the first crates.io release with one. This avoided the need for a git pin (we discussed and approved this path with the user).

Required `src/main.rs` migrations driven by `esp-hal` 1.x:
- `esp_hal::prelude` was removed; the `use` was dropped.
- `#[entry]` → `#[esp_hal::main]` (re-exported from `procmacros::blocking_main`).
- `esp_alloc::heap_allocator!(72 * 1024)` → `esp_alloc::heap_allocator!(size: 72 * 1024)` (named-arg macro syntax).

### Issues / What needs review
- **FTM on c5 in `no_std` is still unverified.** The crate compiles, but `esp-radio` exposes FTM only experimentally (if at all) on c5 — we documented this as the headline risk in `TECH_DEBT.md`. Milestone 1 should start with an FTM API spike on real hardware before committing to the bare-metal path.
- **No HITL or CI** — flagged in `TECH_DEBT.md`.
- **`.eck/CONTEXT.md` is still a `[STUB]`** — out of scope for this task (would be addressed under a `[SYNC]` pass).
- **`rust-toolchain.toml` pins nightly**, but `esp-hal 1.1.1` only needs stable Rust 1.88+. Worth re-evaluating in a future cleanup task.
