#![no_std]
#![no_main]

extern crate alloc;

use esp_backtrace as _;
use esp_hal::{
    delay::Delay,
    interrupt::software::SoftwareInterruptControl,
    timer::timg::TimerGroup,
};
use esp_println::println;

/// Entry point for the ESP32-C5 RTLS (Real-Time Location System) node.
///
/// This application initializes the core hardware, sets up a global memory
/// allocator, starts the `esp-rtos` scheduler, and brings up the `esp-radio`
/// Wi-Fi controller. It serves as the foundational firmware for calculating
/// 1D point-to-point distances (via FTM or RSSI) before scaling to a 3D
/// warehouse positioning system and eventually porting to esp32ee22.
///
/// Why `esp-rtos` is here even though we are still single-threaded:
/// `esp-radio 0.18` requires a preemptive scheduler to be running *before*
/// radio init — the Wi-Fi/PHY drivers spawn internal tasks. The migration
/// guide from `esp-wifi` makes this an explicit requirement.
#[esp_hal::main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());

    // Heap is required by esp-radio (Wi-Fi/BT driver allocations).
    esp_alloc::heap_allocator!(size: 72 * 1024);

    println!("Hello from TensorCollapse ESP32-C5 RTLS Node!");
    println!("Hardware & Allocator initialized.");

    // Start the preemptive scheduler before bringing up the radio.
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let sw_ints = SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
    esp_rtos::start(timg0.timer0, sw_ints.software_interrupt0);
    println!("esp-rtos scheduler started.");

    // Bring up the Wi-Fi controller. We deliberately ignore the interfaces
    // for now — the spike's goal is to confirm the init path compiles and
    // returns success; STA/AP configuration arrives in Milestone 1 once we
    // know which mode FTM needs.
    match esp_radio::wifi::new(peripherals.WIFI, Default::default()) {
        Ok((_controller, _interfaces)) => {
            println!("Wi-Fi controller initialized OK.");
        }
        Err(e) => {
            println!("Wi-Fi controller init FAILED: {:?}", e);
        }
    }

    // TODO: FTM initiator API missing in esp-radio 0.18.0.
    // The crate exposes FTM *report* events (FineTimingMeasurementReport,
    // FineTimingMeasurementReportInfo with `dist_est`, `rtt`, `t1`..`t4`) but
    // there is no public function to start an FTM session and the
    // WIFI_FTM_INITIATOR / WIFI_FTM_RESPONDER feature flags are commented out
    // in src/wifi/internal.rs:249-250. Track upstream until either an
    // initiator API lands or we accept a `wifi-sys` workaround calling
    // `esp_wifi_ftm_initiate_session` directly.

    let delay = Delay::new();
    let mut count = 0;
    loop {
        println!("Node Heartbeat {} - Awaiting FTM...", count);
        count += 1;
        delay.delay_millis(1000);
    }
}
