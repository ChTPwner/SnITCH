use crate::controller::pressed::Pressed;
use crate::skins::parse_attributes;

use quick_xml::events::BytesStart;
use std::{error::Error, path::Path};

#[derive(Debug, Clone)]
pub struct Button {
    pub name: Pressed,
    pub image_path: std::path::PathBuf,
    pub x: f32,
    pub y: f32,
    pub width: u32,
    pub height: u32,
}

impl Button {
    pub fn new(t: BytesStart, skin_dir: &Path) -> Result<Self, Box<dyn Error>> {
        let attributes = parse_attributes(t)?;
        let x = attributes.get("x").ok_or("missing x")?.parse::<f32>()?;
        let y = attributes.get("y").ok_or("missing y")?.parse::<f32>()?;
        let image_rel = attributes.get("image").ok_or("missing image")?;
        let image_path = skin_dir.join(image_rel);
        let (width, height) = image::image_dimensions(&image_path).map_err(|error| {
            format!(
                "Failed to load button '{}': {}",
                image_path.display(),
                error
            )
        })?;

        let name = attributes.get("name").ok_or("missing button name")?;
        let name = match name.as_str() {
            "a" => Pressed::A,
            "b" => Pressed::B,
            "x" => Pressed::X,
            "y" => Pressed::Y,
            "select" => Pressed::Select,
            "start" => Pressed::Start,
            "l" => Pressed::L,
            "r" => Pressed::R,
            "up" => Pressed::Up,
            "down" => Pressed::Down,
            "left" => Pressed::Left,
            "right" => Pressed::Right,
            name => return Err(format!("Unknown button name: {}", name).into()),
        };

        Ok(Self {
            name,
            image_path,
            x,
            y,
            width,
            height,
        })
    }
}
