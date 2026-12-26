use crate::font_data::GLYPHS;

pub const W: i32 = 8;
pub const H: i32 = 16;

fn glyph(c: char) -> u128 {
    let i = match c {
        ' '..='~' => c as usize - ' ' as usize,
        '·' => 95,
        'x' => 96,
        '…' => 97,
        _ => '?' as usize - ' ' as usize,
    };
    GLYPHS[i]
}

pub fn width(text: &str) -> i32 {
    text.chars().count() as i32 * W
}

pub fn draw(buf: &mut [u32], w: u32, h: u32, x: i32, y: i32, text: &str) {
    for (i, c) in text.chars().enumerate() {
        let g = glyph(c);
        for row in 0..H {
            let bits = (g >> ((H - 1 - row) * 8)) as u8;
            for col in 0..W {
                let (px, py) = (x + i as i32 * W + col, y + row);
                if bits & (0x80 >> col) != 0 && px >= 0 && py >= 0 && px < w as i32 && py < h as i32
                {
                    buf[(py as u32 * w + px as u32) as usize] = 0x00ffffff;
                }
            }
        }
    }
}

pub fn fit(text: &str, max_w: i32) -> String {
    if width(text) <= max_w {
        return text.to_string();
    }
    let keep = (max_w / W - 1).max(0) as usize;
    text.chars().take(keep).chain(['…']).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_cuts_with_an_ellipsis() {
        assert_eq!(fit("rose.png", 80), "rose.png");
        assert_eq!(fit("a_long_file_name.png", 48), "a_lon…");
        assert_eq!(width(&fit("a_long_file_name.png", 48)), 48);
    }

    #[test]
    fn draws_inside_the_buffer_only() {
        let mut buf = vec![0u32; 20 * 10];
        draw(&mut buf, 20, 10, 12, -4, "AB");
        assert!(buf.iter().any(|&p| p == 0x00ffffff));
    }
}
