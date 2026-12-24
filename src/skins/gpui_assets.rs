use gpui::RenderImage;
use image::Frame;
use std::{error::Error, path::Path, sync::Arc};

/// Decodes a skin image once, up front, so a button is drawable on its first press.
pub fn load_gpui_image(
    path: &Path,
    expected_dimensions: (u32, u32),
) -> Result<Arc<RenderImage>, Box<dyn Error>> {
    let bytes = std::fs::read(path)
        .map_err(|error| format!("Failed to read image '{}': {}", path.display(), error))?;
    let mut pixels = image::load_from_memory(&bytes)
        .map_err(|error| format!("Failed to decode image '{}': {}", path.display(), error))?
        .into_rgba8();
    let (width, height) = pixels.dimensions();
    if (width, height) != expected_dimensions {
        return Err(format!(
            "Image dimensions changed while loading '{}': expected {}x{}, found {}x{}",
            path.display(),
            expected_dimensions.0,
            expected_dimensions.1,
            width,
            height
        )
        .into());
    }
    // GPUI expects BGRA.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Ok(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

#[cfg(test)]
mod tests {
    use super::load_gpui_image;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "snitch-gpui-assets-{}-{}-{}",
            name,
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn loads_png_and_preserves_native_dimensions() {
        let dir = temp_dir("valid");
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("button.png");
        image::RgbaImage::from_pixel(7, 5, image::Rgba([1, 2, 3, 4]))
            .save(&path)
            .unwrap();

        let image = load_gpui_image(&path, (7, 5)).unwrap();
        assert_eq!(image.size(0).width.0, 7);
        assert_eq!(image.size(0).height.0, 5);
        assert_eq!(image.as_bytes(0).unwrap()[..4], [3, 2, 1, 4]);

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reports_missing_invalid_and_dimension_mismatch_errors() {
        let dir = temp_dir("errors");
        std::fs::create_dir(&dir).unwrap();

        let missing = dir.join("missing.png");
        assert!(load_gpui_image(&missing, (1, 1))
            .unwrap_err()
            .to_string()
            .contains("Failed to read image"));

        let invalid = dir.join("invalid.png");
        std::fs::write(&invalid, b"not an image").unwrap();
        assert!(load_gpui_image(&invalid, (1, 1))
            .unwrap_err()
            .to_string()
            .contains("Failed to decode image"));

        let mismatch = dir.join("mismatch.png");
        image::RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 4]))
            .save(&mismatch)
            .unwrap();
        let error = load_gpui_image(&mismatch, (9, 9)).unwrap_err().to_string();
        assert!(error.contains("expected 9x9"));
        assert!(error.contains("found 3x2"));

        std::fs::remove_dir_all(dir).unwrap();
    }
}
