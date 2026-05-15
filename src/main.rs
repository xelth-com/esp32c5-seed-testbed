#![no_std]
#![no_main]

extern crate alloc;

use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_backtrace as _;
use esp_hal::{
    efuse,
    interrupt::software::SoftwareInterruptControl,
    timer::timg::TimerGroup,
};
use esp_println::println;
use esp_radio::wifi::{
    Config, ControllerConfig, WifiController,
    ap::AccessPointConfig,
    event::{EventInfo, EventSubscriber, MessageResult},
    sta::StationConfig,
};
use static_cell::StaticCell;

// IDF bootloader expects an app descriptor in the binary; this macro emits it.
esp_bootloader_esp_idf::esp_app_desc!();

/// Role assignment for an ESP32-C5 RTLS node.
///
/// We derive the role from the parity of the last MAC byte so a pair of
/// flashed boards self-assign opposite roles without per-device provisioning.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum NodeRole {
    /// FTM responder running as a soft-AP.
    Anchor,
    /// FTM initiator running as a station.
    Tracker,
}

/// Hard-coded SSID used by the Anchor's soft-AP and looked up by the Tracker.
const RTLS_SSID: &str = "rtls-anchor";

/// Placeholder responder MAC — Milestone 1 replaces this with a real peer
/// (likely discovered via scan or static provisioning at build time).
const PLACEHOLDER_PEER_MAC: [u8; 6] = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];

/// Drain `FineTimingMeasurementReport` events from the Wi-Fi pubsub channel.
///
/// Owns the subscriber outright (its `'static` lifetime comes from our
/// vendored patch to `WifiController::subscribe`). Other events are ignored
/// silently — wire a real dispatcher here once we care about more than FTM.
#[embassy_executor::task]
async fn ftm_event_handler(mut sub: EventSubscriber<'static>) {
    loop {
        match sub.next_event().await {
            MessageResult::Message(EventInfo::FineTimingMeasurementReport {
                peer_mac,
                status,
                dist_est,
                ..
            }) => {
                println!(
                    "[FTM] peer={:02X?} status={} dist_est={} cm",
                    peer_mac, status, dist_est
                );
            }
            MessageResult::Message(_) => {} // other Wi-Fi events — ignore for now
            MessageResult::Lagged(n) => {
                println!("[FTM] subscriber lagged by {} events", n)
            }
        }
    }
}

/// Tracker-only loop: trigger an FTM session against the placeholder peer
/// every two seconds. Results land asynchronously in `ftm_event_handler`.
///
/// Owns `&'static mut WifiController` because `initiate_ftm` is `&mut self`
/// and embassy tasks require `'static` borrows; sharing with other tasks
/// would need an `embassy_sync::mutex::Mutex<...>`, but right now this is
/// the only writer.
#[embassy_executor::task]
async fn tracker_loop(controller: &'static mut WifiController<'static>) {
    loop {
        match controller.initiate_ftm(&PLACEHOLDER_PEER_MAC) {
            Ok(()) => println!(
                "[Tracker] FTM session initiated against {:02X?}",
                PLACEHOLDER_PEER_MAC
            ),
            Err(e) => println!("[Tracker] FTM initiation FAILED: {:?}", e),
        }
        Timer::after(Duration::from_secs(2)).await;
    }
}

/// Entry point for the ESP32-C5 RTLS node.
///
/// Boot flow:
///   1. Initialize peripherals, heap, factory MAC → derive parity-based role.
///   2. Start the esp-rtos scheduler (required by esp-radio).
///   3. Bring up Wi-Fi already configured for the chosen role.
///   4. Subscribe to events and hand the subscriber to `ftm_event_handler`.
///   5. Spawn `tracker_loop` only on Tracker nodes; Anchors just keep the
///      AP advertising via the running scheduler.
///
/// `esp-rtos`'s embassy integration is the host: it owns the time driver
/// and the thread-mode executor. `#[embassy_executor::main]` is *not* used
/// because the macro hard-codes the upstream `embassy_executor::Executor`
/// rather than `esp_rtos::embassy::Executor`.
#[esp_hal::main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());

    esp_alloc::heap_allocator!(size: 72 * 1024);

    println!("Hello from TensorCollapse ESP32-C5 RTLS Node!");
    println!("Hardware & Allocator initialized.");

    let mac_addr = efuse::base_mac_address();
    let mac = mac_addr.as_bytes();
    println!("Device MAC: {:02X?}", mac);
    // Predicate hand-tuned for our specific pair of dev boards: both have
    // mac[5] even, so the original `mac[5] % 2` rule fails to split them.
    // mac[4] bit 1 differs (0xee → 1, 0xb0 → 0), giving us one of each role.
    // This is a placeholder; production assignment will be a build-time flag
    // or a baked-in anchor-MAC table.
    let role = if (mac[4] & 0x02) != 0 {
        NodeRole::Anchor
    } else {
        NodeRole::Tracker
    };
    println!("Role (mac[4] bit 1): {:?}", role);

    // Start the preemptive scheduler before bringing up the radio.
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let sw_ints = SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
    esp_rtos::start(timg0.timer0, sw_ints.software_interrupt0);
    println!("esp-rtos scheduler started.");

    let mode_config = match role {
        NodeRole::Anchor => Config::AccessPoint(
            AccessPointConfig::default()
                .with_ssid(RTLS_SSID)
                .with_ftm_responder(true),
        ),
        NodeRole::Tracker => Config::Station(StationConfig::default().with_ssid(RTLS_SSID)),
    };

    let (controller, _interfaces) = match esp_radio::wifi::new(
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

    // Move the controller into a static slot so embassy tasks can hold
    // `&'static mut` references to it.
    static WIFI_CONTROLLER: StaticCell<WifiController<'static>> = StaticCell::new();
    let controller: &'static mut WifiController<'static> = WIFI_CONTROLLER.init(controller);

    // Subscribe BEFORE handing the controller off — the subscriber is now
    // independent (`'static`) so this doesn't borrow `controller` at all,
    // but doing it here keeps the bootstrap linear.
    let event_sub = match controller.subscribe() {
        Ok(sub) => sub,
        Err(e) => panic!("Wi-Fi event subscribe failed: {:?}", e),
    };

    // Hand control to the embassy executor hosted on esp-rtos.
    static EXECUTOR: StaticCell<esp_rtos::embassy::Executor> = StaticCell::new();
    let executor = EXECUTOR.init(esp_rtos::embassy::Executor::new());
    executor.run(|spawner: Spawner| {
        // embassy-executor 0.10: `#[task]` returns `Result<SpawnToken, _>`
        // and `Spawner::spawn` takes the token directly (infallible). Any
        // failure here means the task's static slot is already in use, so
        // a panic is correct.
        spawner.spawn(
            ftm_event_handler(event_sub).expect("spawn ftm_event_handler"),
        );
        if role == NodeRole::Tracker {
            spawner.spawn(
                tracker_loop(controller).expect("spawn tracker_loop"),
            );
        }
        // Anchor has no extra task: esp-rtos keeps the soft-AP +
        // FTM-responder firmware alive on its own scheduler.
    })
}
