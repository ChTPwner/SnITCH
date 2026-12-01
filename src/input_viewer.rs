use crate::configuration::AppConfig;
use crate::controller::button_state::ButtonState;
use crate::controller::controller_impl::ControllerData;
use crate::skins::skin::SkinData;

use ggez::{
    conf, event,
    graphics::{self, Color, DrawParam, Text, TextFragment},
    input::keyboard::Key,
    winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle},
    Context, GameResult,
};
use rusb2snes::{SyncClient, USB2SnesEndpoint};
use std::error::Error;
// use winit::keyboard::{Key, NamedKey};

pub const APP_NAME: &str = "SnITCH";

pub struct InputViewer {
    config: AppConfig,
    controller: ControllerData,
    skin: SkinData,
    client: Option<SyncClient>,
    events: ButtonState,
    error_message: Option<String>,
    prev_error_message: Option<String>,
    window_title: String,
    endpoint: USB2SnesEndpoint,
    wayland: bool,
}

impl InputViewer {
    pub fn new(ctx: &mut Context, config: AppConfig) -> Result<Self, Box<dyn Error>> {
        let controller = ControllerData::new(&config.controller)?;
        let config_copy = config.clone();
        let skin = SkinData::new(&config.skin, ctx)?;
        let wayland = matches!(
            ctx.gfx.window().display_handle()?.as_raw(),
            RawDisplayHandle::Wayland(_)
        );

        // Set the window size

        let endpoint = config_copy.usb2snes.unwrap_or_default();
        let window_title = format!("{} - {}", APP_NAME, controller.layout_name);
        InputViewer::set_size(ctx, &skin)?;
        ctx.gfx.set_mode(conf::WindowMode {
            width: skin.current_skin.background.width,
            height: skin.current_skin.background.height,
            resizable: true,
            resize_on_scale_factor_change: false,
            ..Default::default()
        })?;
        ctx.gfx.set_window_title(&window_title);

        Ok(Self {
            config,
            controller,
            skin,
            client: None,
            events: ButtonState::default(),
            error_message: None,
            prev_error_message: None,
            window_title,
            endpoint,
            wayland,
        })
    }

    fn set_size(ctx: &mut Context, skin: &SkinData) -> Result<(), Box<dyn Error>> {
        ctx.gfx.set_drawable_size(
            skin.current_skin.background.width,
            skin.current_skin.background.height,
        )?;
        Ok(())
    }

    fn connect(&mut self) -> Result<Option<SyncClient>, Box<dyn Error>> {
        let client = match SyncClient::connect(&self.endpoint) {
            Ok(mut s) => {
                s.set_name(String::from(APP_NAME))?;
                match s.list_device() {
                    Ok(l) => {
                        if !l.is_empty() {
                            s.attach(&l[0])?;
                            let msg = format!("Attached to {}", l[0]);
                            log::info!("{}", msg);
                        } else {
                            self.error_message =
                                Some("Not attached to usb2snes compatible endpoint".to_string());
                        }
                    }
                    Err(_) => {
                        log::warn!("No device available");
                        return Ok(Some(s));
                    }
                }
                Some(s)
            }
            Err(_) => {
                self.error_message = Some("Not connected to usb2snes websocket".to_string());
                None
            }
        };

        Ok(client)
    }

    fn update_title(&mut self) {
        self.window_title = format!("{} - {}", APP_NAME, self.controller.layout_name);
    }
}

impl event::EventHandler for InputViewer {
    fn update(&mut self, ctx: &mut Context) -> GameResult {
        // get next layout
        if ctx
            .keyboard
            .is_logical_key_just_released(&Key::Character("j".into()))
        {
            self.controller.get_next_layout();
            self.window_title = format!("{} - {}", APP_NAME, self.controller.layout_name);
        // get previous layout
        } else if ctx
            .keyboard
            .is_logical_key_just_released(&Key::Character("k".into()))
        {
            self.controller.get_prev_layout();
            self.update_title();
        // get next background
        } else if ctx
            .keyboard
            .is_logical_key_just_released(&Key::Character("b".into()))
        {
            match self.skin.current_skin.get_next_background() {
                Ok(s) => {
                    self.config.skin.skin_background = Some(s);
                    self.skin = match SkinData::new(&self.config.skin, ctx) {
                        Ok(s) => s,
                        Err(e) => {
                            self.error_message = Some(format!("Error changing background: {}", e));
                            return Ok(());
                        }
                    };
                }
                Err(e) => {
                    self.error_message = Some(format!("Error changing background: {}", e));
                }
            }
        } else if ctx
            .keyboard
            .is_logical_key_just_released(&Key::Character("h".into()))
        {
            // get previous skin
            match self.skin.get_previous_skin(&mut self.config.skin, ctx) {
                Ok(_) if !self.wayland => match InputViewer::set_size(ctx, &self.skin) {
                    Ok(_) => {}
                    Err(e) => self.error_message = Some(format!("Error resizing window: {}", e)),
                },
                Ok(_) => {}
                Err(e) => {
                    self.error_message = Some(format!("Error changing skin: {}", e));
                }
            };
        } else if ctx
            .keyboard
            .is_logical_key_just_released(&Key::Character("l".into()))
        {
            // get next skin
            match self.skin.get_next_skin(&mut self.config.skin, ctx) {
                Ok(_) if !self.wayland => match InputViewer::set_size(ctx, &self.skin) {
                    Ok(_) => {}
                    Err(e) => self.error_message = Some(format!("Error resizing window: {}", e)),
                },
                Ok(_) => {}
                Err(e) => {
                    self.error_message = Some(format!("Error changing skin: {}", e));
                }
            };
        } else {
            match self.client {
                Some(ref mut c) => match self.controller.current_addresses.pushed(c) {
                    Ok(e) => {
                        self.events = e;
                        self.error_message = None;
                    }
                    Err(_) => {
                        self.events = ButtonState::default();
                        self.client = None;
                    }
                },
                None => match self.connect() {
                    Ok(c) => self.client = c,
                    Err(_) => self.client = None,
                },
            };
        }

        if self.error_message != self.prev_error_message {
            if let Some(ref deb) = self.error_message {
                log::error!("{}", deb);
            }
            self.prev_error_message = self.error_message.clone();
        }
        let window_title = format!("{} - {}", APP_NAME, self.controller.layout_name);
        ctx.gfx.set_window_title(&window_title);
        Ok(())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult {
        let mut canvas = graphics::Canvas::from_frame(ctx, Color::BLACK);
        let (scale, offset_x, offset_y) = if self.wayland {
            let (width, height) = ctx.gfx.drawable_size();
            fit_transform(
                width,
                height,
                self.skin.current_skin.background.width,
                self.skin.current_skin.background.height,
            )
        } else {
            (1.0, 0.0, 0.0)
        };

        // draw background
        canvas.draw(
            &self.skin.current_skin.background.image,
            DrawParam::new()
                .dest([offset_x, offset_y])
                .scale([scale, scale]),
        );

        // Draw inputs
        self.events.iter().for_each(|event| {
            let button = &self.skin.current_skin.buttons[event];
            let point = button.rect.point();
            canvas.draw(
                &button.image,
                DrawParam::default()
                    .dest([offset_x + point.x * scale, offset_y + point.y * scale])
                    .scale([scale, scale]),
            );
        });

        // draw error message
        if let Some(ref msg) = self.error_message {
            let text = Text::new(TextFragment {
                text: msg.to_string(),
                color: Some(Color::RED),
                ..Default::default()
            });
            canvas.draw(&text, DrawParam::default());
        }

        canvas.finish(ctx)
    }
}

fn fit_transform(
    viewport_width: f32,
    viewport_height: f32,
    skin_width: f32,
    skin_height: f32,
) -> (f32, f32, f32) {
    let scale = (viewport_width / skin_width).min(viewport_height / skin_height);
    let offset_x = (viewport_width - skin_width * scale) / 2.0;
    let offset_y = (viewport_height - skin_height * scale) / 2.0;
    (scale, offset_x, offset_y)
}

#[cfg(test)]
mod tests {
    use super::fit_transform;

    #[test]
    fn fit_transform_preserves_aspect_ratio_and_centers_skin() {
        let (scale, offset_x, offset_y) = fit_transform(320.0, 120.0, 1202.0, 572.0);

        assert!((scale - (120.0 / 572.0)).abs() < f32::EPSILON);
        assert!(offset_x > 0.0);
        assert_eq!(offset_y, 0.0);
        assert!((1202.0 * scale + 2.0 * offset_x - 320.0).abs() < 0.001);
    }
}
