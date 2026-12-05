use std::{io, sync::{Arc, Mutex}, time::Instant};
use esp_idf_svc::{
    eventloop::EspSystemEventLoop,
    hal::{cpu::Core, modem::Modem},
    http::{server::{Configuration as HttpConfig, EspHttpServer}, Method},
    io::Write,
    nvs::EspDefaultNvsPartition,
    sys::EspError,
    wifi::{AccessPointConfiguration, AuthMethod, BlockingWifi, Configuration, EspWifi},
    ws::FrameType,
};
use serde_json::{json, Value};

const SSID: &str = "RT-Vibra";
const PASSWORD: &str = match option_env!("RT_VIBRA_AP_PASSWORD") {
    Some(password) => password,
    None => "rtvibra-lab",
};

#[derive(Clone, Default)]
pub struct Telemetry(Arc<Mutex<Option<(Arc<Value>, Instant)>>>);

impl Telemetry {
    pub fn publish(&self, frame: Value) {
        let next = Some((Arc::new(frame), Instant::now()));
        let old = std::mem::replace(&mut *self.0.lock().unwrap(), next);
        drop(old);
    }

    fn snapshot(&self) -> Value {
        let Some((frame, received)) = self.0.lock().unwrap().clone() else {
            return json!({"link":"waiting", "lost_frames":0});
        };
        let age_ms = received.elapsed().as_millis() as u64;
        if age_ms > 3500 {
            return json!({"link":"stale", "lost_frames":0, "age_ms":age_ms});
        }
        let mut response = (*frame).clone();
        response["age_ms"] = json!(age_ms);
        response
    }
}

pub fn start(modem: Modem<'static>, telemetry: Telemetry)
    -> Result<(BlockingWifi<EspWifi<'static>>, EspHttpServer<'static>), Box<dyn std::error::Error>>
{
    let event_loop = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;
    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(modem, event_loop.clone(), Some(nvs))?,
        event_loop,
    )?;
    let invalid_wifi = || io::Error::new(io::ErrorKind::InvalidInput, "Invalid Wi-Fi settings");
    wifi.set_configuration(&Configuration::AccessPoint(AccessPointConfiguration {
        ssid: SSID.try_into().map_err(|_| invalid_wifi())?,
        password: PASSWORD.try_into().map_err(|_| invalid_wifi())?,
        auth_method: AuthMethod::WPA2Personal,
        channel: 6,
        ..Default::default()
    }))?;
    wifi.start()?;
    wifi.wait_netif_up()?;
    let address = wifi.wifi().ap_netif().get_ip_info()?.ip;
    println!("RT-Vibra: ws://{address}/ws");

    let mut server = EspHttpServer::new(&HttpConfig {
        core: Some(Core::Core0),
        stack_size: 12_288,
        max_open_sockets: 4,
        ..Default::default()
    })?;
    let http = telemetry.clone();
    server.fn_handler("/health", Method::Get, move |request| {
        let body = http.snapshot().to_string();
        request
            .into_response(200, Some("OK"), &[("Content-Type", "application/json")])?
            .write_all(body.as_bytes())
    })?;
    let ws_state = telemetry.clone();
    server.ws_handler("/ws", None, move |ws| {
        if ws.is_new() || ws.is_closed() {
            return Ok::<(), EspError>(());
        }
        let mut buffer = [0; 16];
        let (kind, length) = ws.recv(&mut buffer)?;
        // esp-idf-svc counts the terminating NUL in received text frames.
        let payload = buffer.get(..length);
        if matches!(kind, FrameType::Text(false)) && payload == Some(b"get\0".as_slice())
        {
            let message = ws_state.snapshot().to_string();
            ws.send(FrameType::Text(false), message.as_bytes())?;
        } else if matches!(kind, FrameType::Ping) && length <= buffer.len() {
            ws.send(FrameType::Pong, &buffer[..length])?;
        } else {
            ws.send(FrameType::Close, &[])?;
        }
        Ok::<(), EspError>(())
    })?;

    Ok((wifi, server))
}
