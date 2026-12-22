use quick_xml::events::BytesStart;
use std::{error::Error, path::PathBuf};

use crate::skins::parse_attributes;

#[derive(Debug, Clone)]
pub struct Background {
    pub name: String,
    pub image_path: PathBuf,
    pub width: u32,
    pub height: u32,
}

impl Background {
    pub fn new(t: BytesStart, skin_dir: &std::path::Path) -> Result<Self, Box<dyn Error>> {
        let attributes = parse_attributes(t)?;
        let image_rel = attributes.get("image").ok_or("missing background image")?;
        let image_path = skin_dir.join(image_rel);
        let (width, height) = image::image_dimensions(&image_path).map_err(|error| {
            format!(
                "Failed to load background '{}': {}",
                image_path.display(),
                error
            )
        })?;

        Ok(Self {
            name: attributes
                .get("name")
                .ok_or("missing background name")?
                .to_lowercase(),
            image_path,
            width,
            height,
        })
    }
}
