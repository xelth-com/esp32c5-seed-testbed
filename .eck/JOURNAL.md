# Development Journal


## 2026-05-14 — Agent Report

# Agent Report

## Task: esp32c5-seed-testbed:wifi-ftm-spike

### What was done
- **Toolchain migration:** `rust-toolchain.toml` switched from `nightly` to `stable`. `cargo check --release` for the `riscv32imac-unknown-none-elf` target passes cleanly under stable — confirmed empirically.
- **CONTEXT.md stub resolved** with the architectural overview the SA provided.
- **Wi-Fi scaffold landed in `src/main.rs`:** allocator → `TimerGroup::new(peripherals.TIMG0)` → `SoftwareInterruptControl::new(peripherals.SW_INTERRUPT)` → `esp_rtos::start(...)` → `esp_radio::wifi::new(peripherals.WIFI, Default::default())`. The init result is matched and logged; STA/AP config is deliberately deferred to Milestone 1 once we know which mode FTM needs.
- **TECH_DEBT.md** updated with the precise FTM gap, scheduler requirement, and API-churn risk.

### FTM API spike — findings
Investigated `esp-radio 0.18.0` source directly (`~/.cargo/registry/src/.../esp-radio-0.18.0`):

| Surface | Status |
|---|---|
| `FineTimingMeasurementReport`, `FineTimingMeasurementReportEntry`, `FineTimingMeasurementReportInfo` (with `dist_est`, `rtt`, `t1..t4`) | **Exposed** (event-receive side wired) |
| `WIFI_FTM_INITIATOR` / `WIFI_FTM_RESPONDER` feature flags | **Commented out** at `src/wifi/internal.rs:249-250` |
| `ftm_responder` on `AccessPointConfig` | **Hard-coded to `false`** in the AP config builder |
| Public function to start an FTM session (initiator) | **NOT EXPOSED** — no `ftm_initiate`, `start_ftm`, `wifi_ftm_initiator_cfg`, or equivalent anywhere |

**Conclusion:** FTM initiator API is **not yet available** in the safe `esp-radio` surface — this is a crate-wide gap, *not* an ESP32-C5 limitation. Wi-Fi support for c5 itself is solid (`cfg(esp32c5)` gating throughout `wifi/`, `ble/`, `ieee802154/`).

Left a `// TODO: FTM initiator API missing in esp-radio 0.18.0` comment at the call site in `src/main.rs` with pointers to the upstream evidence.

### Deliberate deviations from task spec
1. **Init signature.** The task's `main.rs` template mirrors the *old* `esp-wifi` pattern (`Rng::new(peripherals.RNG)` + `TimerGroup`). The current `esp-radio 0.18` API does **not** take an RNG — instead it requires `esp-rtos` to be running first, then `esp_radio::wifi::new(peripherals.WIFI, ControllerConfig)`. I followed the migration guide (`MIGRATING-0.17.0.md`) and used the correct path; the `Rng` import was dropped.
2. **Added `esp-rtos = "0.3.0"`** to `Cargo.toml` as a hard runtime dep — `esp-radio 0.18` will not function without an active scheduler.
3. **Enabled `unstable` feature on `esp-radio`** (already on `esp-hal`); required by the docs because subscription / event APIs are gated behind it.

### Issues / What needs review
- **FTM still cannot be triggered** from `esp-radio` 0.18.0. We can either (a) watch upstream until an initiator API is published, or (b) drop to `esp-wifi-sys-esp32c5` and call `esp_wifi_ftm_initiate_session` via `unsafe extern "C"`. Architect's call — flagged for the next planning round.
- Init path is **compile-verified only**; no real hardware has been booted. The `wifi::new` call may still fail at runtime if `esp-rtos` isn't fully wired (e.g. coex/PHY init prerequisites). Needs HITL verification.
- `rust-toolchain.toml` is now `stable` but I didn't pin a specific version (e.g. `1.88.0`). If reproducibility across machines becomes a concern, lock to an exact version.
- `cargo check` for the *workspace* succeeded, but `cargo build --release` was not exercised end-to-end (only `check`). Worth running before flashing to surface any link-time issues.

## Recent Changes
---
type: feat
scope: project
summary: Initial manifest generated (PENDING REVIEW)
date: 2026-05-14
---
- NOTICE: Some .eck files are STUBS. They need manual or AI-assisted verification.
