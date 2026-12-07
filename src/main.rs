#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anna_cli;
mod i18n;
mod installer;
mod server;
mod state;
mod zlib_cli;

use std::sync::Arc;
use tauri::{WebviewUrl, WebviewWindowBuilder};

use crate::installer::install_all;
use crate::state::{StateManager, APP_NAME, APP_VERSION};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let do_install = args.iter().any(|a| a == "--install");
    let no_ui = args.iter().any(|a| a == "--no-ui");
    let smoke_test = args.iter().any(|a| a == "--smoke-test");

    if do_install {
        let report = install_all(true, true);
        if let Ok(json) = serde_json::to_string_pretty(&report) {
            println!("{json}");
        }
        if no_ui {
            std::process::exit(if report.ok { 0 } else { 1 });
        }
    }

    let state = Arc::new(StateManager::new());
    let port = server::start_server(Arc::clone(&state)).expect("Failed to start local server");

    if smoke_test {
        let z = zlib_cli::status();
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "ok": true,
                "port": port,
                "app": APP_NAME,
                "version": APP_VERSION,
                "zlib": z,
            }))
            .unwrap()
        );
        return;
    }

    let url: tauri::Url = format!("http://127.0.0.1:{port}/")
        .parse()
        .expect("Valid local URL");

    tauri::Builder::default()
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title(format!("{APP_NAME} v{APP_VERSION}"))
                .inner_size(1280.0, 840.0)
                .min_inner_size(960.0, 640.0)
                .disable_drag_drop_handler()
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Failed to run Fazelib");
}