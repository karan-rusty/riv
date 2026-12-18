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
    if compression == 3
        && (data.len() < 70 || (u32_at(54), u32_at(58), u32_at(62)) != (0xff0000, 0xff00, 0xff))
    {
        return Err("bmp with unusual bitfield masks not supported".into());
    }
    let has_alpha = bpp == 32 && compression == 3 && u32_at(14) >= 56 && u32_at(66) == 0xff000000;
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
            let a = if has_alpha { p[3] } else { 255 };
            rgba.extend_from_slice(&[p[2], p[1], p[0], a]);
        }
    }
    Ok(Bitmap {
        width: w as u32,
        height: h as u32,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bmp24(w: i32, h: i32, pixels: &[u8]) -> Vec<u8> {
        let mut d = b"BM".to_vec();
        d.extend_from_slice(&(54 + pixels.len() as u32).to_le_bytes());
        d.extend_from_slice(&[0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0]);
        d.extend_from_slice(&w.to_le_bytes());
        d.extend_from_slice(&h.to_le_bytes());
        d.extend_from_slice(&[1, 0, 24, 0]);
        d.extend_from_slice(&[0; 24]);
        d.extend_from_slice(pixels);
        d
    }
    #[test]
    fn bottom_up_rows_with_padding() {
        let d = bmp24(1, 2, &[255, 0, 0, 0, 0, 0, 255, 0]);
        let bmp = decode(&d).unwrap();
        assert_eq!(bmp.rgba, vec![255, 0, 0, 255, 0, 0, 255, 255]);
    }
    #[test]
    fn negative_height_is_top_down() {
        let d = bmp24(1, -2, &[255, 0, 0, 0, 0, 0, 255, 0]);
        assert_eq!(
            decode(&d).unwrap().rgba,
            vec![0, 0, 255, 255, 255, 0, 0, 255]
        );
    }
    #[test]
    fn truncated_is_an_error() {
        let d = bmp24(4, 4, &[0; 10]);
        assert!(decode(&d).is_err());
        assert!(decode(b"BM").is_err());
    }
}
