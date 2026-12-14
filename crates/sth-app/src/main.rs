//! Sthapati desktop app.
//!
//! `sthapati` opens the start screen. `sthapati --screenshot DIR` saves the
//! main screens as PNG files in DIR and quits.

mod app;
mod engine;
mod house;
mod icons;
mod iso3d;
mod plan_painter;
mod screens;
mod shots;
mod theme;

fn main() -> eframe::Result {
    engine::install_quiet_hook();
    let mut args = std::env::args().skip(1);
    let mut shot_dir = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--screenshot" => {
                let dir = std::path::PathBuf::from(
                    args.next().unwrap_or_else(|| "docs/screenshots".into()),
                );
                if let Err(e) = std::fs::create_dir_all(&dir) {
                    eprintln!("cannot create {}: {e}", dir.display());
                    std::process::exit(2);
                }
                shot_dir = Some(dir);
            }
            "--help" | "-h" => {
                println!("sthapati [--screenshot DIR]");
                return Ok(());
            }
            other => {
                eprintln!("unknown option {other}; try --help");
                std::process::exit(2);
            }
        }
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Sthapati")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1100.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Sthapati",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, shot_dir.map(shots::Shots::new))))),
    )
}
