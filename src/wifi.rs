//! WiFi-Modul für ESP32 mit embassy-net
//!
//! Wiederverwendbares Modul für WiFi-Verbindungen mit automatischem Reconnect.
//!
//! # Beispiel
//! ```rust,no_run
//! let wifi = wifi::init(
//!     peripherals.WIFI,
//!     "MeinSSID",
//!     "MeinPasswort",
//! ).await?;
//!
//! // IP-Adresse erhalten
//! let ip = wifi.wait_for_ip().await;
//! info!("IP: {}", ip);
//! ```

extern crate alloc;
use alloc::boxed::Box;
use defmt::*;
use embassy_executor::Spawner;
use embassy_net::{Config, Stack, StackResources};
use embassy_time::{Duration, Timer};
use esp_hal::peripherals::WIFI;
use esp_radio::wifi::{ClientConfig, ModeConfig, WifiController, WifiEvent};

/// WiFi-Konfiguration und Stack
pub struct WifiStack {
    stack: &'static Stack<'static>,
}

impl WifiStack {
    /// Wartet auf eine gültige IP-Adresse
    pub async fn wait_for_ip(&self) -> embassy_net::Ipv4Address {
        loop {
            if let Some(config) = self.stack.config_v4() {
                return config.address.address();
            }
            Timer::after(Duration::from_millis(500)).await;
        }
    }

    /// Gibt die aktuelle IP-Adresse zurück (falls vorhanden)
    pub fn get_ip(&self) -> Option<embassy_net::Ipv4Address> {
        self.stack.config_v4().map(|c| c.address.address())
    }

    /// Gibt Zugriff auf den embassy-net Stack
    pub fn stack(&self) -> &'static Stack<'static> {
        self.stack
    }
}

/// Initialisiert WiFi mit den angegebenen Credentials
///
/// # Parameter
/// - `wifi_peripheral`: Das WIFI-Peripheral vom ESP32
/// - `ssid`: WiFi-Netzwerkname
/// - `password`: WiFi-Passwort
/// - `spawner`: Embassy-Executor Spawner für die Tasks
///
/// # Returns
/// `WifiStack` mit Zugriff auf den Netzwerk-Stack
pub async fn init(
    wifi_peripheral: WIFI<'static>,
    ssid: &'static str,
    password: &'static str,
    spawner: Spawner,
) -> Result<WifiStack, &'static str> {
    info!("WiFi-Initialisierung gestartet...");

    // Radio Init muss 'static' leben
    let radio_init: &'static _ = Box::leak(Box::new(
        esp_radio::init().map_err(|_| "Radio-Init Fehler")?,
    ));

    let (controller, interfaces) =
        esp_radio::wifi::new(radio_init, wifi_peripheral, Default::default())
            .map_err(|_| "WiFi-Init Fehler")?;

    let net_config = Config::dhcpv4(Default::default());
    let seed = 12345;

    // Stack und Runner erstellen
    let (stack, runner) = {
        use static_cell::StaticCell;
        static RESOURCES: StaticCell<StackResources<2>> = StaticCell::new();

        embassy_net::new(
            interfaces.sta,
            net_config,
            RESOURCES.init(StackResources::<2>::new()),
            seed,
        )
    };

    // Stack statisch machen
    let stack = {
        use static_cell::StaticCell;
        static STACK: StaticCell<Stack<'static>> = StaticCell::new();
        STACK.init(stack)
    };

    // WiFi-Tasks starten
    spawner
        .spawn(connection_task(controller, ssid, password))
        .map_err(|_| "Spawn connection_task Fehler")?;

    spawner
        .spawn(net_task(runner))
        .map_err(|_| "Spawn net_task Fehler")?;

    info!("WiFi-Initialisierung abgeschlossen");

    Ok(WifiStack { stack })
}

#[embassy_executor::task]
async fn connection_task(
    mut controller: WifiController<'static>,
    ssid: &'static str,
    password: &'static str,
) {
    let client_config = ClientConfig::default()
        .with_ssid(ssid.into())
        .with_password(password.into());

    controller
        .set_config(&ModeConfig::Client(client_config))
        .unwrap();
    controller.start().unwrap();

    loop {
        match controller.connect() {
            Ok(_) => {
                info!("WiFi verbunden!");
                controller.wait_for_event(WifiEvent::StaDisconnected).await;
                warn!("WiFi getrennt!");
            }
            Err(e) => error!("WiFi Connect-Fehler: {:?}", e),
        }
        Timer::after(Duration::from_secs(5)).await;
    }
}

#[embassy_executor::task]
async fn net_task(mut runner: embassy_net::Runner<'static, esp_radio::wifi::WifiDevice<'static>>) {
    runner.run().await
}
