#![allow(
    clippy::collapsible_if,
    clippy::manual_strip,
    clippy::too_many_arguments
)]

mod agent;
mod app;
mod markdown;
mod review;
mod source;
mod theme;
#[cfg(target_os = "linux")]
mod tray;
mod vault;
mod vault_watch;
mod widgets;
mod workspace;

use eframe::egui;

const APP_ID: &str = env!("CARGO_PKG_NAME");
use theme::PRODUCT_NAME as APP_NAME;

fn main() -> eframe::Result {
    let mut args = std::env::args_os().skip(1);
    if let Some(command) = args.next() {
        if command == "--help" || command == "-h" {
            println!("{APP_NAME}\nUsage: ruby-vault [agent --help]");
            return Ok(());
        }
        if command == "--version" || command == "-V" {
            println!("{APP_NAME} {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        if command != "agent" {
            eprintln!("Usage: ruby-vault [agent --help]");
            std::process::exit(2);
        }
        if let Err(error) = agent::cli(args) {
            eprintln!(
                "{}",
                serde_json::json!({"api_version": 1, "error": error.to_string()})
            );
            std::process::exit(1);
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([920.0, 600.0])
            .with_decorations(false)
            .with_icon(ruby_icon())
            .with_app_id(APP_ID),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    #[cfg(target_os = "linux")]
    {
        tray::run(options)
    }

    #[cfg(not(target_os = "linux"))]
    {
        eframe::run_native(
            APP_NAME,
            options,
            Box::new(|cc| {
                theme::install_fonts(&cc.egui_ctx);
                Ok(Box::new(app::RubyApp::new()))
            }),
        )
    }
}

fn ruby_icon() -> egui::IconData {
    const SIZE: u32 = 128;
    let image = image::imageops::resize(
        &theme::brand_image(),
        SIZE,
        SIZE,
        image::imageops::FilterType::Nearest,
    );
    egui::IconData {
        rgba: image.into_raw(),
        width: SIZE,
        height: SIZE,
    }
}
