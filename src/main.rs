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
    let config_path = env::args().nth(1);
    let app_config = AppConfig::new(config_path)?;
    app_config.init_logging()?;

    let result = gpui_viewer::run(app_config);

    match result {
        Ok(()) => Ok(()),
        Err(e) => {
            log::error!("Application error: {:#?}", e);
            Err(e)
        }
    }
}
