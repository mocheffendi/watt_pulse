use std::collections::VecDeque;
use std::time::Duration;

use battery::units::electric_potential::volt;
use battery::units::power::watt;
use battery::units::thermodynamic_temperature::degree_celsius;

pub const HISTORY_LEN: usize = 512;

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

#[derive(Debug)]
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

        let voltage = self.battery.voltage().get::<volt>();
        let power = self.battery.energy_rate().get::<watt>();
        let current = if voltage.abs() > 0.01 {
            power / voltage
        } else {
            0.0
        };

        self.voltage.push(f64::from(voltage));
        self.current.push(f64::from(current));
        self.power.push(f64::from(power));

        match self.battery.temperature() {
            Some(temp) => {
                self.temperature
                    .push(f64::from(temp.get::<degree_celsius>()));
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

#[cfg(not(target_os = "linux"))]
pub fn read_input_source() -> Option<InputSource> {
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
