# Agent Report

## Task: esp32c5-seed-testbed:patch-esp-radio-ftm

### What was done
1. **Surveyed the FFI surface** in `esp-wifi-sys-esp32c5 0.2.0` and confirmed the IDF symbols we need are present:
   - `wifi_ftm_initiator_cfg_t { resp_mac: [u8;6], channel, frm_count, burst_period, use_get_report_api }` (`src/include.rs:7324`)
   - `extern "C" fn esp_wifi_ftm_initiate_session(*mut wifi_ftm_initiator_cfg_t) -> esp_err_t` (`src/include.rs:10608`)
   - Companion `esp_wifi_ftm_end_session()` and `esp_wifi_ftm_resp_set_offset()` are also bound (kept for future use).
2. **Vendored `esp-radio 0.18.0`** by copying the registry sources to `vendor/esp-radio/`, then dropping `Cargo.lock`/`.cargo-ok` from the copy so cargo treats it as a normal path crate.
3. **Patched `Cargo.toml`** with `[patch.crates-io] esp-radio = { path = "vendor/esp-radio" }`. Ran `cargo check --release` on the *unmodified* vendored copy first to confirm the patch routing works cleanly (it does — vendored crate rebuilt and the workspace stayed green).
4. **Modified the vendored crate**:
   - `vendor/esp-radio/src/wifi/internal.rs:247-258`: uncommented `WIFI_FTM_INITIATOR` (1 << 2) and `WIFI_FTM_RESPONDER` (1 << 3), OR'd them into `WIFI_FEATURE_CAPS` (the static the IDF driver reads to gate FTM machinery).
   - `vendor/esp-radio/src/wifi/mod.rs:2335`: added a new public method on `WifiController`:
     ```rust
     #[instability::unstable]
     pub fn initiate_ftm(&mut self, peer_mac: &[u8; 6]) -> Result<(), WifiError>
     ```
     The method builds a `wifi_ftm_initiator_cfg_t`, leaves `channel`/`frm_count`/`burst_period` at `0` (IDF "no preference"), sets `use_get_report_api = false` so the result is delivered via the existing `FineTimingMeasurementReport` event, and hands the struct to `esp_wifi_ftm_initiate_session` wrapped in the crate's `esp_wifi_result!` macro for proper `WifiError` mapping.
5. **Wired it up in `src/main.rs`**: replaced the prior `TODO` block with a call to `controller.initiate_ftm(&[0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF])` and a match on the result. The Wi-Fi `match` was refactored to retain `controller` for this call (previously it was discarded as `_controller`).
6. **TECH_DEBT.md** updated to record the vendored-fork debt (small diff, well-localized, but ours to maintain on each upstream bump).
7. **Zero-Broken-Windows:** `cargo check --release` for `riscv32imac-unknown-none-elf` finishes in <1s incremental, no errors and no warnings introduced by the patch.

### Issues / Implementation notes
- The compiler initially rejected `crate::sys::wifi_ftm_initiator_cfg_t` — the bindgen symbols actually live in the `include` submodule of `esp-wifi-sys-esp32c5`, so the working path is `crate::sys::include::wifi_ftm_initiator_cfg_t` / `crate::sys::include::esp_wifi_ftm_initiate_session`. Fixed and recorded inline.
- **Compile-only verification.** `cargo check` passes, but the call sequence has *not* been exercised on real hardware. The IDF driver typically wants the controller in STA mode with a valid channel/peer context before `esp_wifi_ftm_initiate_session` returns ESP_OK; the current scaffold has no `set_config(Config::Station(...))` and no scan/connect, so a hardware run today would almost certainly return `WifiError::Failed` or `InvalidArguments`. That's fine for the spike — Milestone 1 wires the STA bring-up.
- The `WIFI_FEATURE_CAPS` static is read once by the IDF driver during init. Because we're now compiling the FTM bits into the cap mask, we should keep an eye on whether `esp-wifi-sys-esp32c5` actually links the FTM symbols in its precompiled libs — if those libs ship without FTM support, `esp_wifi_ftm_initiate_session` will be a stub or a linker error in `--release`. Worth verifying on bench.
- Per-bump cost of the vendored fork: roughly two hunks plus one new method. Trivial to re-apply manually, easy to convert to a patch series if we open an upstream PR.

### Follow-ups for the Architect
1. **Upstream the API?** The change is small and obviously useful (FTM events are already wired on the receive side). Worth filing an issue/PR at esp-rs/esp-hal proposing this as the canonical initiator entry point so we can drop the fork.
2. **Hardware spike (Milestone 1, prerequisite):** STA bring-up + `wait_for_event(FineTimingMeasurementReport)` to actually round-trip an FTM session against a known responder.
3. **`esp_wifi_ftm_end_session` / `esp_wifi_ftm_resp_set_offset`** are bound but unused. Likely belong as `WifiController::end_ftm` and `AccessPointConfig::with_ftm_responder_offset_cm` whenever we tackle the responder path — flagging for the same PR.
