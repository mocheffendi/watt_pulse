use std::time::Duration;

use dioxus::prelude::*;

use crate::model::{
    read_input_source, format_duration, BatteryView, EnergyUnit, InputSource, MetricKind, TimeRange,
    Units,
};

#[derive(Clone, Copy, PartialEq)]
enum ThemeMode {
    Dark,
    Light,
}

impl ThemeMode {
    fn toggle(self) -> Self {
        match self {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CardDetail {
    Metric(MetricKind),
    Health,
    Plugged,
    MaxCapacity,
    ChargeStatus,
    ChargeTime,
}

impl CardDetail {
    fn title(self) -> &'static str {
        match self {
            CardDetail::Metric(MetricKind::Voltage) => "Voltage",
            CardDetail::Metric(MetricKind::Current) => "Current",
            CardDetail::Metric(MetricKind::Wattage) => "Wattage",
            CardDetail::Metric(MetricKind::Temperature) => "Temperature",
            CardDetail::Health => "Health",
            CardDetail::Plugged => "Plugged",
            CardDetail::MaxCapacity => "Max Capacity",
            CardDetail::ChargeStatus => "Charge Status",
            CardDetail::ChargeTime => "Charge Time",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            CardDetail::Metric(MetricKind::Voltage) => "V",
            CardDetail::Metric(MetricKind::Current) => "A",
            CardDetail::Metric(MetricKind::Wattage) => "W",
            CardDetail::Metric(MetricKind::Temperature) => "T",
            CardDetail::Health => "H",
            CardDetail::Plugged => "P",
            CardDetail::MaxCapacity => "M",
            CardDetail::ChargeStatus => "S",
            CardDetail::ChargeTime => "C",
        }
    }

    fn color(self) -> &'static str {
        match self {
            CardDetail::Metric(MetricKind::Voltage) => "var(--accent)",
            CardDetail::Metric(MetricKind::Current) => "var(--violet)",
            CardDetail::Metric(MetricKind::Wattage) => "var(--green)",
            CardDetail::Metric(MetricKind::Temperature) => "var(--amber)",
            CardDetail::Health => "var(--rose)",
            CardDetail::Plugged => "var(--teal)",
            CardDetail::MaxCapacity => "var(--indigo)",
            CardDetail::ChargeStatus => "var(--lime)",
            CardDetail::ChargeTime => "var(--orange)",
        }
    }
}

#[component]
pub fn App() -> Element {
    let mut theme = use_signal(|| ThemeMode::Dark);
    let mut units = use_signal(|| Units::Human);
    let mut paused = use_signal(|| false);
    let mut delay_secs = use_signal(|| 1u64);
    let mut selected = use_signal(|| 0usize);
    let mut tick = use_signal(|| 0u64);
    let mut detail = use_signal(|| None::<CardDetail>);
    let range = use_signal(|| TimeRange::OneMinute);
    let energy_unit = use_signal(|| EnergyUnit::MWh);

    let mut manager = use_signal(|| battery::Manager::new().ok());
    let mut batteries = use_signal(Vec::<BatteryView>::new);
    let mut input_source = use_signal(|| None::<InputSource>);
    let mut error = use_signal(|| None::<String>);

    // initial load (one-time; use_hook avoids reactive read/write loop warnings)
    use_hook(move || {
        let mut loaded = Vec::new();
        let mut err = None;
        if let Some(mgr) = manager.peek().as_ref() {
            match mgr.batteries() {
                Ok(found) => {
                    for item in found {
                        match item {
                            Ok(bat) => loaded.push(BatteryView::new(bat)),
                            Err(e) => eprintln!("battery read error: {e}"),
                        }
                    }
                    if loaded.is_empty() {
                        err = Some("No batteries detected on this system.".to_string());
                    }
                }
                Err(e) => err = Some(format!("Unable to enumerate batteries: {e}")),
            }
        } else {
            err = Some("Unable to initialize battery manager.".to_string());
        }
        error.set(err);
        batteries.set(loaded);
        input_source.set(read_input_source());
    });

    // refresh loop
    use_future(move || async move {
        loop {
            let secs = *delay_secs.read();
            tokio::time::sleep(Duration::from_secs(secs.max(1))).await;
            if *paused.read() {
                continue;
            }
            // Re-enumerate batteries to avoid stale handles after plug/unplug state changes.
            let mut refreshed_ok = false;
            if let Some(mgr) = manager.read().as_ref() {
                let old: Vec<(String, crate::model::History, crate::model::History, crate::model::History, crate::model::History)> =
                    batteries
                        .read()
                        .iter()
                        .map(|v| (v.title().to_string(), v.voltage.clone(), v.current.clone(), v.power.clone(), v.temperature.clone()))
                        .collect();
                if let Some(new_list) = refresh_batteries_from_snapshot(mgr, &old) {
                    // preserve selection by title if possible
                    let current_title = batteries.read().get(*selected.read()).map(|v| v.title().to_string());
                    if let Some(t) = current_title {
                        if let Some(pos) = new_list.iter().position(|v| v.title() == t) {
                            selected.set(pos);
                        }
                    }
                    batteries.set(new_list);
                    refreshed_ok = true;
                }
            }
            if !refreshed_ok {
                if let Some(mgr) = manager.write().as_mut() {
                    let mut list = batteries.write();
                    for v in list.iter_mut() {
                        let _ = v.update(mgr);
                    }
                }
            }
            input_source.set(read_input_source());
            tick += 1;
        }
    });

    let theme_class = match *theme.read() {
        ThemeMode::Dark => "theme-dark",
        ThemeMode::Light => "theme-light",
    };

    let list = batteries.read();
    let sel = (*selected.read()).min(list.len().saturating_sub(1));
    let view = list.get(sel);

    rsx! {
        style { dangerous_inner_html: "{STYLE}" }
        div { class: "app {theme_class}",
            header { class: "topbar",
                div { class: "brand",
                    img { class: "logo-img", src: "{logo_data_url()}", alt: "Watt Pulse logo", draggable: "false" }
                    span { class: "brand-name", "Watt" }
                    span { class: "brand-name accent", "Pulse" }
                }
                div { class: "tabs",
                    for (i, v) in list.iter().enumerate() {
                        button {
                            class: if i == sel { "tab active" } else { "tab" },
                            onclick: move |_| { selected.set(i); detail.set(None); },
                            "{v.title()}  \u{2022}  {v.battery.state_of_charge().get::<battery::units::ratio::percent>():.0}%"
                        }
                    }
                }
                div { class: "spacer" }
                div { class: "actions",
                    button { class: "pill", onclick: move |_| { let p = *paused.read(); paused.set(!p); }, if *paused.read() { "Resume" } else { "Pause" } }
                    button { class: "pill", onclick: move |_| {
                        let next = match *delay_secs.read() { 1 => 2, 2 => 5, 5 => 10, _ => 1 };
                        delay_secs.set(next);
                    }, "Refresh {delay_secs.read()}s" }
                    button {
                        class: "pill accent-btn icon-btn",
                        title: if *theme.read() == ThemeMode::Dark { "\u{2600}" } else { "\u{263E}" },
                        aria_label: if *theme.read() == ThemeMode::Dark { "\u{2600}" } else { "\u{263E}" },
                        onclick: move |_| {
                            let next = theme.read().toggle();
                            theme.set(next);
                        },
                        if *theme.read() == ThemeMode::Dark { "\u{2600}" } else { "\u{263E}" }
                    }
                    div { class: "unit-toggle",
                        button { class: if *units.read() == Units::Human { "seg active" } else { "seg" }, onclick: move |_| units.set(Units::Human), "Human" }
                        button { class: if *units.read() == Units::Si { "seg active" } else { "seg" }, onclick: move |_| units.set(Units::Si), "SI" }
                    }
                }
            }

            if let Some(v) = view {
                div { class: "content",
                    aside { class: "sidebar",
                        {render_sidebar(v, *units.read(), input_source.read().as_ref())}
                    }
                    main { class: "main",
                        if let Some(d) = *detail.read() {
                            {render_detail(v, d, *units.read(), *range.read(), *energy_unit.read(), *delay_secs.read(), input_source.read().as_ref(), detail, range, energy_unit)}
                        } else {
                            {render_main(v, *units.read(), detail)}
                        }
                    }
                }
            } else {
                div { class: "empty",
                    h2 { "No battery found" }
                    p { {error.read().clone().unwrap_or_else(|| "Unable to read any battery.".to_string())} }
                }
            }
        }
    }
}

fn refresh_batteries_from_snapshot(
    manager: &battery::Manager,
    old: &[(String, crate::model::History, crate::model::History, crate::model::History, crate::model::History)],
) -> Option<Vec<BatteryView>> {
    let found = manager.batteries().ok()?;
    let mut refreshed = Vec::new();
    for item in found {
        if let Ok(bat) = item {
            refreshed.push(BatteryView::new(bat));
        }
    }
    if refreshed.is_empty() {
        return None;
    }
    for view in &mut refreshed {
        let title = view.title().to_string();
        if let Some((_, v_hist, c_hist, p_hist, t_hist)) = old.iter().find(|(t, _, _, _, _)| *t == title) {
            view.voltage = v_hist.clone();
            view.current = c_hist.clone();
            view.power = p_hist.clone();
            view.temperature = t_hist.clone();
        }
        let _ = view.refresh_data();
    }
    Some(refreshed)
}

fn render_sidebar(v: &BatteryView, units: Units, source: Option<&InputSource>) -> Element {
    let b = &v.battery;
    let soc = b.state_of_charge().get::<battery::units::ratio::percent>();
    let state = v.state_label();
    let tech = format!("{}", b.technology());
    let vendor = b.vendor().unwrap_or("N/A").to_string();
    let model = b.model().unwrap_or("N/A").to_string();
    let serial = b.serial_number().unwrap_or("N/A").to_string();
    let cycles = b.cycle_count().map(|c| c.to_string()).unwrap_or_else(|| "N/A".to_string());
    let to_full = b.time_to_full().map(|t| Duration::from_secs(t.get::<battery::units::time::second>() as u64));
    let to_empty = b.time_to_empty().map(|t| Duration::from_secs(t.get::<battery::units::time::second>() as u64));
    let energy = match units {
        Units::Human => format!("{:.2} Wh", b.energy().get::<battery::units::energy::watt_hour>()),
        Units::Si => format!("{:.2} J", b.energy().get::<battery::units::energy::joule>()),
    };
    let full = match units {
        Units::Human => format!("{:.2} Wh", b.energy_full().get::<battery::units::energy::watt_hour>()),
        Units::Si => format!("{:.2} J", b.energy_full().get::<battery::units::energy::joule>()),
    };
    let design = match units {
        Units::Human => format!("{:.2} Wh", b.energy_full_design().get::<battery::units::energy::watt_hour>()),
        Units::Si => format!("{:.2} J", b.energy_full_design().get::<battery::units::energy::joule>()),
    };
    let voltage = format!("{:.2} V", b.voltage().get::<battery::units::electric_potential::volt>());
    let power = format!("{:.2} W", b.energy_rate().get::<battery::units::power::watt>());
    let health = format!("{:.2}%", b.state_of_health().get::<battery::units::ratio::percent>());
    let temp = if v.temperature.enabled { v.temperature.latest().map(|c| format!("{c:.2} \u{00B0}C")).unwrap_or_else(|| "N/A".to_string()) } else { "N/A".to_string() };

    rsx! {
        div { class: "card",
            div { class: "section-title", "STATE OF CHARGE" }
            div { class: "soc-row",
                div { class: "gauge",
                    div { class: "gauge-inner",
                        div { class: "gauge-value", "{soc:.1}%" }
                        div { class: "gauge-sub", "remaining" }
                    }
                }
                div { class: "soc-meta",
                    div { class: "pill-badge", "{state}" }
                    div { class: "meta-block",
                        div { class: "meta-label", "Time to full" }
                        div { class: "meta-value", "{format_duration(to_full)}" }
                    }
                    div { class: "meta-block",
                        div { class: "meta-label", "Time to empty" }
                        div { class: "meta-value", "{format_duration(to_empty)}" }
                    }
                }
            }
        }
        div { class: "card",
            div { class: "section-title", "INPUT SOURCE" }
            if let Some(s) = source {
                {info_row("Source", s.short_name())}
                {info_row("Type", &s.kind)}
                {info_row("Status", if s.online { "Online" } else { "Offline" })}
                {info_row("Voltage", &s.voltage.map(|x| format!("{x:.2} V")).unwrap_or_else(|| "N/A".to_string()))}
                {info_row("Current", &s.current.map(|x| format!("{x:.2} A")).unwrap_or_else(|| "N/A".to_string()))}
                {info_row("Power", &s.power.map(|x| format!("{x:.2} W")).unwrap_or_else(|| "N/A".to_string()))}
            } else {
                {info_row("Source", "N/A")}
                {info_row("Type", "N/A")}
                {info_row("Status", "N/A")}
                {info_row("Voltage", "N/A")}
                {info_row("Current", "N/A")}
                {info_row("Power", "N/A")}
            }
        }
        div { class: "card",
            div { class: "section-title", "DEVICE" }
            {info_row("Vendor", &vendor)}
            {info_row("Model", &model)}
            {info_row("Serial", &serial)}
            {info_row("Technology", &tech)}
            {info_row("Cycles", &cycles)}
        }
        div { class: "card",
            div { class: "section-title", "ENERGY" }
            {info_row("Power", &power)}
            {info_row("Voltage", &voltage)}
            {info_row("Health", &health)}
            {info_row("Energy", &energy)}
            {info_row("Last full", &full)}
            {info_row("Full design", &design)}
        }
        div { class: "card",
            div { class: "section-title", "ENVIRONMENT" }
            {info_row("Temperature", &temp)}
        }
    }
}

fn info_row(label: &str, value: &str) -> Element {
    let label = label.to_string();
    let value = value.to_string();
    rsx! {
        div { class: "info-row",
            span { class: "info-label", "{label}" }
            span { class: "info-value", "{value}" }
        }
    }
}

fn render_main(v: &BatteryView, _units: Units, detail: Signal<Option<CardDetail>>) -> Element {
    let b = &v.battery;
    let voltage = v.voltage.latest().map(|x| format!("{x:.2} V")).unwrap_or_else(|| "N/A".to_string());
    let current = v.current.latest().map(|x| format!("{x:.2} A")).unwrap_or_else(|| "N/A".to_string());
    let power = v.power.latest().map(|x| format!("{x:.2} W")).unwrap_or_else(|| "N/A".to_string());
    let temp = v.temperature.latest().map(|x| format!("{x:.1} \u{00B0}C")).unwrap_or_else(|| "N/A".to_string());
    let health = format!("{:.1}%", b.state_of_health().get::<battery::units::ratio::percent>());
    let plugged = if matches!(b.state(), battery::State::Charging | battery::State::Full) { "Yes" } else { "No" };
    let max_cap = format!("{:.1} Wh", b.energy_full().get::<battery::units::energy::watt_hour>());
    let status = format!("{:?}", b.state());
    let charge_time = match b.state() {
        battery::State::Charging => format_duration(b.time_to_full().map(|t| Duration::from_secs(t.get::<battery::units::time::second>() as u64))),
        battery::State::Discharging => format_duration(b.time_to_empty().map(|t| Duration::from_secs(t.get::<battery::units::time::second>() as u64))),
        _ => "N/A".to_string(),
    };

    rsx! {
        div { class: "metrics-grid",
            {metric_card("Voltage", &voltage, "V", "var(--accent)", sparkline_points(v.voltage.values()), detail, CardDetail::Metric(MetricKind::Voltage))}
            {metric_card("Current", &current, "A", "var(--violet)", sparkline_points(v.current.values()), detail, CardDetail::Metric(MetricKind::Current))}
            {metric_card("Wattage", &power, "W", "var(--green)", sparkline_points(v.power.values()), detail, CardDetail::Metric(MetricKind::Wattage))}
            {metric_card("Temperature", &temp, "T", "var(--amber)", sparkline_points(v.temperature.values()), detail, CardDetail::Metric(MetricKind::Temperature))}
            {info_card("Health", &health, "H", "var(--rose)", "State of health", detail, CardDetail::Health)}
            {info_card("Plugged", plugged, "P", "var(--teal)", "AC / charger connected", detail, CardDetail::Plugged)}
            {info_card("Max Capacity", &max_cap, "M", "var(--indigo)", &format!("Design {:.1} Wh", b.energy_full_design().get::<battery::units::energy::watt_hour>()), detail, CardDetail::MaxCapacity)}
            {info_card("Charge Status", &status, "S", "var(--lime)", "Discharging - Charging", detail, CardDetail::ChargeStatus)}
            {info_card("Charge Time", &charge_time, "C", "var(--orange)", if matches!(b.state(), battery::State::Charging) { "Time to full" } else if matches!(b.state(), battery::State::Discharging) { "Time to empty" } else { "No active charge timer" }, detail, CardDetail::ChargeTime)}
        }
    }
}

fn metric_card(
    title: &str,
    value: &str,
    icon: &str,
    color: &str,
    chart: ChartData,
    mut detail: Signal<Option<CardDetail>>,
    kind: CardDetail,
) -> Element {
    let title = title.to_string();
    let value = value.to_string();
    let icon = icon.to_string();
    let color = color.to_string();
    rsx! {
        div {
            class: "card metric-card clickable-card",
            style: "color:{color};",
            role: "button",
            tabindex: "0",
            onclick: move |_| detail.set(Some(kind)),
            onkeydown: move |e| {
                if e.key() == Key::Enter || e.key() == Key::Character(" ".to_string()) {
                    detail.set(Some(kind));
                }
            },
            div { class: "metric-head",
                div { class: "icon-badge", "{icon}" }
                div {
                    div { class: "metric-title", "{title}" }
                    div { class: "metric-sub", "Live reading" }
                }
            }
            div { class: "metric-value", "{value}" }
            if !chart.line.is_empty() {
                {chart_svg(&chart, "spark")}
            } else {
                div { class: "chart-empty", "Waiting for data..." }
            }
        }
    }
}

fn info_card(
    title: &str,
    value: &str,
    icon: &str,
    color: &str,
    sub: &str,
    mut detail: Signal<Option<CardDetail>>,
    kind: CardDetail,
) -> Element {
    let title = title.to_string();
    let value = value.to_string();
    let icon = icon.to_string();
    let color = color.to_string();
    let sub = sub.to_string();
    rsx! {
        div {
            class: "card metric-card clickable-card",
            style: "color:{color};",
            role: "button",
            tabindex: "0",
            onclick: move |_| detail.set(Some(kind)),
            onkeydown: move |e| {
                if e.key() == Key::Enter || e.key() == Key::Character(" ".to_string()) {
                    detail.set(Some(kind));
                }
            },
            div { class: "metric-head",
                div { class: "icon-badge", "{icon}" }
                div {
                    div { class: "metric-title", "{title}" }
                    div { class: "metric-sub", "{sub}" }
                }
            }
            div { class: "metric-value", "{value}" }
        }
    }
}

fn render_detail(
    v: &BatteryView,
    kind: CardDetail,
    units: Units,
    range: TimeRange,
    energy_unit: EnergyUnit,
    sample_delay: u64,
    source: Option<&InputSource>,
    mut detail: Signal<Option<CardDetail>>,
    mut range_sig: Signal<TimeRange>,
    mut energy_sig: Signal<EnergyUnit>,
) -> Element {
    let title = kind.title().to_string();
    let icon = kind.icon().to_string();
    let color = kind.color().to_string();

    let controls = match kind {
        CardDetail::Metric(_) => rsx! {
            div { class: "unit-toggle",
                for r in TimeRange::ALL {
                    button {
                        class: if range == r { "seg active" } else { "seg" },
                        onclick: move |_| range_sig.set(r),
                        "{r.label()}"
                    }
                }
            }
        },
        CardDetail::Health => rsx! {
            div { class: "unit-toggle",
                for u in [EnergyUnit::MWh, EnergyUnit::MAh] {
                    button {
                        class: if energy_unit == u { "seg active" } else { "seg" },
                        onclick: move |_| energy_sig.set(u),
                        "{u.label()}"
                    }
                }
            }
        },
        _ => rsx! {},
    };

    rsx! {
        div { class: "detail-view",
            div { class: "detail-head",
                button { class: "pill", onclick: move |_| detail.set(None), "\u{2190} Back" }
                div { class: "icon-badge", style: "color:{color};", "{icon}" }
                h2 { class: "detail-title", "{title}" }
                div { class: "spacer" }
                {controls}
            }
            {match kind {
                CardDetail::Metric(metric) => render_metric_detail(v, metric, units, range, sample_delay, color.clone()),
                CardDetail::Health => render_health_detail(v, energy_unit, color.clone()),
                _ => render_info_detail(v, kind, source, color.clone()),
            }}
        }
    }
}

fn render_metric_detail(
    v: &BatteryView,
    metric: MetricKind,
    units: Units,
    range: TimeRange,
    sample_delay: u64,
    color: String,
) -> Element {
    let (title, unit, offset, history) = match metric {
        MetricKind::Voltage => ("Voltage", "V", 0.0, &v.voltage),
        MetricKind::Current => ("Current", "A", 0.0, &v.current),
        MetricKind::Wattage => ("Wattage", "W", 0.0, &v.power),
        MetricKind::Temperature => (
            "Temperature",
            if units == Units::Human { "\u{00B0}C" } else { "K" },
            if units == Units::Si { 273.15 } else { 0.0 },
            &v.temperature,
        ),
    };
    let values: Vec<f64> = history
        .recent_values(range, Duration::from_secs(sample_delay.max(1)))
        .into_iter()
        .map(|x| x + offset)
        .collect();
    let current = values.last().copied();
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let avg = if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    };
    let chart = chart_data(&values, None);
    let current_text = current
        .map(|x| format!("{x:.2} {unit}"))
        .unwrap_or_else(|| "N/A".to_string());
    let subtitle = format!("last {}", range.label());

    rsx! {
        div { class: "card detail-chart-card", style: "color:{color};",
            div { class: "detail-chart-head",
                div {
                    div { class: "metric-title", "{title}" }
                    div { class: "metric-sub", "{subtitle}" }
                }
                div { class: "detail-current", "{current_text}" }
            }
            if !chart.line.is_empty() {
                {chart_svg(&chart, "detail-spark")}
            } else {
                div { class: "chart-empty", "Waiting for data..." }
            }
        }
        div { class: "stat-grid",
            {stat_card("Average", avg, unit, &color)}
            {stat_card("Minimum", min, unit, "var(--amber)")}
            {stat_card("Maximum", max, unit, "var(--green)")}
        }
    }
}

fn stat_card(title: &str, value: f64, unit: &str, color: &str) -> Element {
    let title = title.to_string();
    let unit = unit.to_string();
    let color = color.to_string();
    let text = if value.is_finite() {
        format!("{value:.2} {unit}")
    } else {
        "N/A".to_string()
    };
    rsx! {
        div { class: "card stat-card", style: "color:{color};",
            div { class: "stat-title", "{title}" }
            div { class: "stat-value", "{text}" }
        }
    }
}

fn format_energy(wh: f64, voltage: f64, unit: EnergyUnit) -> String {
    match unit {
        EnergyUnit::MWh => format!("{:.1} mWh", wh * 1000.0),
        EnergyUnit::MAh => format!("{:.1} mAh", (wh * 1000.0) / voltage.max(0.001)),
    }
}

fn render_health_detail(v: &BatteryView, energy_unit: EnergyUnit, _color: String) -> Element {
    let b = &v.battery;
    let health_pct = f32::from(b.state_of_health().get::<battery::units::ratio::percent>());
    let design_wh = f64::from(b.energy_full_design().get::<battery::units::energy::watt_hour>());
    let full_wh = f64::from(b.energy_full().get::<battery::units::energy::watt_hour>());
    let now_wh = f64::from(b.energy().get::<battery::units::energy::watt_hour>());
    let voltage_v = f64::from(b.voltage().get::<battery::units::electric_potential::volt>());
    let color = if health_pct >= 90.0 {
        "var(--green)"
    } else if health_pct >= 80.0 {
        "var(--amber)"
    } else {
        "var(--red)"
    };
    let health_note = if health_pct >= 90.0 {
        "Battery health is good."
    } else if health_pct >= 80.0 {
        "Battery health is moderate."
    } else {
        "Battery health is low."
    };
    let full_frac = (full_wh / design_wh.max(0.001)).clamp(0.0, 1.0) * 100.0;
    let now_frac = (now_wh / design_wh.max(0.001)).clamp(0.0, 1.0) * 100.0;
    let now_text = format_energy(now_wh, voltage_v, energy_unit);
    let full_text = format_energy(full_wh, voltage_v, energy_unit);
    let design_text = format_energy(design_wh, voltage_v, energy_unit);

    rsx! {
        div { class: "card health-card", style: "color:{color};",
            div { class: "health-head",
                div {
                    div { class: "stat-title", "Maximum Capacity" }
                    div { class: "health-value", "{health_pct:.1}%" }
                }
                div { class: "health-note",
                    div { class: "metric-sub", "Relative to original design capacity" }
                    div { class: "metric-title", "{health_note}" }
                }
            }
            div { class: "cap-bar",
                div { class: "cap-fill-full", style: "width:{full_frac:.2}%;" }
                div { class: "cap-fill-now", style: "width:{now_frac:.2}%;" }
                div { class: "cap-marker" }
            }
            div { class: "legend",
                span { class: "legend-dot", style: "background:currentColor;" }
                span { "Stored right now" }
                span { class: "legend-dot", style: "background:color-mix(in srgb, currentColor 35%, transparent);" }
                span { "Holds when full" }
                span { class: "legend-dot", style: "background:var(--dim);" }
                span { "Design max" }
            }
        }
        div { class: "stat-grid",
            div { class: "card stat-card", style: "color:{color};",
                div { class: "stat-title", "Stored right now" }
                div { class: "stat-value", "{now_text}" }
            }
            div { class: "card stat-card", style: "color:var(--accent);",
                div { class: "stat-title", "Holds when full" }
                div { class: "stat-value", "{full_text}" }
            }
            div { class: "card stat-card", style: "color:var(--violet);",
                div { class: "stat-title", "Design max" }
                div { class: "stat-value", "{design_text}" }
            }
        }
        div { class: "card",
            div { class: "section-title", "DETAILS" }
            {info_row("Health", &format!("{health_pct:.1}%"))}
            {info_row("Stored right now", &now_text)}
            {info_row("Holds when full", &full_text)}
            {info_row("Design max", &design_text)}
            {info_row("Voltage", &format!("{voltage_v:.2} V"))}
        }
    }
}

fn render_info_detail(
    v: &BatteryView,
    kind: CardDetail,
    source: Option<&InputSource>,
    color: String,
) -> Element {
    let b = &v.battery;
    let energy_now = format!("{:.1} Wh", b.energy().get::<battery::units::energy::watt_hour>());
    let energy_full = format!("{:.1} Wh", b.energy_full().get::<battery::units::energy::watt_hour>());
    let design = format!("{:.1} Wh", b.energy_full_design().get::<battery::units::energy::watt_hour>());
    let health = format!("{:.1}%", b.state_of_charge().get::<battery::units::ratio::percent>());
    let to_full = format_duration(b.time_to_full().map(|t| Duration::from_secs(t.get::<battery::units::time::second>() as u64)));
    let to_empty = format_duration(b.time_to_empty().map(|t| Duration::from_secs(t.get::<battery::units::time::second>() as u64)));
    let status = format!("{:?}", b.state());
    let power = format!("{:.2} W", b.energy_rate().get::<battery::units::power::watt>());

    let (value, sub, rows): (String, &str, Vec<(String, String)>) = match kind {
        CardDetail::Plugged => {
            let plugged = matches!(b.state(), battery::State::Charging | battery::State::Full);
            let mut rows = vec![
                ("Charger connected".to_string(), if plugged { "Yes" } else { "No" }.to_string()),
                ("Battery state".to_string(), v.state_label()),
            ];
            if let Some(s) = source {
                rows.push(("Input source".to_string(), s.short_name().to_string()));
                rows.push(("Source type".to_string(), s.kind.clone()));
                rows.push(("Source status".to_string(), if s.online { "Online" } else { "Offline" }.to_string()));
            }
            (if plugged { "Yes" } else { "No" }.to_string(), "AC / charger connected", rows)
        }
        CardDetail::MaxCapacity => (
            energy_full.clone(),
            "Last full charge capacity",
            vec![
                ("Stored right now".to_string(), energy_now),
                ("Holds when full".to_string(), energy_full.clone()),
                ("Design max".to_string(), design),
                ("Health".to_string(), health),
            ],
        ),
        CardDetail::ChargeStatus => (
            status.clone(),
            "Discharging - Charging",
            vec![
                ("State".to_string(), status),
                ("Time to full".to_string(), to_full.clone()),
                ("Time to empty".to_string(), to_empty.clone()),
                ("Energy rate".to_string(), power),
            ],
        ),
        CardDetail::ChargeTime => {
            let sub = match b.state() {
                battery::State::Charging => "Time to full",
                battery::State::Discharging => "Time to empty",
                _ => "No active charge timer",
            };
            let value = match b.state() {
                battery::State::Charging => to_full.clone(),
                battery::State::Discharging => to_empty.clone(),
                _ => "N/A".to_string(),
            };
            (value.clone(), sub, vec![
                ("State".to_string(), format!("{:?}", b.state())),
                ("Time to full".to_string(), to_full),
                ("Time to empty".to_string(), to_empty),
                ("Energy rate".to_string(), power),
            ])
        }
        _ => ("N/A".to_string(), "", vec![]),
    };

    rsx! {
        div { class: "card info-detail-card", style: "color:{color};",
            div { class: "stat-title", "{sub}" }
            div { class: "info-detail-value", "{value}" }
        }
        div { class: "card",
            div { class: "section-title", "DETAILS" }
            for (label, val) in rows {
                {info_row(&label, &val)}
            }
        }
    }
}

fn chart_svg(chart: &ChartData, class: &str) -> Element {
    let class = class.to_string();
    rsx! {
        svg { class: "{class}", view_box: "0 0 100 44", preserve_aspect_ratio: "none",
            line { x1: "0", y1: "4", x2: "100", y2: "4", stroke: "var(--border)", stroke_width: "0.6" }
            line { x1: "0", y1: "14", x2: "100", y2: "14", stroke: "var(--border)", stroke_width: "0.6" }
            line { x1: "0", y1: "24", x2: "100", y2: "24", stroke: "var(--border)", stroke_width: "0.6" }
            line { x1: "0", y1: "34", x2: "100", y2: "34", stroke: "var(--border)", stroke_width: "0.6" }
            line { x1: "0", y1: "42", x2: "100", y2: "42", stroke: "var(--border)", stroke_width: "0.6" }
            polygon { points: "{chart.fill}", fill: "currentColor", opacity: "0.18", stroke: "none" }
            polyline { points: "{chart.line}", fill: "none", stroke: "currentColor", stroke_width: "2.2", opacity: "0.16", stroke_linecap: "round", stroke_linejoin: "round" }
            polyline { points: "{chart.line}", fill: "none", stroke: "currentColor", stroke_width: "1.1", stroke_linecap: "round", stroke_linejoin: "round" }
            if let Some((x, y)) = chart.last {
                circle { cx: "{x}", cy: "{y}", r: "2.2", fill: "currentColor", opacity: "0.18" }
                circle { cx: "{x}", cy: "{y}", r: "1.2", fill: "currentColor" }
                circle { cx: "{x}", cy: "{y}", r: "0.55", fill: "white" }
            }
        }
    }
}

#[derive(Clone, Default, PartialEq)]
struct ChartData {
    line: String,
    fill: String,
    last: Option<(f64, f64)>,
}

fn sparkline_points(values: &std::collections::VecDeque<f64>) -> ChartData {
    let pts: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    chart_data(&pts, Some(60))
}

fn chart_data(values: &[f64], fixed_cap: Option<usize>) -> ChartData {
    let pts: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if pts.is_empty() {
        return ChartData::default();
    }

    // fixed_cap = Some(60) makes the card sparkline scroll over time;
    // fixed_cap = None spreads all detail points across the full chart width.
    let cap = fixed_cap.unwrap_or_else(|| pts.len().max(2));
    let window: Vec<f64> = if pts.len() > cap { pts[pts.len() - cap..].to_vec() } else { pts };

    let mut min = window.iter().copied().fold(f64::INFINITY, f64::min);
    let mut max = window.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).max(0.5);
    min -= span * 0.18;
    max += span * 0.18;

    let left = 2.0;
    let right = 98.0;
    let top = 4.0;
    let bottom = 42.0;
    let n = (if fixed_cap.is_some() { cap } else { window.len() }.saturating_sub(1)).max(1) as f64;

    let mut coords: Vec<(f64, f64)> = Vec::with_capacity(window.len());
    for (i, v) in window.iter().enumerate() {
        let slot = if fixed_cap.is_some() && window.len() < cap {
            (cap - window.len() + i) as f64
        } else {
            i as f64
        };
        let x = left + (slot / n) * (right - left);
        let y = bottom - ((v - min) / (max - min)) * (bottom - top);
        coords.push((x, y.clamp(top, bottom)));
    }

    let line = coords.iter().map(|(x, y)| format!("{x:.2},{y:.2}")).collect::<Vec<_>>().join(" ");
    let mut fill = format!("{:.2},{:.2} ", coords[0].0, bottom);
    fill.push_str(&coords.iter().map(|(x, y)| format!("{x:.2},{y:.2}")).collect::<Vec<_>>().join(" "));
    if let Some(last) = coords.last() {
        fill.push_str(&format!(" {:.2},{:.2}", last.0, bottom));
    }
    let last = coords.last().copied();

    ChartData { line, fill, last }
}

fn logo_data_url() -> &'static str {
    static URL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    URL.get_or_init(|| {
        const BYTES: &[u8] = include_bytes!("../logo_watt_pulse_small.png");
        format!("data:image/png;base64,{}", base64_encode(BYTES))
    })
    .as_str()
}

fn base64_encode(bytes: &[u8]) -> String {
    const ALPH: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((bytes.len() + 2) / 3) * 4);
    let mut i = 0;
    while i + 2 < bytes.len() {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8) | (bytes[i + 2] as u32);
        out.push(ALPH[((n >> 18) & 63) as usize] as char);
        out.push(ALPH[((n >> 12) & 63) as usize] as char);
        out.push(ALPH[((n >> 6) & 63) as usize] as char);
        out.push(ALPH[(n & 63) as usize] as char);
        i += 3;
    }
    let rem = bytes.len() - i;
    if rem == 1 {
        let n = (bytes[i] as u32) << 16;
        out.push(ALPH[((n >> 18) & 63) as usize] as char);
        out.push(ALPH[((n >> 12) & 63) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem == 2 {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8);
        out.push(ALPH[((n >> 18) & 63) as usize] as char);
        out.push(ALPH[((n >> 12) & 63) as usize] as char);
        out.push(ALPH[((n >> 6) & 63) as usize] as char);
        out.push('=');
    }
    out
}

const STYLE: &str = r#"
:root { font-family: Inter, system-ui, sans-serif; }
* { box-sizing: border-box; }
body { margin: 0; }
.app { min-height: 100vh; background: var(--bg); color: var(--text); transition: background-color .28s ease, color .28s ease; }
.app *, .app *::before, .app *::after { transition: background-color .28s ease, color .28s ease, border-color .28s ease, box-shadow .28s ease, fill .28s ease, stroke .28s ease, opacity .28s ease; }
.theme-dark { --bg:#090d1a; --bg2:#0d1224; --card:#12192e; --hover:#19233e; --border:#243252; --text:#e6edf7; --dim:#8b9ab4; --faint:#5c6b86; --accent:#38bdf8; --violet:#a78bfa; --green:#34d399; --amber:#fbbf24; --red:#f87171; --rose:#fb7185; --teal:#2dd4bf; --indigo:#818cf8; --lime:#a3e635; --orange:#fb923c; }
.theme-light { --bg:#f2f6fc; --bg2:#e8eef8; --card:#ffffff; --hover:#f4f8ff; --border:#d2dceb; --text:#1e293b; --dim:#475569; --faint:#64748b; --accent:#0ea5e9; --violet:#7c3aed; --green:#10b981; --amber:#d97706; --red:#ef4444; --rose:#e11d48; --teal:#14b8a6; --indigo:#6366f1; --lime:#65a30d; --orange:#ea580c; }
.topbar { display:flex; align-items:center; gap:16px; padding:12px 20px; background:var(--bg2); border-bottom:1px solid var(--border); position:sticky; top:0; transition: background-color .28s ease, border-color .28s ease, color .28s ease; }
.brand { display:flex; align-items:center; gap:8px; font-weight:700; font-size:20px; }
.logo { width:30px; height:30px; border-radius:9px; background:var(--accent); color:#09101a; display:flex; align-items:center; justify-content:center; font-size:16px; }
.logo-img { width:30px; height:30px; border-radius:8px; object-fit:contain; display:block; -webkit-user-drag: none; user-select: none; }
.brand-name.accent, .accent { color:var(--accent); }
.tabs { display:flex; gap:6px; flex-wrap:wrap; }
.tab, .pill, .seg { background:var(--card); color:var(--dim); border:1px solid var(--border); border-radius:10px; padding:7px 12px; cursor:pointer; }
.tab.active, .seg.active { color:var(--text); border-color:var(--accent); background:color-mix(in srgb, var(--accent) 18%, var(--card)); }
.spacer { flex:1; }
.actions { display:flex; gap:6px; align-items:center; }
.accent-btn { color:var(--accent); }
.icon-btn { width:38px; height:38px; padding:0; display:inline-flex; align-items:center; justify-content:center; font-size:18px; line-height:1; border-radius:10px; }
.unit-toggle { display:flex; gap:2px; padding:3px; border:1px solid var(--border); border-radius:10px; background:var(--bg); }
.seg { border:none; background:transparent; padding:6px 12px; }
.seg.active { background:var(--accent); color:#0b1220; }
.content { display:grid; grid-template-columns: 320px minmax(0,1fr); gap:0; }
.sidebar { padding:10px 6px 14px 14px; }
.main { padding:10px 10px 14px 10px; }
.card { background:var(--card); border:1px solid var(--border); border-radius:16px; padding:14px; margin-bottom:10px; box-shadow: 0 6px 18px rgba(0,0,0,0.08); }
.section-title { font-size:11px; color:var(--faint); font-weight:700; margin-bottom:8px; letter-spacing:.04em; }
.soc-row { display:flex; gap:14px; align-items:center; }
.gauge { width:120px; height:120px; border-radius:50%; border:10px solid #34d399; display:flex; align-items:center; justify-content:center; background:transparent; flex:0 0 auto; }
.gauge-inner { text-align:center; }
.gauge-value { font-size:24px; font-weight:700; color:var(--text); }
.gauge-sub { font-size:11px; color:var(--dim); }
.pill-badge { display:inline-block; padding:4px 10px; border-radius:999px; background:color-mix(in srgb, #34d399 18%, transparent); color:#34d399; font-size:12px; margin-bottom:10px; }
.meta-label { font-size:11px; color:var(--faint); }
.meta-value { font-size:14px; color:var(--text); font-weight:600; margin-bottom:8px; }
.info-row { display:flex; justify-content:space-between; gap:10px; padding:2px 0; font-size:13px; }
.info-label { color:var(--dim); }
.info-value { color:var(--text); font-weight:600; text-align:right; }
.metrics-grid { display:grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap:10px; }
.metric-card { min-height:180px; }
.clickable-card { cursor:pointer; }
.clickable-card:hover, .clickable-card:focus-visible { background:var(--hover); border-color:var(--accent); outline:none; }
.detail-view { display:flex; flex-direction:column; gap:12px; }
.detail-head { display:flex; align-items:center; gap:10px; padding:4px 0 8px; flex-wrap:wrap; }
.detail-title { margin:0; font-size:22px; color:var(--text); }
.detail-chart-card { padding:16px; }
.detail-chart-head { display:flex; justify-content:space-between; align-items:center; gap:12px; margin-bottom:10px; }
.detail-current { font-size:24px; font-weight:700; color:inherit; }
.detail-spark { width:100%; height:300px; color:inherit; background:transparent; border-radius:8px; display:block; }
.stat-grid { display:grid; grid-template-columns:repeat(auto-fit, minmax(180px, 1fr)); gap:10px; }
.stat-card { margin-bottom:0; }
.stat-title { font-size:12px; color:var(--dim); margin-bottom:6px; }
.stat-value { font-size:20px; font-weight:700; color:inherit; }
.health-head { display:flex; justify-content:space-between; align-items:flex-start; gap:20px; flex-wrap:wrap; }
.health-value { font-size:34px; font-weight:700; color:inherit; }
.health-note { text-align:right; }
.cap-bar { position:relative; height:28px; margin:18px 0 10px; border-radius:8px; border:1px solid var(--border); background:var(--bg2); overflow:hidden; }
.cap-fill-full { position:absolute; left:0; top:0; bottom:0; background:color-mix(in srgb, currentColor 35%, transparent); }
.cap-fill-now { position:absolute; left:0; top:0; bottom:0; background:color-mix(in srgb, currentColor 85%, transparent); }
.cap-marker { position:absolute; right:1px; top:0; bottom:0; width:2px; background:var(--dim); }
.legend { display:flex; align-items:center; gap:8px; flex-wrap:wrap; font-size:12px; color:var(--dim); }
.legend-dot { width:10px; height:10px; border-radius:50%; display:inline-block; }
.info-detail-card { padding:18px; }
.info-detail-value { font-size:30px; font-weight:700; color:inherit; }
.metric-head { display:flex; gap:8px; align-items:center; margin-bottom:10px; }
.icon-badge { width:28px; height:28px; border-radius:8px; background:color-mix(in srgb, currentColor 18%, transparent); color:inherit; display:flex; align-items:center; justify-content:center; font-weight:700; }
.metric-title { font-size:14px; font-weight:700; color:var(--text); }
.metric-sub { font-size:11px; color:var(--faint); }
.metric-value { font-size:24px; font-weight:700; color:inherit; margin:10px 0; }
.spark { width:100%; height:110px; color:inherit; background:transparent; border-radius:8px; display:block; }
.chart-empty { height:110px; display:flex; align-items:center; justify-content:center; color:var(--faint); font-size:12px; }
.empty { padding:60px 20px; text-align:center; color:var(--dim); }
@media (max-width: 900px) { .content { grid-template-columns: 1fr; } .sidebar { padding-right:14px; } .topbar { flex-wrap:wrap; } .spacer{display:none;} }
"#;

