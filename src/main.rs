mod app;
mod model;
mod widgets;

fn main() -> eframe::Result<()> {
    let config = match app::Config::from_env() {
        Ok(Some(config)) => config,
        Ok(None) => return Ok(()),
        Err(message) => {
            eprintln!("watt_pulse: {}", message);
            std::process::exit(2);
        }
    };

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Watt Pulse")
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([920.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Watt Pulse",
        options,
        Box::new(move |cc| Ok(Box::new(app::WattPulseApp::new(cc, config)))),
    )
}
