use crate::configuration::SkinConfig;
use crate::controller::pressed::Pressed;
use crate::skins::background::Background;
use crate::skins::button::Button;
use crate::skins::{buttons_map_to_array, get_wanted_background, load_file};
use crate::skins::{parse_attributes, ButtonsMap};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use std::error::Error;

type LayoutResult = Result<(Vec<Background>, BTreeMap<Pressed, Button>), Box<dyn Error>>;

const SKIN_FILE_NAME: &str = "skin.xml";

#[derive(Clone)]
pub struct SkinData {
    pub current_skin: Skin,
    pub available_skins: Vec<String>,
}

impl SkinData {
    pub fn new(config: &SkinConfig) -> Result<SkinData, Box<dyn Error>> {
        Ok(SkinData {
            current_skin: Skin::new(config)?,
            available_skins: SkinData::get_available_skins(&config.skins_path)?,
        })
    }

    pub fn get_available_skins(path: &PathBuf) -> Result<Vec<String>, Box<dyn Error>> {
        let mut skins: Vec<String> = Vec::new();
        let entries = std::fs::read_dir(path).map_err(|e| {
            format!(
                "Failed to open skins directory at '{}': {}",
                path.display(),
                e
            )
        })?;
        for entry in entries {
            let entry = entry?;
            if entry.path().is_dir() {
                let file_to_check = entry.path().join(SKIN_FILE_NAME);
                if SkinData::validate_skin_file(&file_to_check).is_ok() {
                    skins.push(entry.file_name().to_string_lossy().to_string());
                }
            }
        }
        skins.sort();
        Ok(skins)
    }

    fn validate_skin_file(file_path: &Path) -> Result<String, Box<dyn Error>> {
        let file = load_file(file_path)?;
        let mut reader = Reader::from_str(&file);
        loop {
            match reader.read_event() {
                Ok(Event::Start(t)) => {
                    if t.name().as_ref() == "skin" {
                        let attributes = parse_attributes(t)?;
                        if attributes.get("type").is_some_and(|kind| kind == "snes") {
                            let name = attributes.get("name").ok_or("missing skin name")?;
                            return Ok(name.to_lowercase());
                        }
                    }
                }
                Ok(Event::Eof) => break,
                Err(_) => break,
                _ => {}
            }
        }
        Err("Invalid file".into())
    }

    fn get_current_skin_index(&mut self, skin_name: &String) -> Result<usize, Box<dyn Error>> {
        let index = match self.available_skins.iter().position(|x| x == skin_name) {
            Some(i) => i,
            None => return Err("Error getting skin index".into()),
        };

        Ok(index)
    }

    pub fn get_previous_skin<T>(
        &mut self,
        skin_config: &mut SkinConfig,
        load: impl FnMut(&Skin) -> Result<T, Box<dyn Error>>,
    ) -> Result<T, Box<dyn Error>> {
        let step = self.available_skins.len().saturating_sub(1);
        self.cycle_skin(skin_config, step, load)
    }

    pub fn get_next_skin<T>(
        &mut self,
        skin_config: &mut SkinConfig,
        load: impl FnMut(&Skin) -> Result<T, Box<dyn Error>>,
    ) -> Result<T, Box<dyn Error>> {
        self.cycle_skin(skin_config, 1, load)
    }

    /// Selects the next skin in the direction of `step` that can be parsed and loaded.
    fn cycle_skin<T>(
        &mut self,
        skin_config: &mut SkinConfig,
        step: usize,
        mut load: impl FnMut(&Skin) -> Result<T, Box<dyn Error>>,
    ) -> Result<T, Box<dyn Error>> {
        let mut index = self.get_current_skin_index(&skin_config.skin_name)?;
        let count = self.available_skins.len();
        let mut last_error = String::from("No other skin available");

        // Try every other skin once; a lone skin reloads itself.
        for _ in 0..count.saturating_sub(1).max(1) {
            index = (index + step) % count;
            let mut candidate = skin_config.clone();
            candidate.skin_name = self.available_skins[index].clone();
            candidate.skin_background = None;

            match Skin::new(&candidate).and_then(|skin| Ok((load(&skin)?, skin))) {
                Ok((loaded, skin)) => {
                    candidate.skin_background = Some(skin.background.name.to_owned());
                    *skin_config = candidate;
                    self.current_skin = skin;
                    return Ok(loaded);
                }
                Err(error) => {
                    last_error = format!("{}: {}", candidate.skin_name, error);
                    log::warn!("Skipping skin {}", last_error);
                }
            }
        }
        Err(last_error.into())
    }
}

#[derive(Clone)]
pub struct Skin {
    pub background: Background,
    pub buttons: Box<ButtonsMap>,
    pub available_backgrounds: Vec<String>,
}

impl Skin {
    pub fn new(config: &SkinConfig) -> Result<Skin, Box<dyn Error>> {
        let skin_dir = config.skins_path.join(&config.skin_name);
        let file_path = skin_dir.join(SKIN_FILE_NAME);
        let mut available_backgrounds: Vec<String> = Vec::new();
        let (backgrounds, buttons) = Skin::get_layout(file_path, &skin_dir)?;
        for background in &backgrounds {
            available_backgrounds.push(background.name.clone());
        }
        let first_background = available_backgrounds
            .first()
            .ok_or_else(|| format!("Skin '{}' has no background", config.skin_name))?;
        let background_name = config.skin_background.as_ref().unwrap_or(first_background);
        let background = get_wanted_background(backgrounds, &background_name.to_lowercase())
            .ok_or_else(|| {
                format!(
                    "Background '{}' not found in skin '{}' (available: {})",
                    background_name,
                    config.skin_name,
                    available_backgrounds.join(", ")
                )
            })?;
        Ok(Self {
            background,
            buttons: buttons_map_to_array(buttons)?,
            available_backgrounds,
        })
    }

    pub fn get_next_background(&mut self) -> Result<String, Box<dyn Error>> {
        // find the current background index
        let index = match self
            .available_backgrounds
            .iter()
            .position(|x| x == &self.background.name)
        {
            Some(i) => i,
            None => return Err("could not find background".into()),
        };
        // set the new background name
        let new_name =
            self.available_backgrounds[(index + 1) % self.available_backgrounds.len()].clone();
        Ok(new_name)
    }

    fn get_layout(file_path: PathBuf, skin_dir: &Path) -> LayoutResult {
        let file = load_file(&file_path).map_err(|error| {
            format!(
                "Failed to read skin file '{}': {}",
                file_path.display(),
                error
            )
        })?;
        let mut reader = Reader::from_str(&file);
        let mut _metadata: HashMap<String, String> = HashMap::new();
        let mut backgrounds: Vec<Background> = Vec::new();
        let mut buttons: BTreeMap<Pressed, Button> = BTreeMap::new();

        loop {
            match reader.read_event() {
                // RetroSpy elements may be written <button /> or <button></button>.
                Ok(Event::Empty(t) | Event::Start(t)) => match t.name().as_ref() {
                    "background" => {
                        let bg = Background::new(t, skin_dir)?;
                        backgrounds.push(bg);
                    }
                    "button" => {
                        let bt = Button::new(t, skin_dir)?;
                        buttons.insert(bt.name, bt);
                    }
                    _ => {}
                },
                Err(e) => {
                    return Err(format!(
                        "Error parsing skin at position {}: {}",
                        reader.buffer_position(),
                        e
                    )
                    .into())
                }
                Ok(Event::Eof) => break,
                _ => (),
            }
        }
        Ok((backgrounds, buttons))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_skins() -> (PathBuf, SkinConfig) {
        let root = std::env::temp_dir().join(format!(
            "snitch-skin-cycling-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        for skin_name in ["valid1", "valid2"] {
            let skin_dir = root.join(skin_name);
            std::fs::create_dir_all(&skin_dir).unwrap();
            image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 255, 255, 255]))
                .save(skin_dir.join("background.png"))
                .unwrap();
            image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 255, 255, 255]))
                .save(skin_dir.join("button.png"))
                .unwrap();

            let background_count = if skin_name == "valid1" { 2 } else { 1 };
            let mut xml =
                String::from("<?xml version=\"1.0\"?><skin name=\"test\" type=\"snes\">\n");
            for index in 0..background_count {
                xml.push_str(&format!(
                    "<background name=\"background{}\" image=\"background.png\" />\n",
                    index
                ));
            }
            for (name, index) in [
                ("r", 0),
                ("l", 1),
                ("x", 2),
                ("a", 3),
                ("right", 4),
                ("left", 5),
                ("down", 6),
                ("up", 7),
                ("start", 8),
                ("select", 9),
                ("y", 10),
                ("b", 11),
            ] {
                xml.push_str(&format!(
                    "<button name=\"{}\" image=\"button.png\" x=\"{}\" y=\"{}\" />\n",
                    name, index, index
                ));
            }
            xml.push_str("</skin>");
            std::fs::write(skin_dir.join("skin.xml"), xml).unwrap();
        }

        let config = SkinConfig {
            skins_path: root.clone(),
            skin_name: "valid1".to_string(),
            skin_background: None,
        };
        (root, config)
    }

    #[test]
    fn skin_and_background_cycling_wrap_and_preserve_selections() {
        let (root, mut config) = temp_skins();
        let mut skin_data = SkinData::new(&config).unwrap();
        assert_eq!(skin_data.current_skin.background.name, "background0");

        assert_eq!(
            skin_data.current_skin.get_next_background().unwrap(),
            "background1"
        );
        config.skin_background = Some(skin_data.current_skin.get_next_background().unwrap());
        skin_data = SkinData::new(&config).unwrap();
        assert_eq!(skin_data.current_skin.background.name, "background1");

        skin_data.get_next_skin(&mut config, |_| Ok(())).unwrap();
        assert_eq!(config.skin_name, "valid2");
        assert_eq!(config.skin_background.as_deref(), Some("background0"));

        skin_data
            .get_previous_skin(&mut config, |_| Ok(()))
            .unwrap();
        assert_eq!(config.skin_name, "valid1");
        assert_eq!(config.skin_background.as_deref(), Some("background0"));

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn expanded_elements_are_parsed_like_self_closing_ones() {
        let (root, config) = temp_skins();
        let path = root.join("valid1").join(SKIN_FILE_NAME);
        let xml = std::fs::read_to_string(&path)
            .unwrap()
            .replace("background.png\" />", "background.png\"></background>")
            .replace("\" />", "\"></button>");
        assert!(!xml.contains("/>"));
        std::fs::write(&path, xml).unwrap();

        let skin = Skin::new(&config).unwrap();
        assert_eq!(skin.available_backgrounds, ["background0", "background1"]);

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn malformed_skin_files_return_errors_and_are_skipped_when_cycling() {
        let (root, mut config) = temp_skins();
        for (name, xml) in [
            ("untyped", "<skin name=\"untyped\"></skin>"),
            ("unnamed", "<skin type=\"snes\"></skin>"),
            ("valid1a", "<skin name=\"empty\" type=\"snes\"></skin>"),
        ] {
            std::fs::create_dir(root.join(name)).unwrap();
            std::fs::write(root.join(name).join(SKIN_FILE_NAME), xml).unwrap();
        }
        let mut skin_data = SkinData::new(&config).unwrap();
        assert_eq!(skin_data.available_skins, ["valid1", "valid1a", "valid2"]);

        skin_data.get_next_skin(&mut config, |_| Ok(())).unwrap();
        assert_eq!(config.skin_name, "valid2");
        skin_data
            .get_previous_skin(&mut config, |_| Ok(()))
            .unwrap();
        assert_eq!(config.skin_name, "valid1");

        let error = skin_data
            .get_next_skin(&mut config, |_| Err::<(), _>("bad image".into()))
            .unwrap_err();
        assert!(error.to_string().contains("bad image"));
        assert_eq!(config.skin_name, "valid1");
        assert_eq!(skin_data.current_skin.background.name, "background0");

        config.skin_name = "valid1a".to_string();
        let error = Skin::new(&config).err().unwrap().to_string();
        assert!(error.contains("has no background"));

        std::fs::remove_dir_all(root).unwrap();
    }
}
