#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod configuration;
mod controller;
mod gpui_viewer;
mod skins;
const APP_NAME: &str = "SnITCH";
use std::{env, error::Error};

use configuration::AppConfig;

fn main() -> Result<(), Box<dyn Error>> {
    /* Setup Configs */
    let app_config = match load_config(env::args().nth(1)) {
        Ok(config) => config,
        Err(error) => {
            // Windows releases and macOS app launches have no console to print to.
            if let Err(log_error) = AppConfig::init_fallback_logging() {
                eprintln!("Failed to initialize logging: {log_error}");
            }
            log::error!("Failed to start: {}", error);
            return Err(error);
        }
    };

    let result = gpui_viewer::run(app_config);

    match result {
        Ok(()) => Ok(()),
        Err(e) => {
            log::error!("Application error: {:#?}", e);
            Err(e)
        }
    }
}

fn load_config(path: Option<String>) -> Result<AppConfig, Box<dyn Error>> {
    let config = AppConfig::new(path)?;
    config.init_logging()?;
    Ok(config)
}
