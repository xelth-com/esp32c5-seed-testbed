#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::{
    delay::Delay,
    prelude::*,
};
use esp_println::println;

#[entry]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());
    let delay = Delay::new();

    println!("Hello from TensorCollapse ESP32-C5 Seed Testbed!");
    println!("Hardware initialized. Starting heartbeat loop...");

    let mut count = 0;
    loop {
        println!("Heartbeat {} - Continuous latent space mapping pending...", count);
        count += 1;
        delay.delay_millis(1000);
    }
}
