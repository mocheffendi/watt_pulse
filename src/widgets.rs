use std::time::Duration;

use battery::units::electric_potential::volt;
use battery::units::energy::{joule, watt_hour};
use battery::units::power::watt;
use battery::units::ratio::{percent, ratio};
use battery::units::time::second;
use battery::units::Unit;
use battery::State;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, Response, RichText,
    Sense, Shape, Stroke, Ui, Vec2,
};
use egui::epaint::{PathShape, PathStroke, Shadow};

use crate::model::{
    format_duration, BatteryView, DetailView, EnergyUnit, History, InputSource, MetricKind, TimeRange,
    Units,
};

use std::sync::RwLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub bg_top: Color32,
    pub card_bg: Color32,
    pub card_hover: Color32,
    pub track: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
    pub violet: Color32,
}

fn dark_palette() -> Palette {
    Palette {
        bg: Color32::from_rgb(9, 13, 26),
        bg_top: Color32::from_rgb(13, 18, 36),
        card_bg: Color32::from_rgb(18, 25, 46),
        card_hover: Color32::from_rgb(25, 35, 62),
        track: Color32::from_rgb(30, 42, 68),
        border: Color32::from_rgb(36, 50, 82),
        text: Color32::from_rgb(230, 237, 247),
        text_dim: Color32::from_rgb(139, 154, 180),
        text_faint: Color32::from_rgb(92, 107, 134),
        accent: Color32::from_rgb(56, 189, 248),
        green: Color32::from_rgb(52, 211, 153),
        amber: Color32::from_rgb(251, 191, 36),
        red: Color32::from_rgb(248, 113, 113),
        violet: Color32::from_rgb(167, 139, 250),
    }
}

fn light_palette() -> Palette {
    Palette {
        bg: Color32::from_rgb(242, 246, 252),
        bg_top: Color32::from_rgb(232, 238, 248),
        card_bg: Color32::from_rgb(255, 255, 255),
        card_hover: Color32::from_rgb(244, 248, 255),
        track: Color32::from_rgb(220, 228, 240),
        border: Color32::from_rgb(210, 220, 235),
        text: Color32::from_rgb(30, 41, 59),
        text_dim: Color32::from_rgb(71, 85, 105),
        text_faint: Color32::from_rgb(100, 116, 139),
        accent: Color32::from_rgb(14, 165, 233),
        green: Color32::from_rgb(16, 185, 129),
        amber: Color32::from_rgb(217, 119, 6),
        red: Color32::from_rgb(239, 68, 68),
        violet: Color32::from_rgb(124, 58, 237),
    }
}

static THEME_MODE: RwLock<ThemeMode> = RwLock::new(ThemeMode::Dark);
static PALETTE: RwLock<Palette> = RwLock::new(Palette {
    bg: Color32::from_rgb(9, 13, 26),
    bg_top: Color32::from_rgb(13, 18, 36),
    card_bg: Color32::from_rgb(18, 25, 46),
    card_hover: Color32::from_rgb(25, 35, 62),
    track: Color32::from_rgb(30, 42, 68),
    border: Color32::from_rgb(36, 50, 82),
    text: Color32::from_rgb(230, 237, 247),
    text_dim: Color32::from_rgb(139, 154, 180),
    text_faint: Color32::from_rgb(92, 107, 134),
    accent: Color32::from_rgb(56, 189, 248),
    green: Color32::from_rgb(52, 211, 153),
    amber: Color32::from_rgb(251, 191, 36),
    red: Color32::from_rgb(248, 113, 113),
    violet: Color32::from_rgb(167, 139, 250),
});

fn palette() -> Palette {
    *PALETTE.read().unwrap()
}

pub fn set_theme_mode(mode: ThemeMode) {
    *THEME_MODE.write().unwrap() = mode;
    *PALETTE.write().unwrap() = match mode {
        ThemeMode::Dark => dark_palette(),
        ThemeMode::Light => light_palette(),
    };
}


pub fn bg() -> Color32 { palette().bg }
pub fn bg_top() -> Color32 { palette().bg_top }
pub fn card_bg() -> Color32 { palette().card_bg }
pub fn track() -> Color32 { palette().track }
pub fn border() -> Color32 { palette().border }
pub fn text_color() -> Color32 { palette().text }
pub fn text_dim() -> Color32 { palette().text_dim }
pub fn text_faint() -> Color32 { palette().text_faint }
pub fn accent() -> Color32 { palette().accent }
pub fn green() -> Color32 { palette().green }
pub fn amber() -> Color32 { palette().amber }
pub fn red() -> Color32 { palette().red }
pub fn violet() -> Color32 { palette().violet }

pub fn configure(ctx: &egui::Context, mode: ThemeMode) {
    set_theme_mode(mode);
    let p = palette();

    let mut visuals = match mode {
        ThemeMode::Dark => egui::Visuals::dark(),
        ThemeMode::Light => egui::Visuals::light(),
    };
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.card_bg;
    visuals.faint_bg_color = p.card_bg;
    visuals.extreme_bg_color = p.bg;
    visuals.override_text_color = Some(p.text);
    visuals.hyperlink_color = p.accent;
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.window_shadow = Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(60),
    };

    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_dim);

    visuals.widgets.inactive.bg_fill = p.card_bg;
    visuals.widgets.inactive.weak_bg_fill = p.card_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_dim);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);

    visuals.widgets.hovered.bg_fill = p.card_hover;
    visuals.widgets.hovered.weak_bg_fill = p.card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.75));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);

    visuals.widgets.active.bg_fill = p.card_hover;
    visuals.widgets.active.weak_bg_fill = p.card_hover;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);

    visuals.selection.bg_fill = p.accent.gamma_multiply(0.30);
    visuals.selection.stroke = Stroke::new(1.0, p.accent);

    ctx.set_theme(match mode {
        ThemeMode::Dark => egui::ThemePreference::Dark,
        ThemeMode::Light => egui::ThemePreference::Light,
    });
    ctx.set_visuals(visuals);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 5.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.window_margin = Margin::same(16);
    });
}

fn card() -> Frame {
    Frame::new()
        .fill(card_bg())
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(14))
        .stroke(Stroke::new(1.0, border()))
        .shadow(Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(70),
        })
}

fn soc_color(soc: f32) -> Color32 {
    if soc > 0.3 {
        green()
    } else if soc > 0.15 {
        amber()
    } else {
        red()
    }
}

pub fn top_bar(
    ui: &mut Ui,
    views: &[BatteryView],
    selected: &mut usize,
    units: &mut Units,
    paused: &mut bool,
    delay: &mut Duration,
    theme_mode: &mut ThemeMode,
) {
    egui::Panel::top("top_bar")
        .frame(
            Frame::new()
                .fill(bg_top())
                .inner_margin(Margin {
                    left: 20,
                    right: 20,
                    top: 12,
                    bottom: 12,
                }),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                brand(ui);
                ui.add_space(16.0);

                ui.spacing_mut().item_spacing.x = 6.0;
                for (index, view) in views.iter().enumerate() {
                    if tab_button(ui, view, *selected == index) {
                        *selected = index;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    let pause_active = *paused;
                    if pill_button(ui, if pause_active { "Resume" } else { "Pause" }, pause_active, amber())
                        .on_hover_text("Pause or resume battery updates (Space)")
                        .clicked()
                    {
                        *paused = !*paused;
                    }

                    let delay_text = format!("Refresh {}s", delay.as_secs());
                    if pill_button(ui, &delay_text, false, accent())
                        .on_hover_text("Click to cycle refresh interval")
                        .clicked()
                    {
                        *delay = next_delay(*delay);
                    }

                    let theme_label = match *theme_mode {
                        ThemeMode::Dark => "Light mode",
                        ThemeMode::Light => "Dark mode",
                    };
                    if pill_button(ui, theme_label, false, violet())
                        .on_hover_text("Switch between dark and light theme")
                        .clicked()
                    {
                        *theme_mode = theme_mode.toggle();
                    }

                    units_toggle(ui, units);
                });
            });
        });
}

fn brand(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(9), accent());
    // Simple bolt glyph drawn with a closed polygon.
    let c = rect.center();
    let bolt = vec![
        c + Vec2::new(2.5, -9.0),
        c + Vec2::new(-5.0, 1.0),
        c + Vec2::new(-0.5, 1.0),
        c + Vec2::new(-2.5, 9.0),
        c + Vec2::new(5.0, -1.5),
        c + Vec2::new(0.5, -1.5),
    ];
    painter.add(Shape::Path(PathShape {
        points: bolt,
        closed: true,
        fill: bg(),
        stroke: PathStroke::NONE,
    }));

    ui.add_space(6.0);
    ui.spacing_mut().item_spacing.x = 3.0;
    ui.label(RichText::new("Watt").size(19.0).color(text_color()).strong());
    ui.label(RichText::new("Pulse").size(19.0).color(accent()).strong());
}

fn tab_button(ui: &mut Ui, view: &BatteryView, selected: bool) -> bool {
    let pct = view.battery.state_of_charge().get::<percent>();
    let text = format!("{}  Ã‚Â·  {:.0}%", view.title(), pct);

    let (fill, stroke, color) = if selected {
        (
            accent().gamma_multiply(0.18),
            Stroke::new(1.0, accent().gamma_multiply(0.85)),
            text_color(),
        )
    } else {
        (card_bg(), Stroke::new(1.0, border()), text_dim())
    };

    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(color))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(10))
            .min_size(Vec2::new(0.0, 32.0)),
    )
    .clicked()
}

fn pill_button(ui: &mut Ui, text: &str, active: bool, accent: Color32) -> Response {
    let (fill, stroke, color) = if active {
        (
            accent.gamma_multiply(0.18),
            Stroke::new(1.0, accent.gamma_multiply(0.8)),
            accent,
        )
    } else {
        (card_bg(), Stroke::new(1.0, border()), text_dim())
    };

    ui.add(
        egui::Button::new(RichText::new(text).size(12.5).color(color))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(9))
            .min_size(Vec2::new(0.0, 30.0)),
    )
}

fn units_toggle(ui: &mut Ui, units: &mut Units) {
    let width = 2.0 * 52.0 + 2.0 + 8.0;
    ui.allocate_ui_with_layout(
        Vec2::new(width, 32.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            Frame::new()
                .fill(bg())
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(3))
                .stroke(Stroke::new(1.0, border()))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for option in [Units::Human, Units::Si] {
                            let selected = *units == option;
                            let button = egui::Button::new(
                                RichText::new(option.label())
                                    .size(12.0)
                                    .color(if selected { bg() } else { text_dim() }),
                            )
                            .fill(if selected { accent() } else { Color32::TRANSPARENT })
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(7))
                            .min_size(Vec2::new(52.0, 24.0));

                            if ui.add(button).clicked() {
                                *units = option;
                            }
                        }
                    });
                });
        },
    );
}

fn next_delay(current: Duration) -> Duration {
    const CHOICES: [u64; 4] = [1, 2, 5, 10];
    let secs = current.as_secs();
    for (index, &choice) in CHOICES.iter().enumerate() {
        if secs == choice {
            return Duration::from_secs(CHOICES[(index + 1) % CHOICES.len()]);
        }
    }
    Duration::from_secs(1)
}

pub fn sidebar(ui: &mut Ui, view: &BatteryView, units: Units, input_source: Option<&InputSource>) {
    let battery = &view.battery;
    let soc = battery.state_of_charge().get::<ratio>();
    let soc_pct = battery.state_of_charge().get::<percent>();
    let color = soc_color(soc);
    let state = view.state_label();

    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_header(ui, "STATE OF CHARGE");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            gauge(ui, soc, 120.0, color, &format!("{:.1}%", soc_pct));
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.add_space(10.0);
                pill(ui, &state, color);
                ui.add_space(12.0);
                let to_full = battery
                    .time_to_full()
                    .map(|t| Duration::from_secs(t.get::<second>() as u64));
                let to_empty = battery
                    .time_to_empty()
                    .map(|t| Duration::from_secs(t.get::<second>() as u64));
                stat_block(ui, "Time to full", &format_duration(to_full));
                ui.add_space(8.0);
                stat_block(ui, "Time to empty", &format_duration(to_empty));
            });
        });
    });

    ui.add_space(8.0);

    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_header(ui, "INPUT SOURCE");
        ui.add_space(6.0);
        match input_source {
            Some(source) => {
                info_row(ui, "Source", source.short_name());
                info_row(ui, "Type", &source.kind);
                info_row(
                    ui,
                    "Status",
                    if source.online { "Online" } else { "Offline" },
                );
                info_row(ui, "Voltage", &format_opt(source.voltage, "V"));
                info_row(ui, "Current", &format_opt(source.current, "A"));
                info_row(ui, "Power", &format_opt(source.power, "W"));
            }
            None => {
                info_row(ui, "Source", "N/A");
                info_row(ui, "Type", "N/A");
                info_row(ui, "Status", "N/A");
                info_row(ui, "Voltage", "N/A");
                info_row(ui, "Current", "N/A");
                info_row(ui, "Power", "N/A");
            }
        }
    });

    ui.add_space(8.0);

    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_header(ui, "DEVICE");
        ui.add_space(6.0);
        info_row(ui, "Vendor", battery.vendor().unwrap_or("N/A"));
        info_row(ui, "Model", battery.model().unwrap_or("N/A"));
        info_row(ui, "Serial", battery.serial_number().unwrap_or("N/A"));
        info_row(ui, "Technology", &format!("{}", battery.technology()));
        let cycles = match battery.cycle_count() {
            Some(cycles) => format!("{}", cycles),
            None => "N/A".to_string(),
        };
        info_row(ui, "Cycles", &cycles);
    });

    ui.add_space(8.0);

    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_header(ui, "ENERGY");
        ui.add_space(6.0);

        let consumption_label = match battery.state() {
            State::Charging => "Charging power",
            State::Discharging => "Discharging power",
            _ => "Consumption",
        };
        let consumption = format!(
            "{:.2} {}",
            battery.energy_rate().get::<watt>(),
            watt::abbreviation()
        );
        let voltage_value = battery.voltage().get::<volt>();
        let voltage = format!("{:.2} {}", voltage_value, volt::abbreviation());
        let current_value = if voltage_value.abs() > 0.01 {
            battery.energy_rate().get::<watt>() / voltage_value
        } else {
            0.0
        };
        let current = format!("{:.2} A", current_value);
        let capacity = format!(
            "{:.2} {}",
            battery.state_of_health().get::<percent>(),
            percent::abbreviation()
        );
        let energy = match units {
            Units::Human => format!(
                "{:.2} {}",
                battery.energy().get::<watt_hour>(),
                watt_hour::abbreviation()
            ),
            Units::Si => format!(
                "{:.2} {}",
                battery.energy().get::<joule>(),
                joule::abbreviation()
            ),
        };
        let last_full = match units {
            Units::Human => format!(
                "{:.2} {}",
                battery.energy_full().get::<watt_hour>(),
                watt_hour::abbreviation()
            ),
            Units::Si => format!(
                "{:.2} {}",
                battery.energy_full().get::<joule>(),
                joule::abbreviation()
            ),
        };
        let full_design = match units {
            Units::Human => format!(
                "{:.2} {}",
                battery.energy_full_design().get::<watt_hour>(),
                watt_hour::abbreviation()
            ),
            Units::Si => format!(
                "{:.2} {}",
                battery.energy_full_design().get::<joule>(),
                joule::abbreviation()
            ),
        };

        info_row(ui, consumption_label, &consumption);
        info_row(ui, "Battery voltage", &voltage);
        info_row(ui, "Battery current", &current);
        info_row(ui, "Capacity", &capacity);
        info_row(ui, "Energy", &energy);
        info_row(ui, "Last full", &last_full);
        info_row(ui, "Full design", &full_design);
    });

    ui.add_space(8.0);

    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_header(ui, "ENVIRONMENT");
        ui.add_space(6.0);
        let temperature = if view.temperature.enabled {
            match (view.temperature.latest(), units) {
                (Some(celsius), Units::Human) => format!("{:.2} Ã‚Â°C", celsius),
                (Some(celsius), Units::Si) => format!("{:.2} K", celsius + 273.15),
                _ => "N/A".to_string(),
            }
        } else {
            "N/A".to_string()
        };
        info_row(ui, "Temperature", &temperature);
    });

    ui.add_space(12.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("Ã¢â€ Â Ã¢â€ â€™ switch battery   Ã‚Â·   Space pause   Ã‚Â·   Q quit")
                .size(10.5)
                .color(text_faint()),
        );
    });
    ui.add_space(4.0);
}

fn section_header(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(10.5).color(text_faint()).strong());
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.0).color(text_dim()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).size(13.0).color(text_color()).strong());
        });
    });
}

fn format_opt(value: Option<f32>, unit: &str) -> String {
    match value {
        Some(value) => format!("{:.2} {}", value, unit),
        None => "N/A".to_string(),
    }
}

fn stat_block(ui: &mut Ui, label: &str, value: &str) {
    ui.label(RichText::new(label).size(11.0).color(text_faint()));
    ui.label(RichText::new(value).size(14.0).color(text_color()).strong());
}

fn pill(ui: &mut Ui, text: &str, color: Color32) {
    Frame::new()
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.55)))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.0).color(color).strong());
        });
}

fn gauge(ui: &mut Ui, fraction: f32, size: f32, color: Color32, center_text: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = size * 0.40;
    let stroke_width = (size * 0.085).max(7.0);

    painter.circle_stroke(center, radius, Stroke::new(stroke_width, track()));

    let fraction = fraction.clamp(0.0, 1.0);
    let start_angle = -std::f32::consts::FRAC_PI_2;
    let sweep = fraction * std::f32::consts::TAU;

    if sweep > 0.002 {
        let segments = ((fraction * 140.0).ceil() as usize).max(2);
        let mut points = Vec::with_capacity(segments + 1);
        for index in 0..=segments {
            let angle = start_angle + sweep * (index as f32 / segments as f32);
            points.push(center + Vec2::new(angle.cos(), angle.sin()) * radius);
        }

        painter.add(Shape::line(
            points.clone(),
            Stroke::new(stroke_width + 12.0, color.gamma_multiply(0.10)),
        ));
        painter.add(Shape::line(
            points.clone(),
            Stroke::new(stroke_width, color),
        ));

        let cap_radius = stroke_width / 2.0;
        painter.circle_filled(points[0], cap_radius, color);
        painter.circle_filled(*points.last().unwrap(), cap_radius, color);
    }

    painter.circle_stroke(
        center,
        radius - stroke_width * 0.5 - 5.0,
        Stroke::new(1.0, border().gamma_multiply(0.55)),
    );

    painter.text(
        center + Vec2::new(0.0, -4.0),
        Align2::CENTER_CENTER,
        center_text,
        FontId::proportional(size * 0.21),
        text_color(),
    );
    painter.text(
        center + Vec2::new(0.0, size * 0.16),
        Align2::CENTER_CENTER,
        "remaining",
        FontId::proportional(size * 0.08),
        text_dim(),
    );

    response
}

pub fn charts(
    ui: &mut Ui,
    view: &BatteryView,
    units: Units,
    sample_delay: Duration,
    selected_detail: &mut Option<DetailView>,
    selected_range: &mut TimeRange,
    energy_unit: &mut EnergyUnit,
) {
    let battery = &view.battery;
    let gap = 10.0;
    // Reserve scrollbar gutter so the vertical scrollbar doesn't reduce width and wrap the last card.
    let scroll_gutter = ui.spacing().scroll.bar_width
        + ui.spacing().scroll.bar_outer_margin
        + ui.spacing().scroll.bar_inner_margin
        + 2.0;
    let available_width = (ui.available_width() - scroll_gutter).max(0.0);
    let item_count: usize = 9;
    let mut columns: usize = 1;
    let mut best_score = f32::MAX;
    for cols in 2usize..=6 {
        let w = (available_width - gap * (cols.saturating_sub(1) as f32)) / cols as f32;
        if w < 170.0 || w > 480.0 {
            continue;
        }
        let remainder = item_count % cols;
        let remainder_penalty = if remainder == 0 {
            0.0
        } else {
            (cols - remainder) as f32 * 0.10
        };
        let width_penalty = ((w - 300.0).abs()) / 300.0;
        let too_wide_penalty = if w > 380.0 { (w - 380.0) / 200.0 } else { 0.0 };
        let score = width_penalty + remainder_penalty + too_wide_penalty;
        if score < best_score {
            best_score = score;
            columns = cols;
        }
    }
    if best_score == f32::MAX {
        columns = ((available_width + gap) / (180.0 + gap)).floor().max(1.0) as usize;
    }
    let card_width =
        ((available_width - gap * (columns.saturating_sub(1) as f32)) / columns as f32).max(160.0);

    let voltage = view.voltage.latest();
    let current = view.current.latest();
    let power = view.power.latest();
    let temperature = view.temperature.latest();
    let health = f32::from(battery.state_of_health().get::<percent>());
    let plugged = battery.state() == State::Charging || battery.state() == State::Full;
    let max_capacity_wh = f32::from(battery.energy_full().get::<watt_hour>());
    let design_capacity_wh = f32::from(battery.energy_full_design().get::<watt_hour>());
    let charge_status = match battery.state() {
        State::Charging => "Charging",
        State::Discharging => "Discharging",
        State::Empty => "Empty",
        State::Full => "Full",
        State::Unknown => "Unknown",
        _ => "Unknown",
    };
    let charge_time = match battery.state() {
        State::Charging => format_duration(
            battery
                .time_to_full()
                .map(|t| Duration::from_secs(f32::from(t.get::<battery::units::time::second>()) as u64)),
        ),
        State::Discharging => format_duration(
            battery
                .time_to_empty()
                .map(|t| Duration::from_secs(f32::from(t.get::<battery::units::time::second>()) as u64)),
        ),
        _ => "N/A".to_string(),
    };

    let temp_value = if view.temperature.enabled {
        temperature.map(|c| match units {
            Units::Human => format!("{:.1} Â°C", c),
            Units::Si => format!("{:.1} K", c + 273.15),
        })
    } else {
        None
    };

    egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            if let Some(detail) = *selected_detail {
                match detail {
                    DetailView::Metric(metric) => {
                        metric_detail_view(
                            ui,
                            view,
                            units,
                            sample_delay,
                            metric,
                            selected_detail,
                            selected_range,
                        );
                    }
                    DetailView::BatteryHealth => {
                        battery_health_detail_view(ui, view, selected_detail, energy_unit);
                    }
                }
                return;
            }

            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(gap, gap);

                if metric_chart_card(
                    ui,
                    card_width,
                    "Voltage",
                    "V",
                    voltage.map(|v| format!("{:.2} V", v)),
                    &view.voltage,
                    accent(),
                    false,
                    0.0,
                    "Electric potential",
                ) {
                    *selected_detail = Some(DetailView::Metric(MetricKind::Voltage));
                }
                if metric_chart_card(
                    ui,
                    card_width,
                    "Current",
                    "A",
                    current.map(|v| format!("{:.2} A", v)),
                    &view.current,
                    violet(),
                    true,
                    0.0,
                    "Charge / discharge flow",
                ) {
                    *selected_detail = Some(DetailView::Metric(MetricKind::Current));
                }
                if metric_chart_card(
                    ui,
                    card_width,
                    "Wattage",
                    "W",
                    power.map(|v| format!("{:.2} W", v)),
                    &view.power,
                    green(),
                    true,
                    0.0,
                    "Power draw / input",
                ) {
                    *selected_detail = Some(DetailView::Metric(MetricKind::Wattage));
                }
                if metric_chart_card(
                    ui,
                    card_width,
                    "Temperature",
                    "T",
                    temp_value,
                    &view.temperature,
                    amber(),
                    false,
                    match units {
                        Units::Human => 0.0,
                        Units::Si => 273.15,
                    },
                    "Battery / thermal zone",
                ) {
                    *selected_detail = Some(DetailView::Metric(MetricKind::Temperature));
                }

                if info_metric_card_clickable(
                    ui,
                    card_width,
                    "Health",
                    "H",
                    format!("{:.1}%", health),
                    "State of health",
                    green(),
                ) {
                    *selected_detail = Some(DetailView::BatteryHealth);
                }
                info_metric_card(
                    ui,
                    card_width,
                    "Plugged",
                    "P",
                    if plugged { "Yes".to_string() } else { "No".to_string() },
                    "AC / charger connected",
                    if plugged { accent() } else { text_dim() },
                );
                info_metric_card(
                    ui,
                    card_width,
                    "Max Capacity",
                    "M",
                    format!("{:.1} Wh", max_capacity_wh),
                    &format!("Design {:.1} Wh", design_capacity_wh),
                    violet(),
                );
                info_metric_card(
                    ui,
                    card_width,
                    "Charge Status",
                    "S",
                    charge_status.to_string(),
                    "Discharging - Charging",
                    match battery.state() {
                        State::Charging => green(),
                        State::Discharging => amber(),
                        State::Full => accent(),
                        _ => text_dim(),
                    },
                );
                info_metric_card(
                    ui,
                    card_width,
                    "Charge Time",
                    "C",
                    charge_time,
                    match battery.state() {
                        State::Charging => "Time to full",
                        State::Discharging => "Time to empty",
                        _ => "No active charge timer",
                    },
                    accent(),
                );
            });
        });
}

fn metric_detail_view(
    ui: &mut Ui,
    view: &BatteryView,
    units: Units,
    sample_delay: Duration,
    metric: MetricKind,
    selected_detail: &mut Option<DetailView>,
    selected_range: &mut TimeRange,
) {
    let (title, icon, color, include_zero, unit, history) = match metric {
        MetricKind::Voltage => ("Voltage", "V", accent(), false, "V", &view.voltage),
        MetricKind::Current => ("Current", "A", violet(), true, "A", &view.current),
        MetricKind::Wattage => ("Wattage", "W", green(), true, "W", &view.power),
        MetricKind::Temperature => ("Temperature", "T", amber(), false, if units == Units::Human { "Â°C" } else { "K" }, &view.temperature),
    };

    let offset = if metric == MetricKind::Temperature && units == Units::Si { 273.15 } else { 0.0 };
    let values = history.recent_values(*selected_range, sample_delay);
    let display_values: Vec<f64> = values.iter().map(|v| v + offset).collect();
    let current = display_values.last().copied();
    let min = display_values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = display_values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let avg = if display_values.is_empty() { 0.0 } else { display_values.iter().sum::<f64>() / display_values.len() as f64 };

    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(RichText::new("<- Back").size(13.0).color(text_color()))
                    .fill(card_bg())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(CornerRadius::same(9)),
            )
            .clicked()
        {
            *selected_detail = None;
        }
        ui.add_space(8.0);
        icon_badge(ui, icon, color);
        ui.add_space(6.0);
        ui.label(RichText::new(title).size(22.0).color(text_color()).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(format!("last {}", selected_range.label())).size(12.0).color(text_dim()));
        });
    });

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for range in TimeRange::ALL {
            let active = *selected_range == range;
            let btn = egui::Button::new(RichText::new(range.label()).size(12.5).color(if active { bg() } else { text_dim() }))
                .fill(if active { accent() } else { card_bg() })
                .stroke(Stroke::new(1.0, if active { accent() } else { border() }))
                .corner_radius(CornerRadius::same(9))
                .min_size(Vec2::new(54.0, 30.0));
            if ui.add(btn).clicked() {
                *selected_range = range;
            }
        }
    });

    ui.add_space(12.0);
    card().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(15.0).color(text_color()).strong());
            ui.label(RichText::new(unit).size(12.0).color(text_faint()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = current.map(|v| format!("{:.2} {}", v, unit)).unwrap_or_else(|| "N/A".to_string());
                ui.label(RichText::new(text).size(20.0).color(color).strong());
            });
        });
        ui.add_space(8.0);
        let plot_height = (ui.available_height() - 170.0).clamp(220.0, 520.0);
        let (response, painter) = ui.allocate_painter(Vec2::new(ui.available_width(), plot_height), Sense::hover());
        draw_chart_values(&painter, response.rect, &display_values, history.enabled, color, include_zero);
    });

    ui.add_space(12.0);
    let stat_width = ((ui.available_width() - 20.0) / 3.0).max(120.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        stat_summary_card(ui, stat_width, "Average", avg, unit, color, history.enabled);
        stat_summary_card(ui, stat_width, "Minimum", min, unit, amber(), history.enabled);
        stat_summary_card(ui, stat_width, "Maximum", max, unit, green(), history.enabled);
    });
}

fn battery_health_detail_view(
    ui: &mut Ui,
    view: &BatteryView,
    selected_detail: &mut Option<DetailView>,
    energy_unit: &mut EnergyUnit,
) {
    let battery = &view.battery;
    let health_pct = f32::from(battery.state_of_health().get::<percent>());
    let design_wh = f32::from(battery.energy_full_design().get::<watt_hour>());
    let full_wh = f32::from(battery.energy_full().get::<watt_hour>());
    let now_wh = f32::from(battery.energy().get::<watt_hour>());
    let voltage_v = f32::from(battery.voltage().get::<volt>());

    let color = soc_color((health_pct / 100.0).clamp(0.0, 1.0));

    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(RichText::new("<- Back").size(13.0).color(text_color()))
                    .fill(card_bg())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(CornerRadius::same(9)),
            )
            .clicked()
        {
            *selected_detail = None;
        }
        ui.add_space(8.0);
        icon_badge(ui, "H", color);
        ui.add_space(6.0);
        ui.label(RichText::new("Battery Health").size(22.0).color(text_color()).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            energy_unit_toggle(ui, energy_unit);
        });
    });

    ui.add_space(12.0);

    card().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Maximum Capacity").size(13.0).color(text_dim()));
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!("{:.1}%", health_pct))
                        .size(34.0)
                        .color(color)
                        .strong(),
                );
            });
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Relative to original design capacity")
                        .size(12.0)
                        .color(text_faint()),
                );
                let health_note = if health_pct >= 90.0 {
                    "Battery health is good."
                } else if health_pct >= 80.0 {
                    "Battery health is moderate."
                } else {
                    "Battery health is low."
                };
                ui.label(RichText::new(health_note).size(12.0).color(text_dim()));
            });
        });

        ui.add_space(18.0);

        // Bar relative to design max
        let bar_height = 28.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), bar_height), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(8), track());
        painter.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, border()), egui::StrokeKind::Inside);

        let design = design_wh.max(0.001);
        let full_frac = (full_wh / design).clamp(0.0, 1.0);
        let now_frac = (now_wh / design).clamp(0.0, 1.0);

        // Holds when full (capacity) bar
        if full_frac > 0.0 {
            let mut full_rect = rect;
            full_rect.set_width(rect.width() * full_frac);
            painter.rect_filled(full_rect, CornerRadius::same(8), color.gamma_multiply(0.35));
        }
        // Stored right now overlay
        if now_frac > 0.0 {
            let mut now_rect = rect;
            now_rect.set_width(rect.width() * now_frac);
            painter.rect_filled(now_rect, CornerRadius::same(8), color.gamma_multiply(0.85));
        }

        // Design max marker line at 100%
        let marker_x = rect.right() - 1.0;
        painter.vline(marker_x, rect.y_range(), Stroke::new(2.0, text_dim().gamma_multiply(0.7)));

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            legend_dot(ui, color.gamma_multiply(0.85), "Stored right now");
            ui.add_space(12.0);
            legend_dot(ui, color.gamma_multiply(0.35), "Holds when full");
            ui.add_space(12.0);
            legend_dot(ui, text_dim().gamma_multiply(0.7), "Design max");
        });
    });

    ui.add_space(12.0);

    let stat_width = ((ui.available_width() - 20.0) / 3.0).max(140.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        energy_stat_card(
            ui,
            stat_width,
            "Stored right now",
            now_wh,
            voltage_v,
            *energy_unit,
            color,
            "Current battery energy",
        );
        energy_stat_card(
            ui,
            stat_width,
            "Holds when full",
            full_wh,
            voltage_v,
            *energy_unit,
            accent(),
            "Last full charge capacity",
        );
        energy_stat_card(
            ui,
            stat_width,
            "Design max",
            design_wh,
            voltage_v,
            *energy_unit,
            violet(),
            "Original design capacity",
        );
    });

    ui.add_space(8.0);
    card().show(ui, |ui| {
        section_header(ui, "DETAILS");
        ui.add_space(6.0);
        info_row(ui, "Health", &format!("{:.1}%", health_pct));
        info_row(
            ui,
            "Stored right now",
            &format_energy(now_wh, voltage_v, *energy_unit),
        );
        info_row(
            ui,
            "Holds when full",
            &format_energy(full_wh, voltage_v, *energy_unit),
        );
        info_row(
            ui,
            "Design max",
            &format_energy(design_wh, voltage_v, *energy_unit),
        );
        info_row(ui, "Voltage", &format!("{:.2} V", voltage_v));
    });
}

fn energy_unit_toggle(ui: &mut Ui, energy_unit: &mut EnergyUnit) {
    Frame::new()
        .fill(bg())
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(3))
        .stroke(Stroke::new(1.0, border()))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for option in [EnergyUnit::MWh, EnergyUnit::MAh] {
                    let selected = *energy_unit == option;
                    let button = egui::Button::new(
                        RichText::new(option.label())
                            .size(12.0)
                            .color(if selected { bg() } else { text_dim() }),
                    )
                    .fill(if selected { accent() } else { Color32::TRANSPARENT })
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(7))
                    .min_size(Vec2::new(52.0, 24.0));
                    if ui.add(button).on_hover_text("Switch energy unit").clicked() {
                        *energy_unit = option;
                    }
                }
            });
        });
}

fn energy_stat_card(
    ui: &mut Ui,
    width: f32,
    label: &str,
    wh: f32,
    voltage_v: f32,
    unit: EnergyUnit,
    color: Color32,
    subtitle: &str,
) {
    let frame = card();
    ui.allocate_ui_with_layout(
        Vec2::new(width, 128.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            frame.show(ui, |ui| {
                ui.set_min_size(Vec2::new(width - 28.0, 100.0));
                ui.label(RichText::new(label).size(13.0).color(text_dim()));
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format_energy(wh, voltage_v, unit))
                        .size(24.0)
                        .color(color)
                        .strong(),
                );
                ui.add_space(6.0);
                ui.label(RichText::new(subtitle).size(10.5).color(text_faint()));
            });
        },
    );
}

fn format_energy(wh: f32, voltage_v: f32, unit: EnergyUnit) -> String {
    match unit {
        EnergyUnit::MWh => format!("{:.0} mWh", wh * 1000.0),
        EnergyUnit::MAh => {
            if voltage_v.abs() > 0.01 {
                format!("{:.0} mAh", (wh / voltage_v) * 1000.0)
            } else {
                "N/A".to_string()
            }
        }
    }
}

fn legend_dot(ui: &mut Ui, color: Color32, label: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 5.0, color);
    ui.label(RichText::new(label).size(11.5).color(text_dim()));
}

fn stat_summary_card(ui: &mut Ui, width: f32, label: &str, value: f64, unit: &str, color: Color32, enabled: bool) {
    let frame = card();
    ui.allocate_ui_with_layout(Vec2::new(width, 110.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        frame.show(ui, |ui| {
            ui.set_min_size(Vec2::new(width - 28.0, 82.0));
            ui.label(RichText::new(label).size(13.0).color(text_dim()));
            ui.add_space(10.0);
            let text = if enabled && value.is_finite() { format!("{:.2} {}", value, unit) } else { "N/A".to_string() };
            ui.label(RichText::new(text).size(24.0).color(color).strong());
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn metric_chart_card(
    ui: &mut Ui,
    width: f32,
    title: &str,
    icon: &str,
    current: Option<String>,
    history: &History,
    color: Color32,
    include_zero: bool,
    offset: f64,
    subtitle: &str,
) -> bool {
    let frame = card();
    let mut clicked = false;
    let outer = ui.allocate_ui_with_layout(Vec2::new(width, 220.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        frame.show(ui, |ui| {
            ui.set_min_size(Vec2::new(width - 28.0, 192.0));
            ui.set_max_size(Vec2::new(width - 28.0, 192.0));
            ui.horizontal(|ui| {
                icon_badge(ui, icon, color);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(14.0).color(text_color()).strong());
                    ui.label(RichText::new(subtitle).size(10.5).color(text_faint()));
                });
            });
            ui.add_space(8.0);
            let value_color = if current.is_some() { color } else { text_dim() };
            ui.label(
                RichText::new(current.unwrap_or_else(|| "N/A".to_string()))
                    .size(22.0)
                    .color(value_color)
                    .strong(),
            );
            ui.add_space(8.0);
            let plot_height = 96.0;
            let (response, painter) = ui.allocate_painter(Vec2::new(ui.available_width(), plot_height), Sense::hover());
            draw_chart(&painter, response.rect, history, color, include_zero, offset);
        });
    });
    let id = ui.make_persistent_id(("metric_card", title));
    let button_resp = ui.interact(outer.response.rect, id, Sense::click());
    if button_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().rect_stroke(outer.response.rect, CornerRadius::same(16), Stroke::new(1.0, color.gamma_multiply(0.7)), egui::StrokeKind::Inside);
    }
    if button_resp.clicked() {
        clicked = true;
    }
    clicked
}

fn info_metric_card(ui: &mut Ui, width: f32, title: &str, icon: &str, value: String, subtitle: &str, color: Color32) {
    let frame = card();
    ui.allocate_ui_with_layout(Vec2::new(width, 220.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        frame.show(ui, |ui| {
            ui.set_min_size(Vec2::new(width - 28.0, 192.0));
            ui.set_max_size(Vec2::new(width - 28.0, 192.0));
            ui.horizontal(|ui| {
                icon_badge(ui, icon, color);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(14.0).color(text_color()).strong());
                    ui.label(RichText::new(subtitle).size(10.5).color(text_faint()));
                });
            });
            ui.add_space(18.0);
            ui.label(RichText::new(value).size(24.0).color(color).strong());
            ui.add_space(10.0);
            ui.label(RichText::new(subtitle).size(11.0).color(text_dim()));
        });
    });
}

fn info_metric_card_clickable(
    ui: &mut Ui,
    width: f32,
    title: &str,
    icon: &str,
    value: String,
    subtitle: &str,
    color: Color32,
) -> bool {
    let frame = card();
    let mut clicked = false;
    let outer = ui.allocate_ui_with_layout(
        Vec2::new(width, 220.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            frame.show(ui, |ui| {
                ui.set_min_size(Vec2::new(width - 28.0, 192.0));
                ui.set_max_size(Vec2::new(width - 28.0, 192.0));
                ui.horizontal(|ui| {
                    icon_badge(ui, icon, color);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(title).size(14.0).color(text_color()).strong());
                        ui.label(RichText::new(subtitle).size(10.5).color(text_faint()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("â€º").size(16.0).color(text_faint()));
                    });
                });
                ui.add_space(18.0);
                ui.label(RichText::new(value).size(24.0).color(color).strong());
                ui.add_space(10.0);
                ui.label(RichText::new(subtitle).size(11.0).color(text_dim()));
            });
        },
    );
    let id = ui.make_persistent_id(("info_card_click", title));
    let button_resp = ui.interact(outer.response.rect, id, Sense::click());
    if button_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().rect_stroke(
            outer.response.rect,
            CornerRadius::same(16),
            Stroke::new(1.0, color.gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
    }
    if button_resp.clicked() {
        clicked = true;
    }
    clicked
}

fn icon_badge(ui: &mut Ui, text: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), color.gamma_multiply(0.18));
    painter.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, color.gamma_multiply(0.55)), egui::StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.0), color);
}

fn draw_chart(
    painter: &egui::Painter,
    rect: Rect,
    history: &History,
    color: Color32,
    include_zero: bool,
    offset: f64,
) {
    let values: Vec<f64> = history.values().iter().map(|v| v + offset).collect();
    draw_chart_values(painter, rect, &values, history.enabled, color, include_zero);
}

fn draw_chart_values(
    painter: &egui::Painter,
    rect: Rect,
    values: &[f64],
    enabled: bool,
    color: Color32,
    include_zero: bool,
) {
    let label_width = 34.0;
    let plot = Rect::from_min_max(
        egui::pos2(rect.left() + label_width, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, rect.bottom() - 2.0),
    );

    if plot.width() <= 4.0 || plot.height() <= 4.0 {
        return;
    }

    for index in 0..=4 {
        let t = index as f32 / 4.0;
        let y = plot.bottom() - t * plot.height();
        painter.hline(
            plot.x_range(),
            y,
            Stroke::new(1.0, border().gamma_multiply(0.45)),
        );
    }
    for index in 1..6 {
        let t = index as f32 / 6.0;
        let x = plot.left() + t * plot.width();
        painter.vline(
            x,
            plot.y_range(),
            Stroke::new(1.0, border().gamma_multiply(0.28)),
        );
    }

    if !enabled {
        painter.text(
            plot.center(),
            Align2::CENTER_CENTER,
            "Not available",
            FontId::proportional(12.0),
            text_faint(),
        );
        return;
    }

    if values.is_empty() {
        painter.text(
            plot.center(),
            Align2::CENTER_CENTER,
            "Waiting for data...",
            FontId::proportional(12.0),
            text_faint(),
        );
        return;
    }

    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for &value in values {
        if value.is_finite() {
            min = min.min(value);
            max = max.max(value);
        }
    }
    if !min.is_finite() || !max.is_finite() {
        return;
    }

    let mut lower = min;
    let mut upper = max;
    if include_zero {
        lower = lower.min(0.0);
        upper = upper.max(0.0);
    }
    let span = (upper - lower).max(0.5);
    if include_zero {
        upper += span * 0.15;
    } else {
        lower -= span * 0.18;
        upper += span * 0.18;
    }

    let lower_f = lower as f32;
    let upper_f = upper as f32;

    painter.text(
        egui::pos2(plot.left() - 8.0, plot.top()),
        Align2::RIGHT_TOP,
        format!("{:.1}", upper),
        FontId::monospace(10.0),
        text_faint(),
    );
    painter.text(
        egui::pos2(plot.left() - 8.0, plot.bottom()),
        Align2::RIGHT_BOTTOM,
        format!("{:.1}", lower),
        FontId::monospace(10.0),
        text_faint(),
    );

    let len = values.len();
    let denominator = (len.saturating_sub(1)).max(1) as f32;
    let mut points: Vec<Pos2> = Vec::with_capacity(len);
    for (index, &value) in values.iter().enumerate() {
        if !value.is_finite() {
            continue;
        }
        let x = if len == 1 {
            plot.right()
        } else {
            plot.left() + (index as f32 / denominator) * plot.width()
        };
        let y = plot.bottom()
            - ((value as f32 - lower_f) / (upper_f - lower_f)) * plot.height();
        points.push(egui::pos2(x, y.clamp(plot.top(), plot.bottom())));
    }

    if points.is_empty() {
        return;
    }

    if points.len() >= 2 {
        // Fill as vertical trapezoids to avoid concave-polygon triangulation artifacts.
        let mut mesh = egui::epaint::Mesh::default();
        let fill_color = color.gamma_multiply(0.13);
        let baseline_y = plot.bottom();
        for i in 0..points.len().saturating_sub(1) {
            let p1 = points[i];
            let p2 = points[i + 1];
            if !p1.x.is_finite() || !p1.y.is_finite() || !p2.x.is_finite() || !p2.y.is_finite() {
                continue;
            }
            let b1 = egui::pos2(p1.x, baseline_y);
            let b2 = egui::pos2(p2.x, baseline_y);
            let idx = mesh.vertices.len() as u32;
            mesh.colored_vertex(p1, fill_color);
            mesh.colored_vertex(p2, fill_color);
            mesh.colored_vertex(b2, fill_color);
            mesh.colored_vertex(b1, fill_color);
            mesh.add_triangle(idx, idx + 1, idx + 2);
            mesh.add_triangle(idx, idx + 2, idx + 3);
        }
        painter.add(Shape::mesh(mesh));

        painter.add(Shape::line(
            points.clone(),
            Stroke::new(5.0, color.gamma_multiply(0.16)),
        ));
        painter.add(Shape::line(points.clone(), Stroke::new(1.8, color)));
    }

    let latest = *points.last().unwrap();
    painter.circle_filled(latest, 7.0, color.gamma_multiply(0.20));
    painter.circle_filled(latest, 3.6, color);
    painter.circle_filled(latest, 1.5, Color32::WHITE);
}

