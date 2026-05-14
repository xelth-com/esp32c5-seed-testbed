#![no_std]
#![no_main]

extern crate alloc;

use esp_backtrace as _;
use esp_hal::delay::Delay;
use esp_println::println;

/// Entry point for the ESP32-C5 RTLS (Real-Time Location System) node.
///
/// This application initializes the core hardware, sets up a global memory allocator,
/// and prepares the environment for the `esp-radio` stack (formerly `esp-wifi`). It
/// serves as the foundational firmware for calculating 1D point-to-point distances
/// (via FTM or RSSI) before scaling up to a 3D warehouse positioning system and
/// eventually porting to esp32ee22.
#[esp_hal::main]
fn main() -> ! {
    let _peripherals = esp_hal::init(esp_hal::Config::default());
    let delay = Delay::new();

    // Initialize the global allocator required by esp-radio
    esp_alloc::heap_allocator!(size: 72 * 1024);

    println!("Hello from TensorCollapse ESP32-C5 RTLS Node!");
    println!("Hardware & Allocator initialized. Preparing for distance measurement...");

    let mut count = 0;
    loop {
        println!("Node Heartbeat {} - Awaiting Wi-Fi/FTM calibration...", count);
        count += 1;
        delay.delay_millis(1000);
    }
}
