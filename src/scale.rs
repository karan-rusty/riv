use crate::bitmap::Bitmap;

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
                for p in row[x0 * 4..x1 * 4].chunks_exact(4) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_filter_averages() {
        let img = Bitmap::from_fn(2, 2, |x, y| {
            let v = if (x + y) % 2 == 0 { 0 } else { 255 };
            [v, v, v, 255]
        });
        assert_eq!(downscale(&img, 1, 1).pixel(0, 0), [127, 127, 127, 255]);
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
