use crate::bitmap::Bitmap;

pub fn fit(iw: u32, ih: u32, w: u32, h: u32) -> (u32, u32) {
    let s = (w as f32 / iw as f32).min(h as f32 / ih as f32);
    ((iw as f32 * s) as u32, (ih as f32 * s) as u32)
}

pub fn resize(img: &Bitmap, dw: u32, dh: u32) -> Bitmap {
    if dw < img.width {
        downscale(img, dw, dh)
    } else {
        upscale(img, dw, dh)
    }
}

pub fn downscale(img: &Bitmap, dw: u32, dh: u32) -> Bitmap {
    let (iw, ih, dw, dh) = (
        img.width as usize,
        img.height as usize,
        dw as usize,
        dh as usize,
    );
    let mut rgba = Vec::with_capacity(dw * dh * 4);
    for y in 0..dh {
        let (y0, y1) = span(y, ih, dh);
        let rows = &img.rgba[y0 * iw * 4..y1 * iw * 4];
        for x in 0..dw {
            let (x0, x1) = span(x, iw, dw);
            let mut sum = [0u32; 4];
            for row in rows.chunks_exact(iw * 4) {
                for p in row[x0 * 4..x1 * 4].as_chunks::<4>().0 {
                    (0..4).for_each(|c| sum[c] += p[c] as u32);
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            rgba.extend(sum.map(|s| (s / n) as u8));
        }
    }
    Bitmap {
        width: dw as u32,
        height: dh as u32,
        rgba,
    }
}

fn span(i: usize, src: usize, n: usize) -> (usize, usize) {
    let start = i * src / n;
    (start, ((i + 1) * src / n).max(start + 1))
}

pub fn upscale(img: &Bitmap, dw: u32, dh: u32) -> Bitmap {
    let (iw, ih) = (img.width, img.height);
    if dw >= iw * 4 {
        return nearest(img, dw, dh);
    }
    let mut out = Bitmap::new(dw, dh);
    for y in 0..dh {
        let fy = ((y as f32 + 0.5) * ih as f32 / dh as f32 - 0.5).max(0.0);
        let (y0, ty) = ((fy as u32).min(ih - 1), fy.fract());
        let y1 = (y0 + 1).min(ih - 1);
        for x in 0..dw {
            let fx = ((x as f32 + 0.5) * iw as f32 / dw as f32 - 0.5).max(0.0);
            let (x0, tx) = ((fx as u32).min(iw - 1), fx.fract());
            let x1 = (x0 + 1).min(iw - 1);
            let (a, b) = (img.pixel(x0, y0), img.pixel(x1, y0));
            let (c, d) = (img.pixel(x0, y1), img.pixel(x1, y1));
            let mut px = [0u8; 4];
            for i in 0..4 {
                let top = a[i] as f32 * (1.0 - tx) + b[i] as f32 * tx;
                let bot = c[i] as f32 * (1.0 - tx) + d[i] as f32 * tx;
                px[i] = (top * (1.0 - ty) + bot * ty).round() as u8;
            }
            out.set_pixel(x, y, px);
        }
    }
    out
}

fn nearest(img: &Bitmap, dw: u32, dh: u32) -> Bitmap {
    let (iw, ih) = (img.width, img.height);
    Bitmap::from_fn(dw, dh, |x, y| img.pixel(x * iw / dw, y * ih / dh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_keeps_the_aspect_ratio() {
        assert_eq!(fit(400, 200, 100, 100), (100, 50));
        assert_eq!(fit(100, 400, 300, 200), (50, 200));
        assert_eq!(fit(0, 0, 300, 200), (0, 0));
    }

    #[test]
    fn box_filter_averages() {
        let img = Bitmap::from_fn(2, 2, |x, y| {
            let v = if (x + y) % 2 == 0 { 0 } else { 255 };
            [v, v, v, 255]
        });
        assert_eq!(downscale(&img, 1, 1).pixel(0, 0), [127, 127, 127, 255]);
    }

    #[test]
    fn bilinear_keeps_corners_and_blends_middle() {
        let img = Bitmap::from_fn(2, 1, |x, _| [x as u8 * 200, 0, 0, 255]);
        let big = upscale(&img, 6, 3);
        assert_eq!(big.pixel(0, 0)[0], 0);
        assert_eq!(big.pixel(5, 0)[0], 200);
        assert!(big.pixel(2, 1)[0] > 0 && big.pixel(2, 1)[0] < 200);
    }

    #[test]
    fn big_zoom_is_nearest() {
        let img = Bitmap::from_fn(2, 1, |x, _| [x as u8 * 200, 0, 0, 255]);
        let big = upscale(&img, 8, 4);
        assert_eq!(big.pixel(3, 0)[0], 0);
        assert_eq!(big.pixel(3, 0)[0], 0);
        assert_eq!(big.pixel(4, 0)[0], 200);
    }

    #[test]
    fn bench_downscale() {
        let img = Bitmap::from_fn(4000, 3000, |x, y| [x as u8, y as u8, 0, 255]);
        let t = std::time::Instant::now();
        let small = downscale(&img, 944, 708);
        eprintln!(
            "downscale 4000x3000 -> 944x708: {:?} ({})",
            t.elapsed(),
            small.rgba.len()
        );
    }
}
