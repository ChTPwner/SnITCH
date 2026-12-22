use crate::configuration::{AppConfig, SkinConfig};
use crate::controller::button_state::ButtonState;
use crate::controller::controller_impl::ControllerData;
use crate::controller::pressed::Pressed;
use crate::controller::usb_polling::{ConnectionStatus, UsbPolling};
use crate::skins::skin::{Skin, SkinData};

use ggez::{
    conf, event,
    graphics::{self, Color, DrawParam, Image, ImageFormat, Text, TextFragment},
    input::keyboard::Key,
    Context, GameResult,
};
use std::{collections::BTreeMap, error::Error, path::Path};
// use winit::keyboard::{Key, NamedKey};

pub const APP_NAME: &str = "SnITCH";

struct SkinImages {
    background: Image,
    buttons: BTreeMap<Pressed, Image>,
}

fn decode_skin_image(path: &Path) -> Result<image::RgbaImage, Box<dyn Error>> {
    let bytes = std::fs::read(path)
        .map_err(|error| format!("Failed to read image '{}': {}", path.display(), error))?;
    let decoded = image::load_from_memory(&bytes)
        .map_err(|error| format!("Failed to decode image '{}': {}", path.display(), error))?;
    Ok(decoded.into_rgba8())
}

impl SkinImages {
    fn load_image(
        ctx: &mut Context,
        path: &Path,
        expected_dimensions: (u32, u32),
    ) -> Result<Image, Box<dyn Error>> {
        let decoded = decode_skin_image(path)?;
        let (width, height) = decoded.dimensions();
        if (width, height) != expected_dimensions {
            return Err(format!(
                "Image dimensions changed while loading '{}'",
                path.display()
            )
            .into());
        }
        Ok(Image::from_pixels(
            ctx,
            decoded.as_raw(),
            ImageFormat::Rgba8UnormSrgb,
            width,
            height,
        ))
    }

    fn load(ctx: &mut Context, skin: &Skin) -> Result<Self, Box<dyn Error>> {
        let background = &skin.background;
        let background = Self::load_image(
            ctx,
            &background.image_path,
            (background.width, background.height),
        )?;
        let mut buttons = BTreeMap::new();
        for button in &skin.buttons.0 {
            let image = Self::load_image(ctx, &button.image_path, (button.width, button.height))?;
            buttons.insert(button.name, image);
        }
        Ok(Self {
            background,
            buttons,
        })
    }
}

pub struct InputViewer {
    config: AppConfig,
    controller: ControllerData,
    skin: SkinData,
    skin_images: SkinImages,
    polling: UsbPolling,
    events: ButtonState,
    error_message: Option<String>,
    prev_error_message: Option<String>,
    connection_status: ConnectionStatus,
    window_title: String,
}

impl InputViewer {
    pub fn new(ctx: &mut Context, config: AppConfig) -> Result<Self, Box<dyn Error>> {
        let controller = ControllerData::new(&config.controller)?;
        let skin = SkinData::new(&config.skin)?;
        let skin_images = SkinImages::load(ctx, &skin.current_skin)?;

        // Set the window size

        let endpoint = config.usb2snes.clone().unwrap_or_default();
        let window_title = format!("{} - {}", APP_NAME, controller.layout_name);
        InputViewer::set_size(ctx, &skin)?;
        ctx.gfx.set_mode(conf::WindowMode {
            width: skin.current_skin.background.width as f32,
            height: skin.current_skin.background.height as f32,
            resizable: true,
            resize_on_scale_factor_change: false,
            ..Default::default()
        })?;
        ctx.gfx.set_window_title(&window_title);
        let polling = UsbPolling::start(endpoint, controller.current_addresses)?;

        Ok(Self {
            config,
            controller,
            skin,
            skin_images,
            polling,
            events: ButtonState::default(),
            error_message: None,
            prev_error_message: None,
            connection_status: ConnectionStatus::Connecting,
            window_title,
        })
    }

    fn set_size(ctx: &mut Context, skin: &SkinData) -> Result<(), Box<dyn Error>> {
        let width = skin.current_skin.background.width as f32;
        let height = skin.current_skin.background.height as f32;
        ctx.gfx.set_drawable_size(width, height)?;
        // ggez's scale-factor handler reads the original context configuration.
        ctx.fields.conf.window_mode.width = width;
        ctx.fields.conf.window_mode.height = height;
        Ok(())
    }

    fn update_title(&mut self) {
        self.window_title = format!("{} - {}", APP_NAME, self.controller.layout_name);
    }

    fn change_skin(
        &mut self,
        ctx: &mut Context,
        change: impl FnOnce(&mut SkinData, &mut SkinConfig) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        let mut skin = self.skin.clone();
        let mut config = self.config.skin.clone();
        change(&mut skin, &mut config)?;
        let images = SkinImages::load(ctx, &skin.current_skin)?;
        self.skin = skin;
        self.skin_images = images;
        self.config.skin = config;
        Ok(())
    }
}

impl event::EventHandler for InputViewer {
    fn update(&mut self, ctx: &mut Context) -> GameResult {
        let snapshot = self.polling.snapshot();
        self.events = snapshot.buttons;
        if self.connection_status != snapshot.status {
            if let Some(message) = snapshot.status.message() {
                log::error!("{}", message);
            }
            self.connection_status = snapshot.status;
        }
        // get next layout
        if ctx
            .keyboard
            .is_logical_key_just_released(&Key::Character("j".into()))
        {
            self.controller.get_next_layout();
            if let Err(error) = self
                .polling
                .set_addresses(self.controller.current_addresses)
            {
                self.error_message = Some(error.to_string());
            }
            self.window_title = format!("{} - {}", APP_NAME, self.controller.layout_name);
        // get previous layout
        } else if ctx
            .keyboard
            .is_logical_key_just_released(&Key::Character("k".into()))
        {
            self.controller.get_prev_layout();
            if let Err(error) = self
                .polling
                .set_addresses(self.controller.current_addresses)
            {
                self.error_message = Some(error.to_string());
            }
            self.update_title();
        // get next background
        } else if ctx
            .keyboard
            .is_logical_key_just_released(&Key::Character("b".into()))
        {
            if let Err(e) = self.change_skin(ctx, |skin, config| {
                config.skin_background = Some(skin.current_skin.get_next_background()?);
                *skin = SkinData::new(config)?;
                Ok(())
            }) {
                self.error_message = Some(format!("Error changing background: {}", e));
            }
        } else if ctx
            .keyboard
            .is_logical_key_just_released(&Key::Character("h".into()))
        {
            // get previous skin
            match self.change_skin(ctx, |skin, config| skin.get_previous_skin(config)) {
                Ok(_) => match InputViewer::set_size(ctx, &self.skin) {
                    Ok(_) => {}
                    Err(e) => self.error_message = Some(format!("Error resizing window: {}", e)),
                },
                Err(e) => {
                    self.error_message = Some(format!("Error changing skin: {}", e));
                }
            };
        } else if ctx
            .keyboard
            .is_logical_key_just_released(&Key::Character("l".into()))
        {
            // get next skin
            match self.change_skin(ctx, |skin, config| skin.get_next_skin(config)) {
                Ok(_) => match InputViewer::set_size(ctx, &self.skin) {
                    Ok(_) => {}
                    Err(e) => self.error_message = Some(format!("Error resizing window: {}", e)),
                },
                Err(e) => {
                    self.error_message = Some(format!("Error changing skin: {}", e));
                }
            };
        } else {
            if snapshot.status == ConnectionStatus::Connected {
                self.error_message = None;
            }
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

        // draw background
        canvas.draw(&self.skin_images.background, DrawParam::new());

        // Draw inputs
        self.events.iter().for_each(|event| {
            let button = &self.skin.current_skin.buttons[event];
            canvas.draw(
                &self.skin_images.buttons[&event],
                DrawParam::default().dest([button.x, button.y]),
            );
        });

        // draw error message
        if let Some(msg) = self.connection_status.message() {
            let text = Text::new(TextFragment {
                text: msg.to_owned(),
                color: Some(Color::RED),
                ..Default::default()
            });
            canvas.draw(&text, DrawParam::default());
        }
        if let Some(ref msg) = self.error_message {
            let text = Text::new(TextFragment {
                text: msg.to_string(),
                color: Some(Color::RED),
                ..Default::default()
            });
            let y = if self.connection_status.message().is_some() {
                24.0
            } else {
                0.0
            };
            canvas.draw(&text, DrawParam::default().dest([0.0, y]));
        }

        canvas.finish(ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::decode_skin_image;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn decodes_native_paths_and_reports_missing_or_invalid_images() {
        let dir = std::env::temp_dir().join(format!(
            "snitch-image-loader-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let image_path = dir.join("button.png");
        image::RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 4]))
            .save(&image_path)
            .unwrap();

        let decoded = decode_skin_image(&image_path).unwrap();
        assert_eq!(decoded.dimensions(), (3, 2));
        assert_eq!(decoded.get_pixel(0, 0).0, [1, 2, 3, 4]);

        let missing = dir.join("missing.png");
        let error = decode_skin_image(&missing).unwrap_err().to_string();
        assert!(error.contains("Failed to read image"));
        assert!(error.contains(&missing.display().to_string()));

        let invalid = dir.join("invalid.png");
        std::fs::write(&invalid, b"not an image").unwrap();
        let error = decode_skin_image(&invalid).unwrap_err().to_string();
        assert!(error.contains("Failed to decode image"));
        assert!(error.contains(&invalid.display().to_string()));

        std::fs::remove_file(image_path).unwrap();
        std::fs::remove_file(invalid).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
