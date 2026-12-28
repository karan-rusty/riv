use crate::bitmap::Bitmap;
use crate::{bmp, jpeg, png, ppm};

pub struct Loaded {
    pub img: Bitmap,
    pub format: &'static str,
    pub error: Option<String>,
}

pub fn load(path: &str) -> Loaded {
    match decode(path) {
        Ok((img, format)) => Loaded {
            img,
            format,
            error: None,
        },
        Err(e) => Loaded {
            img: Bitmap::new(0, 0),
            format: "",
            error: Some(e),
        },
    }
}

fn decode(path: &str) -> Result<(Bitmap, &'static str), String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let (bitmap, format) = match data.get(..2) {
        Some(b"BM") => (bmp::decode(&data)?, "BMP"),
        Some(b"P3") | Some(b"P6") => (ppm::decode(&data)?, "PPM"),
        Some(b"\x89P") => (png::decode(&data)?, "PNG"),
        Some([0xff, 0xd8]) => (jpeg::decode(&data)?, "JPEG"),
        _ => return Err("not an image format i know".into()),
    };
    Ok((bitmap, format))
}
