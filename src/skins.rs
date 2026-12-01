mod background;
mod button;
mod button_map;
pub mod skin;

use quick_xml::events::BytesStart;

use crate::skins::background::Background;
use crate::skins::button::Button;
use crate::skins::button_map::ButtonsMap;

use std::{
    collections::{BTreeMap, HashMap},
    convert::TryInto,
    error::Error,
    fs,
    io::{self, Read},
    path::Path,
};

use crate::controller::pressed::Pressed;

type AttributeResult = Result<HashMap<String, String>, Box<dyn Error>>;

fn load_file(path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let mut file = fs::File::open(path)?;
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    Ok(text)
}

fn get_wanted_background(
    backgrounds_vec: Vec<Background>,
    background_name: &String,
) -> Option<Background> {
    backgrounds_vec
        .into_iter()
        .find(|background| background.name.eq(background_name))
}

fn parse_attributes(t: BytesStart) -> AttributeResult {
    let mut attributes_map = HashMap::new();
    for attr in t.attributes().with_checks(false) {
        let attr = attr.map_err(Box::<dyn Error>::from)?;
        let key_bytes = attr.key.local_name().into_inner();
        let key = key_bytes.to_string();
        let value = attr
            .normalized_value(quick_xml::XmlVersion::default())?
            .into_owned();
        attributes_map.insert(key, value);
    }
    Ok(attributes_map)
}
/// Generic helper that builds a fixed-size array of items for the expected `Pressed` ordering.
/// This allows testing the mapping logic using simple types (e.g. integers) without constructing
/// heavy `Button` values.
fn buttons_map_to_array_generic<T>(
    buttons_map: BTreeMap<Pressed, T>,
) -> Result<[T; 12], Box<dyn Error>> {
    // The expected ordering (index -> Pressed) used by `ButtonsMap::index` implementation.
    const ORDER: [Pressed; 12] = [
        Pressed::R,
        Pressed::L,
        Pressed::X,
        Pressed::A,
        Pressed::Right,
        Pressed::Left,
        Pressed::Down,
        Pressed::Up,
        Pressed::Start,
        Pressed::Select,
        Pressed::Y,
        Pressed::B,
    ];

    // Collect items in ORDER, producing an io::Error if any are missing.
    // Use a simple loop instead of try_fold to avoid type-inference ambiguity and keep the logic explicit.
    let mut map = buttons_map;
    let mut vec: Vec<T> = Vec::with_capacity(12);
    for key in &ORDER {
        if let Some(item) = map.remove(key) {
            vec.push(item);
        } else {
            return Err(Box::new(io::Error::other(format!(
                "Missing button: {:?}",
                key
            ))));
        }
    }

    // Convert Vec<T> -> [T; 12], returning a descriptive error if the length doesn't match.
    let arr: [T; 12] = vec.try_into().map_err(|v: Vec<T>| -> Box<dyn Error> {
        Box::from(format!("Expected 12 items, got {}", v.len()))
    })?;

    Ok(arr)
}

/// Produces an owned, boxed `ButtonsMap` from a `BTreeMap<Pressed, Button>`. Delegates to the
/// generic builder above.
fn buttons_map_to_array(
    buttons_map: BTreeMap<Pressed, Button>,
) -> Result<Box<ButtonsMap>, Box<dyn Error>> {
    let arr = buttons_map_to_array_generic(buttons_map)?;
    Ok(Box::new(ButtonsMap(arr)))
}

#[cfg(test)]
mod tests {
    use crate::skins::skin::SkinData;

    use super::*;
    use std::{collections::BTreeMap, path::PathBuf};

    #[test]
    fn buttons_map_to_array_missing_returns_err() {
        let map: BTreeMap<Pressed, i32> = BTreeMap::new();
        let res = buttons_map_to_array_generic(map);
        assert!(res.is_err(), "Expected error when buttons are missing");
    }

    #[test]
    fn buttons_map_to_array_complete_succeeds_and_preserves_order() {
        let mut map: BTreeMap<Pressed, i32> = BTreeMap::new();

        // Insert values in arbitrary order; the function should reorder them into the expected array order.
        map.insert(Pressed::A, 3);
        map.insert(Pressed::B, 11);
        map.insert(Pressed::X, 2);
        map.insert(Pressed::Y, 10);
        map.insert(Pressed::L, 1);
        map.insert(Pressed::R, 0);
        map.insert(Pressed::Left, 5);
        map.insert(Pressed::Right, 4);
        map.insert(Pressed::Up, 7);
        map.insert(Pressed::Down, 6);
        map.insert(Pressed::Start, 8);
        map.insert(Pressed::Select, 9);

        let arr = buttons_map_to_array_generic(map).expect("should succeed with full map");

        // Verify the array matches the expected ORDER mapping (index -> value)
        for (idx, &val) in arr.iter().enumerate() {
            assert_eq!(
                val as usize, idx,
                "array value at index {} should be {}",
                idx, idx
            );
        }
    }

    #[test]
    fn skin_file_validation() {
        let test_path = PathBuf::from("test_files/skins/");
        let valid_skins = SkinData::get_available_skins(&test_path)
            .expect("should return a vector of valid skin names");
        let expected_skins = ["valid1".to_string(), "valid2".to_string()].to_vec();
        assert_eq!(valid_skins, expected_skins);
    }
}
