#![no_std]
#![no_main]

extern crate alloc; // defmt-rtt als externe Crate verlinken (mit Underscore statt Bindestrich!)
extern crate defmt_rtt;

use defmt::{error, info, Debug2Format};
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_backtrace as _;
// Backtrace support
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use esp_println::println;
// Frühe Debug-Ausgaben

// WiFi-Modul aus der Library verwenden
use c3_outdoor::wifi;

esp_bootloader_esp_idf::esp_app_desc!();

const SSID: &str = env!("SSID");
const PASSWORD: &str = env!("PASSWORD");

// Expliziter Panic Handler
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    println!("PANIC: {:?}", info);
    error!("PANIC: {}", Debug2Format(info));
    loop {}
}

#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    println!("Starting ESP32-C3...");

    // Hardware initialisieren
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    println!("Initializing heap...");
    esp_alloc::heap_allocator!(size: 72 * 1024);

    println!("Starting RTOS...");
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let sw_interrupt =
        esp_hal::interrupt::software::SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
    esp_rtos::start(timg0.timer0, sw_interrupt.software_interrupt0);

    println!("ESP32-C3 Outdoor-Station gestartet");
    info!("ESP32-C3 Outdoor-Station gestartet");

    // WiFi initialisieren
    println!("Initializing WiFi...");
    let wifi = wifi::init(peripherals.WIFI, SSID, PASSWORD, spawner)
        .await
        .expect("WiFi-Initialisierung fehlgeschlagen");

    println!("Waiting for IP...");
    // Auf IP-Adresse warten
    let ip = wifi.wait_for_ip().await;
    println!("IP-Adresse erhalten: {:?}", ip);
    info!("IP-Adresse erhalten: {}", ip);

    // Hauptprogramm
    loop {
        info!("Outdoor-Station läuft...");

        // Hier kannst du weitere Funktionalität hinzufügen:
        // - Sensoren auslesen
        // - HTTP-Requests senden
        // - MQTT-Messages publishen
        // - etc.

        Timer::after(Duration::from_secs(60)).await;
    }
}
