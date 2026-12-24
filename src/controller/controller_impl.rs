use serde::{Deserialize, Serialize};
use std::error::Error;
use std::path::PathBuf;
use std::{collections::HashMap, fs};

use crate::controller::controller_addresses::ControllerAddresses;

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct ControllerConfig {
    pub input_config_path: PathBuf,
    pub layout: String,
}

#[derive(Deserialize, Debug, Clone)]
pub struct ControllerLayouts {
    pub layouts: HashMap<String, ControllerAddresses>,
}

#[derive(Deserialize, Debug)]
pub struct ControllerData {
    pub layout_name: String,
    pub available_addresses: ControllerLayouts,
    pub available_layouts: Vec<String>,
    pub current_addresses: ControllerAddresses,
    pub current_layout_index: usize,
}

impl ControllerData {
    pub fn new(config: &ControllerConfig) -> Result<Self, Box<dyn Error>> {
        let config_data = fs::read_to_string(&config.input_config_path).map_err(|e| {
            format!(
                "Failed to read input addresses file at '{}': {}",
                config.input_config_path.display(),
                e
            )
        })?;

        let mut available_addresses: ControllerLayouts = serde_json::from_str(&config_data)?;

        let current_addresses =
            *available_addresses
                .layouts
                .get(&config.layout)
                .ok_or_else(|| {
                    format!(
                        "Layout '{}' not found in '{}'",
                        config.layout,
                        config.input_config_path.display()
                    )
                })?;
        if !current_addresses.is_readable() {
            return Err(format!(
                "Layout '{}': address_low and address_high must be 1 to 254 bytes apart",
                config.layout
            )
            .into());
        }
        available_addresses.layouts.retain(|name, addresses| {
            let readable = addresses.is_readable();
            if !readable {
                log::warn!(
                    "Skipping layout '{}': address_low and address_high must be 1 to 254 bytes apart",
                    name
                );
            }
            readable
        });

        let mut available_layouts: Vec<String> =
            available_addresses.layouts.keys().cloned().collect();
        available_layouts.sort();

        let current_layout_index = available_layouts
            .iter()
            .position(|n| n == &config.layout)
            .ok_or("Layout index not found")?;

        Ok(ControllerData {
            layout_name: config.layout.clone(),
            available_addresses,
            available_layouts,
            current_layout_index,
            current_addresses,
        })
    }

    pub fn get_next_layout(&mut self) {
        // add one and modulo to loop on the list
        self.current_layout_index = (self.current_layout_index + 1) % self.available_layouts.len();
        self.layout_name = self.available_layouts[self.current_layout_index].clone();
        self.current_addresses = self.available_addresses.layouts[&self.layout_name];
    }

    pub fn get_prev_layout(&mut self) {
        // add one and modulo to loop on the list
        let len = self.available_layouts.len();
        self.current_layout_index = (self.current_layout_index + len - 1) % len;
        self.layout_name = self.available_layouts[self.current_layout_index].clone();
        self.current_addresses = self.available_addresses.layouts[&self.layout_name];
    }
}
