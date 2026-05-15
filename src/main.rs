#![no_std]
#![no_main]

extern crate alloc;

use esp_backtrace as _;
use esp_hal::{
    delay::Delay,
    efuse,
    interrupt::software::SoftwareInterruptControl,
    timer::timg::TimerGroup,
};
use esp_println::println;
use esp_radio::wifi::{Config, ControllerConfig, ap::AccessPointConfig, sta::StationConfig};

/// Role assignment for an ESP32-C5 RTLS node.
///
/// We deliberately avoid eFuse user-data writes for role configuration —
/// every device already carries a unique factory MAC, so we derive the role
/// from a low byte of that MAC. The exact predicate is a placeholder until
/// we provision real anchor MACs.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum NodeRole {
    /// FTM responder running as a soft-AP. Stays put, advertises itself.
    Anchor,
    /// FTM initiator running as a station. Walks the floor, asks anchors for distance.
    Tracker,
}

/// Hard-coded SSID used by the Anchor's soft-AP and looked up by the Tracker.
/// Will be moved to a const-eval config crate once we have more than one site.
const RTLS_SSID: &str = "rtls-anchor";

/// Entry point for the ESP32-C5 RTLS (Real-Time Location System) node.
///
/// At boot we read the factory MAC, derive the node's role (Anchor vs
/// Tracker), and bring up Wi-Fi in the matching mode:
///   * Anchor → soft-AP with `ftm_responder = true` (vendored patch)
///   * Tracker → station that subscribes to FTM-report events and triggers
///     `initiate_ftm` (also vendored) on a heartbeat.
///
/// `esp-rtos` is started before the radio because `esp-radio 0.18` requires
/// a preemptive scheduler to host the Wi-Fi/PHY tasks.
#[esp_hal::main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());

    // Heap is required by esp-radio (Wi-Fi/BT driver allocations).
    esp_alloc::heap_allocator!(size: 72 * 1024);

    println!("Hello from TensorCollapse ESP32-C5 RTLS Node!");
    println!("Hardware & Allocator initialized.");

    // Read the factory MAC and derive a role. The byte predicate is a
    // placeholder — replace with a real provisioning rule once anchor MACs
    // are catalogued.
    let mac_addr = efuse::base_mac_address();
    let mac = mac_addr.as_bytes();
    println!("Device MAC: {:02X?}", mac);
    let role = if mac[5] == 0x00 {
        NodeRole::Anchor
    } else {
        NodeRole::Tracker
    };
    println!("Role: {:?}", role);

    // Start the preemptive scheduler before bringing up the radio.
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let sw_ints = SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
    esp_rtos::start(timg0.timer0, sw_ints.software_interrupt0);
    println!("esp-rtos scheduler started.");

    // Build a role-specific operation mode up front so the controller starts
    // already in the right configuration (esp-radio 0.18 auto-starts on
    // set_config / via the `with_operation_mode` shortcut).
    let mode_config = match role {
        NodeRole::Anchor => Config::AccessPoint(
            AccessPointConfig::default()
                .with_ssid(RTLS_SSID)
                .with_ftm_responder(true),
        ),
        NodeRole::Tracker => Config::Station(StationConfig::default().with_ssid(RTLS_SSID)),
    };

    let (mut controller, _interfaces) = match esp_radio::wifi::new(
        peripherals.WIFI,
        ControllerConfig::default().with_initial_config(mode_config),
    ) {
        Ok(pair) => {
            println!("Wi-Fi controller initialized OK.");
            pair
        }
        Err(e) => {
            println!("Wi-Fi controller init FAILED: {:?}", e);
            panic!("Wi-Fi init failed: {:?}", e);
        }
    };

    // Tracker-only: verify event subscription is wired so Milestone 1's
    // async listener can attach later. We deliberately drop the subscriber
    // immediately — `EventSubscriber` borrows the controller immutably for
    // its lifetime (conflicting with the &mut `initiate_ftm` calls below)
    // and `next_event` is async-only, so an embassy executor is needed to
    // actually drain `FineTimingMeasurementReport` reports.
    if role == NodeRole::Tracker {
        match controller.subscribe() {
            Ok(_sub) => println!("Event channel subscribe OK (drained on drop)."),
            Err(e) => println!("Wi-Fi event subscribe FAILED: {:?}", e),
        }
    }

    // Placeholder responder MAC — Milestone 1 replaces this with whatever we
    // learn from scan results / static provisioning.
    let target_mac: [u8; 6] = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];

    let delay = Delay::new();
    let mut count = 0;
    loop {
        match role {
            NodeRole::Anchor => {
                println!("[Anchor] Heartbeat {} - advertising FTM responder.", count);
            }
            NodeRole::Tracker => {
                println!(
                    "[Tracker] Heartbeat {} - initiating FTM against {:02X?}.",
                    count, target_mac
                );
                match controller.initiate_ftm(&target_mac) {
                    Ok(()) => println!("  FTM session initiated."),
                    Err(e) => println!("  FTM initiation FAILED: {:?}", e),
                }
            }
        }
        count += 1;
        delay.delay_millis(1000);
    }
}
