use std::time::{Duration, Instant};

use eframe::egui;

use crate::model::{
    read_input_source, BatteryView, DetailView, EnergyUnit, InputSource, TimeRange, Units,
};
use crate::widgets;

const HELP: &str = "\
Watt Pulse - modern interactive battery viewer

USAGE:
    watt_pulse [OPTIONS]

OPTIONS:
    -d, --delay <SECONDS>    Delay between updates in seconds [default: 1]
    -u, --units <UNITS>      Measurement units: human | si [default: human]
    -h, --help               Print this help message

CONTROLS:
    Left / Right    Switch between batteries
    Space           Pause / resume updates
    Q / Esc         Quit
";

#[derive(Debug, Clone)]
pub struct Config {
    pub delay: Duration,
    pub units: Units,
}

impl Config {
    pub fn from_env() -> Result<Option<Config>, String> {
        let mut config = Config {
            delay: Duration::from_secs(1),
            units: Units::Human,
        };

        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => {
                    print!("{}", HELP);
                    return Ok(None);
                }
                "-d" | "--delay" => {
                    let raw = args.next().ok_or_else(|| "--delay requires a value".to_string())?;
                    config.delay = parse_delay(&raw)?;
                }
                value if value.starts_with("--delay=") => {
                    config.delay = parse_delay(&value["--delay=".len()..])?;
                }
                "-u" | "--units" => {
                    let raw = args.next().ok_or_else(|| "--units requires a value".to_string())?;
                    config.units = parse_units(&raw)?;
                }
                value if value.starts_with("--units=") => {
                    config.units = parse_units(&value["--units=".len()..])?;
                }
                "-v" | "--verbose" => {}
                other => return Err(format!("unknown argument '{}' (try --help)", other)),
            }
        }

        Ok(Some(config))
    }
}

fn parse_delay(raw: &str) -> Result<Duration, String> {
    match raw.parse::<u64>() {
        Ok(seconds) if seconds > 0 => Ok(Duration::from_secs(seconds)),
        _ => Err(format!("'{}' isn't a positive number of seconds", raw)),
    }
}

fn parse_units(raw: &str) -> Result<Units, String> {
    match raw.to_ascii_lowercase().as_str() {
        "human" => Ok(Units::Human),
        "si" => Ok(Units::Si),
        _ => Err(format!("'{}' isn't a valid units value (use human or si)", raw)),
    }
}

pub struct WattPulseApp {
    config: Config,
    manager: Option<battery::Manager>,
    batteries: Vec<BatteryView>,
    selected: usize,
    last_refresh: Instant,
    paused: bool,
    input_source: Option<InputSource>,
    error: Option<String>,
    selected_detail: Option<DetailView>,
    selected_range: TimeRange,
    energy_unit: EnergyUnit,
}

impl WattPulseApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: Config) -> Self {
        widgets::configure(&cc.egui_ctx);

        let mut manager = None;
        let mut batteries = Vec::new();
        let mut error = None;

        match battery::Manager::new() {
            Ok(mgr) => match mgr.batteries() {
                Ok(found) => {
                    for item in found {
                        match item {
                            Ok(bat) => batteries.push(BatteryView::new(bat)),
                            Err(e) => eprintln!("watt_pulse: failed to read battery: {}", e),
                        }
                    }
                    if batteries.is_empty() {
                        error = Some("No batteries detected on this system.".to_string());
                    }
                    manager = Some(mgr);
                }
                Err(e) => error = Some(format!("Unable to enumerate batteries: {}", e)),
            },
            Err(e) => error = Some(format!("Unable to initialize battery manager: {}", e)),
        }

        let mut app = WattPulseApp {
            config,
            manager,
            batteries,
            selected: 0,
            last_refresh: Instant::now(),
            paused: false,
            input_source: None,
            error,
            selected_detail: None,
            selected_range: TimeRange::OneMinute,
            energy_unit: EnergyUnit::MWh,
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        // On Windows a battery handle/tag can become stale when the charger state
        // changes. Re-enumerate the device instead of refreshing a dead handle.
        let refreshed = self.refresh_batteries();
        if !refreshed {
            if let Some(manager) = self.manager.as_mut() {
                for view in &mut self.batteries {
                    if let Err(e) = view.update(manager) {
                        eprintln!("watt_pulse: refresh failed: {}", e);
                    }
                }
            }
        }
        self.input_source = read_input_source();
    }

    fn refresh_batteries(&mut self) -> bool {
        #[cfg(target_os = "windows")]
        {
            use crate::model::BatteryView;

            let manager = match self.manager.as_ref() {
                Some(manager) => manager,
                None => return false,
            };
            let found = match manager.batteries() {
                Ok(found) => found,
                Err(e) => {
                    eprintln!("watt_pulse: battery re-enumeration failed: {}", e);
                    return false;
                }
            };

            let mut refreshed = Vec::new();
            for item in found {
                match item {
                    Ok(battery) => refreshed.push(BatteryView::new(battery)),
                    Err(e) => eprintln!("watt_pulse: failed to read battery: {}", e),
                }
            }

            if refreshed.is_empty() {
                return false;
            }

            for view in &mut refreshed {
                if let Some(old) = self
                    .batteries
                    .iter()
                    .find(|old| old.title() == view.title())
                {
                    view.voltage = old.voltage.clone();
                    view.current = old.current.clone();
                    view.power = old.power.clone();
                    view.temperature = old.temperature.clone();
                }
                if let Err(e) = view.refresh_data() {
                    eprintln!("watt_pulse: refresh failed: {}", e);
                }
            }

            if self.selected >= refreshed.len() {
                self.selected = 0;
            }
            self.batteries = refreshed;
            true
        }

        #[cfg(not(target_os = "windows"))]
        {
            false
        }
    }

    fn switch_tab(&mut self, forward: bool) {
        let len = self.batteries.len();
        if len == 0 {
            return;
        }
        if forward {
            self.selected = (self.selected + 1) % len;
        } else {
            self.selected = if self.selected == 0 {
                len - 1
            } else {
                self.selected - 1
            };
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let (next, prev, quit, space) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::Q) || i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Space),
            )
        });

        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if next {
            self.switch_tab(true);
        }
        if prev {
            self.switch_tab(false);
        }
        if space {
            self.paused = !self.paused;
        }
    }

    fn maybe_refresh(&mut self, ctx: &egui::Context) {
        if self.batteries.is_empty() {
            return;
        }

        let delay = self.config.delay;
        if !self.paused && self.last_refresh.elapsed() >= delay {
            self.refresh();
            self.last_refresh = Instant::now();
        }

        if !self.paused {
            let remaining = delay.saturating_sub(self.last_refresh.elapsed());
            ctx.request_repaint_after(remaining);
        }
    }

    fn show_empty(&self, ui: &mut egui::Ui) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(widgets::BG))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter();
                painter.text(
                    rect.center() - egui::vec2(0.0, 12.0),
                    egui::Align2::CENTER_CENTER,
                    "No battery found",
                    egui::FontId::proportional(22.0),
                    widgets::TEXT,
                );
                let message = self
                    .error
                    .clone()
                    .unwrap_or_else(|| "Unable to read any battery.".to_string());
                painter.text(
                    rect.center() + egui::vec2(0.0, 20.0),
                    egui::Align2::CENTER_CENTER,
                    message,
                    egui::FontId::proportional(13.0),
                    widgets::TEXT_DIM,
                );
            });
    }
}

impl eframe::App for WattPulseApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let bg = widgets::BG;
        [
            bg.r() as f32 / 255.0,
            bg.g() as f32 / 255.0,
            bg.b() as f32 / 255.0,
            1.0,
        ]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_keys(&ctx);
        self.maybe_refresh(&ctx);

        if self.batteries.is_empty() {
            self.show_empty(ui);
            return;
        }

        let mut selected = self.selected;
        let mut units = self.config.units;
        let mut paused = self.paused;
        let mut delay = self.config.delay;

        widgets::top_bar(
            ui,
            &self.batteries,
            &mut selected,
            &mut units,
            &mut paused,
            &mut delay,
        );
        self.selected = selected;
        self.config.units = units;
        self.paused = paused;
        self.config.delay = delay;

        if self.selected >= self.batteries.len() {
            self.selected = 0;
        }
        let view = &self.batteries[self.selected];

        egui::Panel::left("info_sidebar")
            .resizable(false)
            .exact_size(378.0)
            .frame(
                egui::Frame::new()
                    .fill(widgets::BG)
                    .inner_margin(egui::Margin {
                        left: 18,
                        right: 8,
                        top: 6,
                        bottom: 14,
                    }),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        widgets::sidebar(ui, view, self.config.units, self.input_source.as_ref());
                    });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(widgets::BG)
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: 18,
                        top: 6,
                        bottom: 14,
                    }),
            )
            .show(ui, |ui| {
                widgets::charts(
                    ui,
                    view,
                    self.config.units,
                    self.config.delay,
                    &mut self.selected_detail,
                    &mut self.selected_range,
                    &mut self.energy_unit,
                );
            });
    }
}
