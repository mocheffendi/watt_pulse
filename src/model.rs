use std::collections::VecDeque;
use std::time::Duration;

use battery::units::electric_potential::volt;
use battery::units::power::watt;
use battery::units::thermodynamic_temperature::degree_celsius;

pub const HISTORY_LEN: usize = 22000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    Human,
    Si,
}

impl Units {
    pub fn label(self) -> &'static str {
        match self {
            Units::Human => "Human",
            Units::Si => "SI",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricKind {
    Voltage,
    Current,
    Wattage,
    Temperature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailView {
    Metric(MetricKind),
    BatteryHealth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnergyUnit {
    MWh,
    MAh,
}

impl EnergyUnit {
    pub fn label(self) -> &'static str {
        match self {
            EnergyUnit::MWh => "mWh",
            EnergyUnit::MAh => "mAh",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeRange {
    OneMinute,
    TenMinutes,
    OneHour,
    SixHours,
}

impl TimeRange {
    pub const ALL: [TimeRange; 4] = [
        TimeRange::OneMinute,
        TimeRange::TenMinutes,
        TimeRange::OneHour,
        TimeRange::SixHours,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TimeRange::OneMinute => "1m",
            TimeRange::TenMinutes => "10m",
            TimeRange::OneHour => "1h",
            TimeRange::SixHours => "6h",
        }
    }

    pub fn seconds(self) -> u64 {
        match self {
            TimeRange::OneMinute => 60,
            TimeRange::TenMinutes => 10 * 60,
            TimeRange::OneHour => 60 * 60,
            TimeRange::SixHours => 6 * 60 * 60,
        }
    }
}

#[derive(Debug, Clone)]
pub struct History {
    values: VecDeque<f64>,
    pub enabled: bool,
}

impl History {
    pub fn new() -> Self {
        History {
            values: VecDeque::with_capacity(HISTORY_LEN),
            enabled: true,
        }
    }

    pub fn push(&mut self, value: f64) {
        if self.values.len() == HISTORY_LEN {
            self.values.pop_front();
        }
        self.values.push_back(value);
    }

    pub fn values(&self) -> &VecDeque<f64> {
        &self.values
    }

    pub fn latest(&self) -> Option<f64> {
        self.values.back().copied()
    }

    pub fn recent_values(&self, range: TimeRange, sample_delay: Duration) -> Vec<f64> {
        let secs = sample_delay.as_secs().max(1);
        let mut count = (range.seconds() / secs) as usize;
        if count < 2 {
            count = 2;
        }
        let count = count.min(self.values.len());
        self.values
            .iter()
            .rev()
            .take(count)
            .copied()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    }
}

#[derive(Debug)]
pub struct BatteryView {
    pub battery: battery::Battery,
    pub voltage: History,
    pub current: History,
    pub power: History,
    pub temperature: History,
}

impl BatteryView {
    pub fn new(battery: battery::Battery) -> Self {
        BatteryView {
            battery,
            voltage: History::new(),
            current: History::new(),
            power: History::new(),
            temperature: History::new(),
        }
    }

    pub fn update(&mut self, manager: &mut battery::Manager) -> battery::Result<()> {
        manager.refresh(&mut self.battery)?;
        self.refresh_data()
    }

    pub fn refresh_data(&mut self) -> battery::Result<()> {
        let voltage = self.battery.voltage().get::<volt>();
        let temperature = self
            .battery
            .temperature()
            .map(|temp| f64::from(temp.get::<degree_celsius>()))
            .or_else(read_thermal_zone_celsius);
        let power = self.battery.energy_rate().get::<watt>();
        let current = if voltage.abs() > 0.01 {
            power / voltage
        } else {
            0.0
        };

        self.voltage.push(f64::from(voltage));
        self.current.push(f64::from(current));
        self.power.push(f64::from(power));

        match temperature {
            Some(temp) => {
                self.temperature.push(temp);
                self.temperature.enabled = true;
            }
            None => self.temperature.enabled = false,
        }

        Ok(())
    }

    pub fn title(&self) -> String {
        if let Some(model) = self.battery.model() {
            return model.to_string();
        }
        if let Some(vendor) = self.battery.vendor() {
            return vendor.to_string();
        }
        if let Some(sn) = self.battery.serial_number() {
            return sn.to_string();
        }
        "Unknown battery".to_string()
    }

    pub fn state_label(&self) -> String {
        format!("{}", self.battery.state())
    }

}

#[derive(Debug, Clone, Default)]
pub struct InputSource {
    pub name: String,
    pub kind: String,
    pub online: bool,
    pub voltage: Option<f32>,
    pub current: Option<f32>,
    pub power: Option<f32>,
}

impl InputSource {
    pub fn short_name(&self) -> &str {
        self.name
            .strip_prefix("ucsi-source-psy-")
            .unwrap_or(&self.name)
    }

    #[cfg(target_os = "linux")]
    fn score(&self) -> u8 {
        let has_metrics = self.voltage.is_some() || self.current.is_some() || self.power.is_some();
        if self.online && has_metrics {
            3
        } else if self.online {
            2
        } else if has_metrics {
            1
        } else {
            0
        }
    }
}

#[cfg(target_os = "linux")]
pub fn read_input_source() -> Option<InputSource> {
    use std::fs;
    use std::path::Path;

    fn read_trimmed(path: &Path) -> Option<String> {
        fs::read_to_string(path).ok().map(|s| s.trim().to_string())
    }

    fn read_num(path: &Path) -> Option<f32> {
        read_trimmed(path)?.parse::<f64>().ok().map(|v| v as f32)
    }

    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    let mut best: Option<InputSource> = None;

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let kind = read_trimmed(&path.join("type")).unwrap_or_default();
        if kind.eq_ignore_ascii_case("Battery") {
            continue;
        }

        let online = read_trimmed(&path.join("online"))
            .map(|value| value == "1")
            .unwrap_or(false);

        let voltage = read_num(&path.join("voltage_now"))
            .filter(|value| *value > 0.0)
            .map(|value| value / 1_000_000.0);
        let mut current = read_num(&path.join("current_now"))
            .filter(|value| *value != 0.0)
            .map(|value| value.abs() / 1_000_000.0);
        let mut power = read_num(&path.join("power_now"))
            .filter(|value| *value != 0.0)
            .map(|value| value.abs() / 1_000_000.0);

        if current.is_none() {
            if let (Some(power), Some(voltage)) = (power, voltage) {
                if voltage > 0.01 {
                    current = Some(power / voltage);
                }
            }
        }
        if power.is_none() {
            if let (Some(voltage), Some(current)) = (voltage, current) {
                power = Some(voltage * current);
            }
        }

        let candidate = InputSource {
            name,
            kind,
            online,
            voltage,
            current,
            power,
        };
        if candidate.score() == 0 {
            continue;
        }
        if best
            .as_ref()
            .map(|current_best| candidate.score() > current_best.score())
            .unwrap_or(true)
        {
            best = Some(candidate);
        }
    }

    best
}

#[cfg(target_os = "windows")]
pub fn read_input_source() -> Option<InputSource> {
    #[repr(C)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
    }

    let mut status = SystemPowerStatus {
        ac_line_status: 255,
        battery_flag: 255,
        battery_life_percent: 255,
        system_status_flag: 0,
        battery_life_time: u32::MAX,
        battery_full_life_time: u32::MAX,
    };

    // SAFETY: `status` is a properly initialized SYSTEM_POWER_STATUS-sized struct.
    let ok = unsafe { GetSystemPowerStatus(&mut status as *mut SystemPowerStatus) };
    if ok == 0 {
        return None;
    }

    let online = match status.ac_line_status {
        0 => false,
        1 => true,
        _ => false, // 255 = unknown
    };

    Some(InputSource {
        name: "AC Power".to_string(),
        kind: "Mains".to_string(),
        online,
        voltage: None,
        current: None,
        power: None,
    })
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn read_input_source() -> Option<InputSource> {
    None
}

#[cfg(target_os = "linux")]
pub fn read_thermal_zone_celsius() -> Option<f64> {
    use std::fs;

    let mut best: Option<(u8, f64)> = None;
    for entry in fs::read_dir("/sys/class/thermal").ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("thermal_zone") {
            continue;
        }

        let path = entry.path();
        let raw = match fs::read_to_string(path.join("temp")) {
            Ok(value) => value,
            Err(_) => continue,
        };
        let raw = match raw.trim().parse::<f64>() {
            Ok(value) => value,
            Err(_) => continue,
        };

        // Kernel thermal zones usually report millidegrees Celsius.
        let celsius = if raw > 1000.0 || raw < -1000.0 { raw / 1000.0 } else { raw };
        if !(-40.0..=150.0).contains(&celsius) {
            continue;
        }

        let zone_type = fs::read_to_string(path.join("type"))
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let score = if zone_type.contains("acpitz") {
            4
        } else if zone_type.contains("pkg") || zone_type.contains("x86") || zone_type.contains("cpu") {
            3
        } else if zone_type.contains("soc") || zone_type.contains("tz") {
            2
        } else {
            1
        };

        if best.map(|(best_score, _)| score > best_score).unwrap_or(true) {
            best = Some((score, celsius));
        }
    }

    best.map(|(_, celsius)| celsius)
}

#[cfg(target_os = "windows")]
pub fn read_thermal_zone_celsius() -> Option<f64> {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    struct Cache {
        value: Option<f64>,
        last_check: Option<Instant>,
        in_flight: bool,
    }

    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        Mutex::new(Cache {
            value: None,
            last_check: None,
            in_flight: false,
        })
    });

    let mut guard = cache.lock().ok()?;
    let stale = guard
        .last_check
        .map(|time| time.elapsed() >= Duration::from_secs(10))
        .unwrap_or(true);
    let cached = guard.value;

    if stale && !guard.in_flight {
        guard.in_flight = true;
        guard.last_check = Some(Instant::now());
        drop(guard);

        std::thread::spawn(|| {
            let new_value = read_thermal_zone_celsius_sync();
            if let Ok(mut guard) = CACHE
                .get_or_init(|| {
                    Mutex::new(Cache {
                        value: None,
                        last_check: None,
                        in_flight: false,
                    })
                })
                .lock()
            {
                if new_value.is_some() {
                    guard.value = new_value;
                }
                guard.in_flight = false;
                guard.last_check = Some(Instant::now());
            }
        });
    }

    cached
}

#[cfg(target_os = "windows")]
fn read_thermal_zone_celsius_sync() -> Option<f64> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "$t = Get-CimInstance -Namespace root\\wmi -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty CurrentTemperature; if ($null -ne $t) { $t }",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let tenths_kelvin = raw.parse::<f64>().ok()?;
    let celsius = (tenths_kelvin / 10.0) - 273.15;
    if (-40.0..=150.0).contains(&celsius) {
        Some(celsius)
    } else {
        None
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn read_thermal_zone_celsius() -> Option<f64> {
    None
}

pub fn format_duration(duration: Option<Duration>) -> String {
    match duration {
        Some(duration) => {
            let total = duration.as_secs();
            if total == 0 {
                return "0s".to_string();
            }
            let hours = total / 3600;
            let minutes = (total % 3600) / 60;
            let seconds = total % 60;
            let mut parts = Vec::new();
            if hours > 0 {
                parts.push(format!("{}h", hours));
            }
            if minutes > 0 {
                parts.push(format!("{}m", minutes));
            }
            if seconds > 0 || parts.is_empty() {
                parts.push(format!("{}s", seconds));
            }
            parts.join(" ")
        }
        None => "N/A".to_string(),
    }
}


