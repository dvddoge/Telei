#![cfg_attr(not(feature = "qa"), windows_subsystem = "windows")]
mod audio;
mod capture;
mod codec;
mod control;
mod net;
mod session;
mod ui;
use eframe::egui;
fn main() -> eframe::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_title("Telei")
        .with_icon(ui::icon())
        .with_decorations(false)
        .with_inner_size([1220., 792.])
        .with_min_inner_size([570., 540.]);
    eframe::run_native(
        "Telei",
        eframe::NativeOptions {
            viewport,
            centered: true,
            vsync: true,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(ui::Studio::new(cc)))),
    )
}
#[cfg(test)]
mod tests;
