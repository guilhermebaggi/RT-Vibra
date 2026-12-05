use esp_idf_svc::{
    hal::{
        cpu::Core,
        delay::{FreeRtos, TickType},
        gpio::{InterruptType, PinDriver, Pull},
        i2c::{config::Config, I2cDriver},
        peripherals::Peripherals,
        task::{notification::Notification, thread::ThreadSpawnConfiguration},
        units::Hertz,
    },
    sys,
};
use std::{io, num::NonZeroU32, sync::{mpsc, atomic::{AtomicU32, Ordering}}, thread};

mod sample;
mod analysis;
#[path = "../../wifi_server.rs"]
mod wifi_server;

use sample::Sample;
use rt_vibra_protocol::State;
use serde_json::json;

const ADDRESS: u8 = 0x68;
const WHO_AM_I: u8 = 0x75;
const POWER_MANAGEMENT: u8 = 0x6b;
const SAMPLE_RATE_DIVIDER: u8 = 0x19;
const ACCEL_XOUT_H: u8 = 0x3b;
const INT_PIN_CFG: u8 = 0x37;
const INT_ENABLE: u8 = 0x38;
const PERIOD_US: i64 = 2_000;
const WINDOW: usize = 512;
const HOP: usize = WINDOW / 4;
const SEGMENTS: usize = WINDOW / HOP;
static DATA_READY_US: AtomicU32 = AtomicU32::new(0);
// Divider 1 (500 Hz), DLPF 2 (94 Hz), accel ±4 g. Gyro range stays at reset value.
const CONFIGURATION: [u8; 4] = [1, 2, 0, 1 << 3];

struct Window {
    samples: [Sample; WINDOW],
    elapsed_us: i64,
    start_us: i64,
    jitter_us: u64,
    missed: u64,
}

fn check_identity(bus: &mut I2cDriver<'_>, frequency: u32) -> io::Result<()> {
    let mut identity = [0];
    let timeout = TickType::new_millis(50).ticks();
    bus.write_read(ADDRESS, &[WHO_AM_I], &mut identity, timeout)
        .map_err(|error| io::Error::other(format!("I2C {frequency} Hz WHO_AM_I: {error}")))?;
    println!("I2C {frequency} Hz | WHO_AM_I=0x{:02x}", identity[0]);
    if identity[0] != ADDRESS {
        return Err(io::Error::other("Unexpected MPU6050 identity"));
    }
    Ok(())
}

#[allow(dead_code)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    run(false)
}

pub fn run(enable_wifi: bool) -> Result<(), Box<dyn std::error::Error>> {
    sys::link_patches();
    ThreadSpawnConfiguration {
        pin_to_core: Some(Core::Core1),
        priority: 6,
        ..Default::default()
    }.set()?;
    thread::Builder::new().name("acquisition".into()).stack_size(12_288)
        .spawn(move || acquire(enable_wifi).map_err(|e| io::Error::other(e.to_string())))?
        .join().map_err(|_| io::Error::other("Acquisition task panicked"))??;
    Ok(())
}

fn acquire(enable_wifi: bool) -> Result<(), Box<dyn std::error::Error>> {
    // SAFETY: UART0 is the console on this board. The call changes only its
    // baud rate and runs before the acquisition and reporting tasks start.
    sys::EspError::convert(unsafe { sys::uart_set_baudrate(sys::uart_port_t_UART_NUM_0, 230_400) })?;
    let mut peripherals = Peripherals::take()?;
    let telemetry = wifi_server::Telemetry::default();
    let _network = if enable_wifi {
        Some(wifi_server::start(peripherals.modem, telemetry.clone())?)
    } else {
        None
    };
    println!("RT-Vibra | MPU6050 diagnostic");
    FreeRtos::delay_ms(100);

    {
        // SAFETY: the 100 kHz driver is dropped before the original handles are
        // moved into the 400 kHz driver. No other task owns these peripherals.
        let mut bus = unsafe {
            I2cDriver::new(
                peripherals.i2c0.reborrow(),
                peripherals.pins.gpio21.reborrow(),
                peripherals.pins.gpio22.reborrow(),
                &Config::new().baudrate(Hertz(100_000)),
            )?
        };
        check_identity(&mut bus, 100_000)?;
    }
    let mut bus = I2cDriver::new(
        peripherals.i2c0,
        peripherals.pins.gpio21,
        peripherals.pins.gpio22,
        &Config::new().baudrate(Hertz(400_000)),
    )?;
    check_identity(&mut bus, 400_000)?;

    let timeout = TickType::new_millis(50).ticks();
    bus.write(ADDRESS, &[POWER_MANAGEMENT, 1], timeout)?;
    FreeRtos::delay_ms(100);
    let [divider, filter, gyro, accel] = CONFIGURATION;
    bus.write(
        ADDRESS,
        &[SAMPLE_RATE_DIVIDER, divider, filter, gyro, accel],
        timeout,
    )?;
    let mut readback = [0; CONFIGURATION.len()];
    bus.write_read(ADDRESS, &[SAMPLE_RATE_DIVIDER], &mut readback, timeout)?;
    if readback != CONFIGURATION {
        return Err(io::Error::other(format!("Unexpected configuration: {readback:02x?}")).into());
    }
    println!("MPU6050 | configuration verified | DATA_RDY GPIO27");

    let (free_tx, free_rx) = mpsc::sync_channel::<Box<Window>>(2);
    let (ready_tx, ready_rx) = mpsc::sync_channel::<Box<Window>>(2);
    let allocate = || Box::new(Window {
        samples: [Sample::default(); WINDOW],
        elapsed_us: 0,
        start_us: 0,
        jitter_us: 0,
        missed: 0,
    });
    let mut window = allocate();
    free_tx.send(allocate())?;
    let _reporter = thread::Builder::new().name("acq-report".into()).stack_size(16384).spawn(move || {
        let mut detector = analysis::Detector::new();
        let mut sequence = 0_u32;
        while let Ok(window) = ready_rx.recv() {
            let sample = window.samples[WINDOW - 1];
            let rate = (WINDOW - 1) as f64 * 1_000_000.0 / window.elapsed_us as f64;
            let (jitter, missed) = (window.jitter_us, window.missed);
            // SAFETY: esp_timer_get_time reads the monotonic clock.
            let started = unsafe { sys::esp_timer_get_time() };
            let (p, wave) = detector.analyze(&window);
            let processing = unsafe { sys::esp_timer_get_time() } - started;
            if free_tx.send(window).is_err() {
                break;
            }
            println!(
                "window={WINDOW} rate_hz={rate:.2} jitter_us={jitter} missed_est={missed} accel_mg={:?}",
                sample.acceleration_mg()
            );
            let state = match p.state {
                State::Starting => "starting",
                State::Calibrating => "calibrating",
                State::Normal => "normal",
                State::Alert => "alert",
                State::Anomaly => "anomaly",
                State::SensorFault => "sensor_fault",
            };
            let frame = json!({
                "link": "live", "age_ms": 0, "lost_frames": 0,
                "sequence": sequence, "timestamp_ms": p.timestamp_ms, "state": state,
                "rms_mg": p.rms_mg, "peak_mg": p.peak_mg, "deviation_mg": p.deviation_mg,
                "dominant_mhz": if p.dominant_mhz == 0 { 0 } else {
                    (f64::from(p.dominant_mhz) * rate / 500.0).round() as u32
                },
                "spectral_peak_mg": p.spectral_peak_mg, "band_rms_mg": p.band_rms_mg,
                "impacts": p.impacts, "missed": p.missed, "jitter_us": p.jitter_us,
                "processing_us": processing, "sample_hz": rate, "window": WINDOW,
                "wave": wave.as_slice(), "spectrum": p.spectrum.as_slice()
            });
            if enable_wifi {
                telemetry.publish(frame.clone());
            }
            println!("{frame}");
            sequence = sequence.wrapping_add(1);
        }
    })?;

    let notification = Notification::new();
    let notifier = notification.notifier();
    let mut data_ready = PinDriver::input(peripherals.pins.gpio27, Pull::Down)?;
    data_ready.set_interrupt_type(InterruptType::PosEdge)?;
    // SAFETY: the callback uses only the HAL's ISR-aware notification. The GPIO
    // driver unsubscribes before the notification registered to this task drops.
    unsafe {
        data_ready.subscribe(move || {
            // esp_timer_get_time is safe in ISR context. The low word wraps
            // naturally and is extended by the receiving task.
            DATA_READY_US.store(sys::esp_timer_get_time() as u32, Ordering::Relaxed);
            notifier.notify_and_yield(NonZeroU32::MIN);
        })?;
    }
    data_ready.enable_interrupt()?;
    bus.write(ADDRESS, &[INT_PIN_CFG, 0], timeout)?;
    bus.write(ADDRESS, &[INT_ENABLE, 1], timeout)?;
    let mut count = 0;
    let mut segment_start = [0; SEGMENTS];
    let mut segment_jitter = [0_u64; SEGMENTS];
    let mut previous_us = None;
    let mut missed = 0_u64;
    loop {
        if notification.wait(timeout).is_none() {
            count = 0;
            missed += 1;
            previous_us = None;
            println!("DATA_RDY timeout");
            continue;
        }
        // SAFETY: esp_timer_get_time reads the ESP-IDF monotonic clock.
        let received_us = unsafe { sys::esp_timer_get_time() };
        let edge_us = DATA_READY_US.load(Ordering::Relaxed);
        let now_us = received_us - i64::from((received_us as u32).wrapping_sub(edge_us));
        let mut registers = [0; 6];
        let read = bus.write_read(ADDRESS, &[ACCEL_XOUT_H], &mut registers, timeout);
        data_ready.enable_interrupt()?;
        if let Some(previous) = previous_us.replace(now_us) {
            let interval = now_us - previous;
            if interval >= PERIOD_US * 3 / 2 {
                missed += ((interval + PERIOD_US / 2) / PERIOD_US - 1) as u64;
                count = 0;
            } else if count > 0 {
                let segment = count / HOP;
                segment_jitter[segment] = segment_jitter[segment].max(interval.abs_diff(PERIOD_US));
            }
        }
        if read.is_err() {
            missed += 1;
            count = 0;
            continue;
        }
        if count % HOP == 0 {
            segment_start[count / HOP] = now_us;
            if count == 0 {
                segment_jitter.fill(0);
            }
        }
        window.samples[count] = Sample::from_registers(registers);
        count += 1;
        if count == WINDOW {
            match free_rx.try_recv() {
                Ok(mut next) => {
                    next.samples[..WINDOW - HOP].copy_from_slice(&window.samples[HOP..]);
                    window.elapsed_us = now_us - segment_start[0];
                    window.start_us = segment_start[0];
                    window.jitter_us = segment_jitter.into_iter().max().unwrap_or(0);
                    window.missed = missed;
                    ready_tx.try_send(window)?;
                    window = next;
                }
                Err(mpsc::TryRecvError::Empty) => window.samples.copy_within(HOP.., 0),
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Err(io::Error::other("Acquisition reporter stopped").into());
                }
            }
            count = WINDOW - HOP;
            segment_start.rotate_left(1);
            segment_jitter.rotate_left(1);
            segment_jitter[SEGMENTS - 1] = 0;
        }
    }
}
