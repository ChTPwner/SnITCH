#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod configuration;
mod controller;
#[cfg(feature = "gpui-prototype")]
mod gpui_viewer;
#[cfg(not(feature = "gpui-prototype"))]
mod input_viewer;
mod skins;
const APP_NAME: &str = "SnITCH";
use std::{env, error::Error};

#[cfg(not(feature = "gpui-prototype"))]
use ggez::{event, ContextBuilder};
#[cfg(not(feature = "gpui-prototype"))]
use input_viewer::InputViewer;

use configuration::AppConfig;

fn main() -> Result<(), Box<dyn Error>> {
    /* Setup Configs */
    let config_path = env::args().nth(1);
    let app_config = AppConfig::new(config_path)?;
    app_config.init_logging()?;

    #[cfg(feature = "gpui-prototype")]
    let result = gpui_viewer::run(app_config);
    #[cfg(not(feature = "gpui-prototype"))]
    let result = run_ggez(app_config);

    match result {
        Ok(()) => Ok(()),
        Err(e) => {
            log::error!("Application error: {:#?}", e);
            Err(e)
        }
    }
}

#[cfg(not(feature = "gpui-prototype"))]
fn run_ggez(app_config: AppConfig) -> Result<(), Box<dyn Error>> {
    let (mut ctx, event_loop) = ContextBuilder::new(APP_NAME, "ChTPwner")
        .add_resource_path(&app_config.skin.skins_path)
        .build()
        .expect("aieee, could not create ggez context!");

    let input_viewer = InputViewer::new(&mut ctx, app_config)?;
    event::run(ctx, event_loop, input_viewer)?;
    Ok(())
}
