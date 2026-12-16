use std::time::Duration;

use battery::units::electric_potential::volt;
use battery::units::energy::{joule, watt_hour};
use battery::units::power::watt;
use battery::units::ratio::{percent, ratio};
use battery::units::thermodynamic_temperature::{degree_celsius, kelvin};
use battery::units::time::second;
use battery::units::Unit;
use battery::State;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, Response, RichText,
    Sense, Shape, Stroke, Ui, Vec2,
};
use egui::epaint::{PathShape, PathStroke, Shadow};

use crate::model::{format_duration, BatteryView, History, InputSource, Units};

pub const BG: Color32 = Color32::from_rgb(9, 13, 26);
const BG_TOP: Color32 = Color32::from_rgb(13, 18, 36);
const CARD: Color32 = Color32::from_rgb(18, 25, 46);
const CARD_HOVER: Color32 = Color32::from_rgb(25, 35, 62);
const TRACK: Color32 = Color32::from_rgb(30, 42, 68);
const BORDER: Color32 = Color32::from_rgb(36, 50, 82);
pub const TEXT: Color32 = Color32::from_rgb(230, 237, 247);
pub const TEXT_DIM: Color32 = Color32::from_rgb(139, 154, 180);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(92, 107, 134);
const ACCENT: Color32 = Color32::from_rgb(56, 189, 248);
const GREEN: Color32 = Color32::from_rgb(52, 211, 153);
const AMBER: Color32 = Color32::from_rgb(251, 191, 36);
const RED: Color32 = Color32::from_rgb(248, 113, 113);
const VIOLET: Color32 = Color32::from_rgb(167, 139, 250);

pub fn configure(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = CARD;
    visuals.faint_bg_color = CARD;
    visuals.extreme_bg_color = BG;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_shadow = Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };

    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);

    visuals.widgets.inactive.bg_fill = CARD;
    visuals.widgets.inactive.weak_bg_fill = CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);

    visuals.widgets.hovered.bg_fill = CARD_HOVER;
    visuals.widgets.hovered.weak_bg_fill = CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT.gamma_multiply(0.75));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);

    visuals.widgets.active.bg_fill = CARD_HOVER;
    visuals.widgets.active.weak_bg_fill = CARD_HOVER;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);

    visuals.selection.bg_fill = ACCENT.gamma_multiply(0.30);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);

    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals(visuals);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 5.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.window_margin = Margin::same(16);
    });
}

fn card() -> Frame {
    Frame::new()
        .fill(CARD)
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(14))
        .stroke(Stroke::new(1.0, BORDER))
        .shadow(Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(70),
        })
}

fn soc_color(soc: f32) -> Color32 {
    if soc > 0.3 {
        GREEN
    } else if soc > 0.15 {
        AMBER
    } else {
        RED
    }
}

pub fn top_bar(
    ui: &mut Ui,
    views: &[BatteryView],
    selected: &mut usize,
    units: &mut Units,
    paused: &mut bool,
    delay: &mut Duration,
) {
    egui::Panel::top("top_bar")
        .frame(
            Frame::new()
                .fill(BG_TOP)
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
                    if pill_button(ui, if pause_active { "Resume" } else { "Pause" }, pause_active, AMBER)
                        .on_hover_text("Pause or resume battery updates (Space)")
                        .clicked()
                    {
                        *paused = !*paused;
                    }

                    let delay_text = format!("Refresh {}s", delay.as_secs());
                    if pill_button(ui, &delay_text, false, ACCENT)
                        .on_hover_text("Click to cycle refresh interval")
                        .clicked()
                    {
                        *delay = next_delay(*delay);
                    }

                    units_toggle(ui, units);
                });
            });
        });
}

fn brand(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(9), ACCENT);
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
        fill: BG,
        stroke: PathStroke::NONE,
    }));

    ui.add_space(6.0);
    ui.spacing_mut().item_spacing.x = 3.0;
    ui.label(RichText::new("Watt").size(19.0).color(TEXT).strong());
    ui.label(RichText::new("Pulse").size(19.0).color(ACCENT).strong());
}

fn tab_button(ui: &mut Ui, view: &BatteryView, selected: bool) -> bool {
    let pct = view.battery.state_of_charge().get::<percent>();
    let text = format!("{}  ·  {:.0}%", view.title(), pct);

    let (fill, stroke, color) = if selected {
        (
            ACCENT.gamma_multiply(0.18),
            Stroke::new(1.0, ACCENT.gamma_multiply(0.85)),
            TEXT,
        )
    } else {
        (CARD, Stroke::new(1.0, BORDER), TEXT_DIM)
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
        (CARD, Stroke::new(1.0, BORDER), TEXT_DIM)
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
                .fill(BG)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(3))
                .stroke(Stroke::new(1.0, BORDER))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for option in [Units::Human, Units::Si] {
                            let selected = *units == option;
                            let button = egui::Button::new(
                                RichText::new(option.label())
                                    .size(12.0)
                                    .color(if selected { BG } else { TEXT_DIM }),
                            )
                            .fill(if selected { ACCENT } else { Color32::TRANSPARENT })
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
        section_header(ui, "STATE OF CHARGE");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            gauge(ui, soc, 136.0, color, &format!("{:.1}%", soc_pct));
            ui.add_space(14.0);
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
        section_header(ui, "ENVIRONMENT");
        ui.add_space(6.0);
        let temperature = match battery.temperature() {
            Some(temp) => match units {
                Units::Human => format!(
                    "{:.2} {}",
                    temp.get::<degree_celsius>(),
                    degree_celsius::abbreviation()
                ),
                Units::Si => format!(
                    "{:.2} {}",
                    temp.get::<kelvin>(),
                    kelvin::abbreviation()
                ),
            },
            None => "N/A".to_string(),
        };
        info_row(ui, "Temperature", &temperature);
    });

    ui.add_space(12.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("← → switch battery   ·   Space pause   ·   Q quit")
                .size(10.5)
                .color(TEXT_FAINT),
        );
    });
    ui.add_space(4.0);
}

fn section_header(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(10.5).color(TEXT_FAINT).strong());
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.0).color(TEXT_DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).size(13.0).color(TEXT).strong());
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
    ui.label(RichText::new(label).size(11.0).color(TEXT_FAINT));
    ui.label(RichText::new(value).size(14.0).color(TEXT).strong());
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

    painter.circle_stroke(center, radius, Stroke::new(stroke_width, TRACK));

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
        Stroke::new(1.0, BORDER.gamma_multiply(0.55)),
    );

    painter.text(
        center + Vec2::new(0.0, -4.0),
        Align2::CENTER_CENTER,
        center_text,
        FontId::proportional(size * 0.21),
        TEXT,
    );
    painter.text(
        center + Vec2::new(0.0, size * 0.16),
        Align2::CENTER_CENTER,
        "remaining",
        FontId::proportional(size * 0.08),
        TEXT_DIM,
    );

    response
}

pub fn charts(ui: &mut Ui, view: &BatteryView, units: Units) {
    let gap = 12.0;
    let available = ui.available_height();
    let height = ((available - gap * 3.0) / 4.0).max(90.0);

    let battery = &view.battery;

    let voltage_current = view.voltage.latest().map(|value| format!("{:.2} V", value));
    chart_card(
        ui,
        height,
        "Battery voltage",
        "V",
        voltage_current,
        &view.voltage,
        ACCENT,
        false,
        0.0,
    );
    ui.add_space(gap);

    let current_value = view.current.latest().map(|value| format!("{:.2} A", value));
    chart_card(
        ui,
        height,
        "Battery current",
        "A",
        current_value,
        &view.current,
        VIOLET,
        true,
        0.0,
    );
    ui.add_space(gap);

    let power_title = match battery.state() {
        State::Charging => "Charging power",
        State::Discharging => "Discharging power",
        _ => "Consumption",
    };
    let power_current = view.power.latest().map(|value| format!("{:.2} W", value));
    chart_card(
        ui,
        height,
        power_title,
        "W",
        power_current,
        &view.power,
        GREEN,
        true,
        0.0,
    );
    ui.add_space(gap);

    let (temp_unit, temp_current, temp_offset) = match units {
        Units::Human => (
            "°C",
            view.temperature.latest().map(|value| format!("{:.2} °C", value)),
            0.0,
        ),
        Units::Si => (
            "K",
            view.temperature
                .latest()
                .map(|value| format!("{:.2} K", value + 273.15)),
            273.15,
        ),
    };
    let temp_current = if view.temperature.enabled {
        temp_current
    } else {
        None
    };
    chart_card(
        ui,
        height,
        "Temperature",
        temp_unit,
        temp_current,
        &view.temperature,
        AMBER,
        false,
        temp_offset,
    );
}

#[allow(clippy::too_many_arguments)]
fn chart_card(
    ui: &mut Ui,
    height: f32,
    title: &str,
    unit: &str,
    current: Option<String>,
    history: &History,
    color: Color32,
    include_zero: bool,
    offset: f64,
) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        Vec2::new(width, height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            card().show(ui, |ui| {
                ui.set_min_size(Vec2::new(ui.available_width(), (height - 28.0).max(0.0)));

                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).size(14.0).color(TEXT).strong());
                    ui.label(RichText::new(unit).size(11.5).color(TEXT_FAINT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(current) = current {
                            ui.label(RichText::new(current).size(16.0).color(color).strong());
                        }
                    });
                });

                ui.add_space(6.0);

                let plot_height = (height - 28.0 - 30.0).max(30.0);
                let (response, painter) = ui.allocate_painter(
                    Vec2::new(ui.available_width(), plot_height),
                    Sense::hover(),
                );
                draw_chart(
                    &painter,
                    response.rect,
                    history,
                    color,
                    include_zero,
                    offset,
                );
            });
        },
    );
}

fn draw_chart(
    painter: &egui::Painter,
    rect: Rect,
    history: &History,
    color: Color32,
    include_zero: bool,
    offset: f64,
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
            Stroke::new(1.0, BORDER.gamma_multiply(0.45)),
        );
    }
    for index in 1..6 {
        let t = index as f32 / 6.0;
        let x = plot.left() + t * plot.width();
        painter.vline(
            x,
            plot.y_range(),
            Stroke::new(1.0, BORDER.gamma_multiply(0.28)),
        );
    }

    if !history.enabled {
        painter.text(
            plot.center(),
            Align2::CENTER_CENTER,
            "Not available",
            FontId::proportional(12.0),
            TEXT_FAINT,
        );
        return;
    }

    let values = history.values();
    if values.is_empty() {
        painter.text(
            plot.center(),
            Align2::CENTER_CENTER,
            "Waiting for data...",
            FontId::proportional(12.0),
            TEXT_FAINT,
        );
        return;
    }

    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for &value in values {
        let value = value + offset;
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
        TEXT_FAINT,
    );
    painter.text(
        egui::pos2(plot.left() - 8.0, plot.bottom()),
        Align2::RIGHT_BOTTOM,
        format!("{:.1}", lower),
        FontId::monospace(10.0),
        TEXT_FAINT,
    );

    let len = values.len();
    let denominator = (len.saturating_sub(1)).max(1) as f32;
    let mut points: Vec<Pos2> = Vec::with_capacity(len);
    for (index, &value) in values.iter().enumerate() {
        let value = value + offset;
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
        let mut polygon = Vec::with_capacity(points.len() + 2);
        polygon.push(egui::pos2(points[0].x, plot.bottom()));
        polygon.extend_from_slice(&points);
        polygon.push(egui::pos2(points[points.len() - 1].x, plot.bottom()));
        painter.add(Shape::Path(PathShape {
            points: polygon,
            closed: true,
            fill: color.gamma_multiply(0.13),
            stroke: PathStroke::NONE,
        }));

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
