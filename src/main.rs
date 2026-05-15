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

    // Bring up the Wi-Fi controller. STA/AP configuration arrives in
    // Milestone 1 once we know which mode FTM needs; we hold the controller
    // here so we can call our vendored FTM initiator below.
    let mut controller = match esp_radio::wifi::new(peripherals.WIFI, Default::default()) {
        Ok((controller, _interfaces)) => {
            println!("Wi-Fi controller initialized OK.");
            controller
        }
        Err(e) => {
            println!("Wi-Fi controller init FAILED: {:?}", e);
            panic!("Wi-Fi init failed: {:?}", e);
        }
    };

    // Spike: trigger one FTM session against a dummy responder MAC. The
    // result (rtt, dist_est, t1..t4) is delivered asynchronously as a
    // `FineTimingMeasurementReport` Wi-Fi event — wiring the event listener
    // is Milestone 1's job once we have a real responder on the bench.
    //
    // `initiate_ftm` is provided by our locally vendored esp-radio (see
    // vendor/esp-radio/src/wifi/mod.rs::WifiController::initiate_ftm); the
    // upstream 0.18.0 crate does not expose this API.
    let target_mac: [u8; 6] = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];
    match controller.initiate_ftm(&target_mac) {
        Ok(()) => println!("FTM session initiated against {:02X?}", target_mac),
        Err(e) => println!("FTM initiation FAILED: {:?}", e),
    }

    let delay = Delay::new();
    let mut count = 0;
    loop {
        println!("Node Heartbeat {} - Awaiting FTM...", count);
        count += 1;
        delay.delay_millis(1000);
    }
}
