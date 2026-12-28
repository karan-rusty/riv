use crate::bitmap::Bitmap;
use crate::font;

pub const BACKGROUND: u32 = 0x00202020;
const BAR_H: u32 = 28;

pub struct Bar {
    pub desc: String,
    pub pos: String,
    pub caption: Option<String>,
}

impl Bar {
    pub fn height(&self) -> u32 {
        if self.caption.is_some() {
            BAR_H + 20
        } else {
            BAR_H
        }
    }
}

pub fn bar(buf: &mut [u32], w: u32, h: u32, bar: &Bar) {
    let pos_x = w as i32 - font::width(&bar.pos) - 8;
    font::draw(
        buf,
        w,
        h,
        8,
        h as i32 - 22,
        &font::fit(&bar.desc, pos_x - 24),
    );
    font::draw(buf, w, h, pos_x, h as i32 - 22, &bar.pos);
    if let Some(c) = &bar.caption {
        font::draw(buf, w, h, 8, h as i32 - 42, &font::fit(c, w as i32 - 16));
    }
}

pub fn image(buf: &mut [u32], w: u32, img: &Bitmap, ox: u32, oy: u32) {
    let iw = img.width as usize;
    if iw == 0 {
        return;
    }
    for (y, row) in img.rgba.chunks_exact(iw * 4).enumerate() {
        let out = &mut buf[(oy as usize + y) * w as usize + ox as usize..][..iw];
        for (x, (px, o)) in row
            .as_chunks::<4>()
            .0
            .iter()
            .zip(out.iter_mut())
            .enumerate()
        {
            let (mut r, mut g, mut b, a) = (px[0] as u32, px[1] as u32, px[2] as u32, px[3] as u32);
            if a != 255 {
                let bg = if (x / 8 + y / 8) % 2 == 0 { 0x99 } else { 0x66 };
                r = (r * a + bg * (255 - a)) / 255;
                g = (g * a + bg * (255 - a)) / 255;
                b = (b * a + bg * (255 - a)) / 255;
            }
            *o = (r << 16) | (g << 8) | b;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opaque_copies_transparent_blends() {
        let img = Bitmap {
            width: 2,
            height: 1,
            rgba: vec![10, 20, 30, 255, 255, 255, 255, 0],
        };
        let mut buf = vec![0u32; 4 * 2];
        image(&mut buf, 4, &img, 1, 1);
        assert_eq!(buf[5], 0x000a141e);
        assert_eq!(buf[6], 0x00999999);
        assert_eq!(buf[..4], [0; 4]);
        image(&mut buf, 4, &Bitmap::new(0, 0), 0, 0);
    }
}
