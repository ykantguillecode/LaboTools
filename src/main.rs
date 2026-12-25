mod app;
mod blots;
mod calculators;
mod culture;
mod dashboard;
mod inventory;
mod notebook;
mod plates;
mod protocols;
mod session;
mod settings;
mod stocks;
#[cfg(test)]
mod test_window;
mod timers;
mod ui_state;
#[cfg(test)]
mod window_tests;
mod wizard;

use std::path::PathBuf;

use severo_core::{demo, format, lab, storage};
use severo_ui::{chart, motion, snapshot, theme, widgets, window};

use lab::ThemeChoice;

fn main() -> eframe::Result {
    let mut launch = app::Launch::default();

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo" => launch.demo = true,
            "--snapshot" => launch.snapshot = args.next().map(PathBuf::from),
            "--wizard" => launch.wizard = args.next().and_then(|v| v.parse().ok()),
            "--view" => launch.view = args.next(),
            "--size" => {
                launch.size = args.next().and_then(|value| {
                    let (w, h) = value.split_once('x')?;
                    Some([w.trim().parse().ok()?, h.trim().parse().ok()?])
                });
            }
            "--theme" => {
                launch.theme = match args.next().as_deref() {
                    Some("dark") => Some(ThemeChoice::Dark),
                    Some("light") => Some(ThemeChoice::Light),
                    _ => Some(ThemeChoice::System),
                }
            }
            "--help" | "-h" => {
                println!(
                    "Severo — local lab notebook and bench tools\n\n\
                     Usage: severo [--demo] [--theme dark|light] [--view NAME]\n\n\
                     Development flags:\n  \
                     --demo              open the example lab without touching your data\n  \
                     --snapshot PATH     render one frame to PATH and exit\n  \
                     --wizard N          show setup assistant step N (1-4); use with --demo\n  \
                     --view NAME         today, notebook, protocols, plates, blots, culture, inventory, stocks, timers, calculators, settings\n  \
                     --theme NAME        light, dark or system\n  \
                     --size WxH          window size, e.g. 1000x700\n"
                );
                return Ok(());
            }
            _ => {}
        }
    }

    let snapshot = launch.snapshot.is_some();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Severo")
            // Matches StartupWMClass in packaging/severo.desktop, so the shell
            // groups the window with the launcher.
            .with_app_id("severo")
            .with_decorations(false)
            .with_inner_size(launch.size.unwrap_or(if snapshot {
                [1400.0, 900.0]
            } else {
                [1280.0, 840.0]
            }))
            .with_min_inner_size([window::MIN_WIDTH, window::MIN_HEIGHT]),
        ..Default::default()
    };

    eframe::run_native(
        "Severo",
        options,
        Box::new(move |cc| Ok(Box::new(app::Severo::new(cc, launch)))),
    )
}
