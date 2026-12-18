use crate::bitmap::Bitmap;

pub fn decode(data: &[u8]) -> Result<Bitmap, String> {
    if data.len() < 54 || &data[..2] != b"BM" {
        return Err("not a bmp".into());
    }
    let u16_at = |i: usize| u16::from_le_bytes([data[i], data[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
    let offset = u32_at(10) as usize;
    let (width, height) = (u32_at(18) as i32, u32_at(22) as i32);
    let (bpp, compression) = (u16_at(28), u32_at(30));
    if bpp != 24 && bpp != 32 {
        return Err(format!("{bpp} bit bmp not supported"));
    }
    if compression != 0 && compression != 3 {
        return Err(format!("bmp compression {compression} not supported"));
    }
    if width <= 0 || height == 0 {
        return Err(format!("bad bmp size {width}x{height}"));
    }
    let (w, h) = (width as usize, height.unsigned_abs() as usize);
    let bytes = bpp as usize / 8;
    let stride = (w * bytes).div_ceil(4) * 4;
    let pixels = data
        .get(offset..offset + stride * h)
        .ok_or("bmp pixel data is cut short")?;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let row = if height > 0 { h - 1 - y } else { y };
        for p in pixels[row * stride..][..w * bytes].chunks(bytes) {
            let a = if bytes == 4 { p[3] } else { 255 };
            rgba.extend_from_slice(&[p[2], p[1], p[0], a]);
        }
    }
    Ok(Bitmap {
        width: w as u32,
        height: h as u32,
        rgba,
    })
}
