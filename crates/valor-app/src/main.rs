#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use valor_app::{ipc, shell_app::ValorShellApp};
fn main() -> eframe::Result<()> {
    let _guard = match ipc::SingleInstanceGuard::try_acquire() {
        Ok(Some(g)) => Some(g),
        Ok(None) => return Ok(()),
        Err(_) => None,
    };
    let win_w = 1280.;
    let win_h = 800.;
    let app_icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/cinema.png"))
        .unwrap_or_default();

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Personal Cinema")
            .with_drag_and_drop(true)
            .with_icon(std::sync::Arc::new(app_icon))
            .with_inner_size([win_w, win_h])
            .with_min_inner_size([680.0, 475.0])
            .with_transparent(false),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Personal Cinema",
        native_options,
        Box::new(move |cc| {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "Inter".to_owned(),
                std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
                    "../../../assets/fonts/Inter.ttf"
                ))),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "Inter".to_owned());
            cc.egui_ctx.set_fonts(fonts);
            Ok(Box::new(ValorShellApp::new(cc)?))
        }),
    )
}
