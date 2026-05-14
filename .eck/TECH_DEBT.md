# Technical Debt & Risks

- **Architecture Risk (Wi-Fi FTM in `no_std`):** Upstream `esp-wifi` was renamed to `esp-radio` (crates.io `esp-radio 0.18.0` is the first published version with `esp32c5` support). Basic Wi-Fi enablement compiles, but full 802.11mc (FTM) support on ESP32-C5 in bare-metal Rust has not yet been validated against real hardware. If hardware FTM turns out to be inaccessible or experimental in `esp-radio`, we may need to pivot to `std` (ESP-IDF) for the networking layer.
- **API churn risk:** `esp-hal` 1.x removed `esp_hal::prelude` and replaced `#[entry]` with `#[esp_hal::main]`. Future releases may continue to break public API; pin versions tightly until the ecosystem stabilises.
- **Testing:** No Hardware-in-the-Loop (HITL) tests or CI pipelines exist yet.
