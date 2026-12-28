use crate::bitmap::Bitmap;

pub struct Component {
    pub id: u8,
    pub h: usize,
    pub v: usize,
    pub quant: usize,
}

pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub components: Vec<Component>,
}

fn be16(b: &[u8]) -> usize {
    (b[0] as usize) << 8 | b[1] as usize
}

pub type segment<'a> = (u8, &'a [u8]);

pub fn segments(data: &[u8]) -> Result<(Vec<segment<'_>>, usize), String> {
    if !data.starts_with(&[0xff, 0xd8]) {
        return Err("not a jpeg".into());
    }
    let mut pos = 2;
    let mut out = Vec::new();
    loop {
        let head = data
            .get(pos..pos + 4)
            .ok_or("jpeg ends before the image data")?;
        if head[0] != 0xff {
            return Err(format!("expected a jpeg marker at byte {pos}"));
        }
        let len = be16(&head[2..]);
        let body = data
            .get(pos + 4..pos + 2 + len)
            .ok_or("jpeg segment is cut short")?;
        out.push((head[1], body));
        pos += 2 + len;
        if head[1] == 0xda {
            return Ok((out, pos));
        }
    }
}

pub fn frame(body: &[u8]) -> Result<Frame, String> {
    if body.len() < 6 || body[0] != 8 {
        return Err("only 8 bit jpegs are supported".into());
    }
    let (height, width, n) = (be16(&body[1..]), be16(&body[3..]), body[5] as usize);
    let mut components = Vec::new();
    for c in body
        .get(6..6 + n * 3)
        .ok_or("jpeg frame header is cut short")?
        .chunks(3)
    {
        let (h, v) = ((c[1] >> 4) as usize, (c[1] & 15) as usize);
        if !(1..=4).contains(&h) || !(1..=4).contains(&v) || c[2] > 3 {
            return Err("bad jpeg component".into());
        }
        components.push(Component {
            id: c[0],
            h,
            v,
            quant: c[2] as usize,
        });
    }
    if width == 0 || height == 0 || (n != 1 && n != 3) {
        return Err(format!(
            "unsupported jpeg: {width}x{height} with {n} components"
        ));
    }
    Ok(Frame {
        width,
        height,
        components,
    })
}

pub fn quant_tables(body: &[u8], tables: &mut [[u16; 64]; 4]) -> Result<(), String> {
    let mut pos = 0;
    while pos < body.len() {
        let (precision, id) = (body[pos] >> 4, (body[pos] & 15) as usize);
        let size = if precision == 0 { 64 } else { 128 };
        let values = body
            .get(pos + 1..pos + 1 + size)
            .ok_or("jpeg quant table is cut short")?;
        let table = tables.get_mut(id).ok_or("bad jpeg quant table id")?;
        for (i, t) in table.iter_mut().enumerate() {
            *t = if precision == 0 {
                values[i] as u16
            } else {
                be16(&values[i * 2..]) as u16
            };
        }
        pos += 1 + size;
    }
    Ok(())
}

#[derive(Clone, Default)]
pub struct Huffman {
    first: [i32; 17],
    count: [i32; 17],
    index: [i32; 17],
    symbols: Vec<u8>,
}

pub fn huffman_tables(
    body: &[u8],
    dc: &mut [Huffman; 4],
    ac: &mut [Huffman; 4],
) -> Result<(), String> {
    let mut pos = 0;
    while pos < body.len() {
        let (class, id) = (body[pos] >> 4, (body[pos] & 15) as usize);
        let counts = body
            .get(pos + 1..pos + 17)
            .ok_or("jpeg huffman table is cut short")?;
        let total: usize = counts.iter().map(|&c| c as usize).sum();
        let symbols = body
            .get(pos + 17..pos + 17 + total)
            .ok_or("jpeg huffman table is cut short")?;
        let mut t = Huffman {
            symbols: symbols.to_vec(),
            ..Default::default()
        };
        let (mut code, mut index) = (0, 0);
        for len in 1..=16 {
            t.first[len] = code;
            t.count[len] = counts[len - 1] as i32;
            code = (code + t.count[len]) << 1;
            index += t.count[len];
        }
        let slot = match class {
            0 => dc.get_mut(id),
            1 => ac.get_mut(id),
            _ => None,
        };
        *slot.ok_or("bad jpeg huffman table id")? = t;
        pos += 17 + total;
    }
    Ok(())
}

pub struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    byte: u8,
    left: u32,
}

impl<'a> Bits<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Bits {
            data,
            pos: 0,
            byte: 0,
            left: 0,
        }
    }
    fn next_byte(&mut self) -> Result<u8, String> {
        let b = *self.data.get(self.pos).ok_or("jpeg data ends early")?;
        if b == 0xff {
            if self.data.get(self.pos + 1) != Some(&0) {
                return Err("hit a jpeg marker in the middle of the image data".into());
            }
            self.pos += 1;
        }
        self.pos += 1;
        Ok(b)
    }

    pub fn bits(&mut self, n: u32) -> Result<u32, String> {
        let mut v = 0;
        for _ in 0..n {
            if self.left == 0 {
                self.byte = self.next_byte()?;
                self.left = 8;
            }
            self.left -= 1;
            v = v << 1 | (self.byte >> self.left) as u32 & 1;
        }
        Ok(v)
    }

    pub fn restart(&mut self) -> Result<(), String> {
        self.left = 0;
        match self.data.get(self.pos..self.pos + 2) {
            Some([0xff, 0xd0..=0xd7]) => self.pos += 2,
            _ => return Err("expected a jpeg restart markter".into()),
        }
        Ok(())
    }

    pub fn decode(&mut self, t: &Huffman) -> Result<u8, String> {
        let mut code = 0;
        for len in 1..=16 {
            code = code << 1 | self.bits(1)? as i32;
            if code - t.first[len] < t.count[len] {
                return Ok(t.symbols[(t.index[len] + code - t.first[len]) as usize]);
            }
        }
        Err("bad jpeg huffman code".into())
    }
}

const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

fn extend(v: u32, size: u32) -> i32 {
    if size > 0 && v < 1 << (size - 1) {
        v as i32 - (1 << size) + 1
    } else {
        v as i32
    }
}

pub fn block(
    bits: &mut Bits,
    dc: &Huffman,
    ac: &Huffman,
    quant: &[u16; 64],
    pred: &mut i32,
) -> Result<[i32; 64], String> {
    let mut coef = [0i32; 64];
    let size = bits.decode(dc)? as u32;
    if size > 11 {
        return Err("bad jpeg dc value".into());
    }
    *pred += extend(bits.bits(size)?, size);
    coef[0] = *pred * quant[0] as i32;
    let mut k = 1;
    while k < 64 {
        let rs = bits.decode(ac)?;
        let (run, size) = ((rs >> 4) as usize, (rs & 15) as u32);
        if size == 0 {
            if run != 15 {
                break;
            }
            k += 16;
            continue;
        }
        k += run;
        if k > 63 {
            return Err("jpeg block has more than 64 values".into());
        }
        coef[ZIGZAG[k]] = extend(bits.bits(size)?, size) * quant[k] as i32;
        k += 1;
    }
    Ok(coef)
}

static COS: std::sync::LazyLock<[[f32; 8]; 8]> = std::sync::LazyLock::new(|| {
    let mut t = [[0.0; 8]; 8];
    for (x, row) in t.iter_mut().enumerate() {
        for (u, c) in row.iter_mut().enumerate() {
            let cu = if u == 0 {
                std::f32::consts::FRAC_1_SQRT_2
            } else {
                1.0
            };
            *c = cu * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos();
        }
    }
    t
});

pub fn idct(coef: &[i32; 64]) -> [u8; 64] {
    let cos = &*COS;
    let mut rows = [0.0f32; 64];
    let mut used = 0;
    for v in 0..8 {
        let r = &coef[v * 8..v * 8 + 8];
        if r.iter().all(|&c| c == 0) {
            continue;
        }
        used = v + 1;
        for x in 0..8 {
            rows[v * 8 + x] = (0..8).map(|u| r[u] as f32 * cos[x][u]).sum();
        }
    }
    let mut out = [0u8; 64];
    for y in 0..8 {
        for x in 0..8 {
            let sum: f32 = (0..used).map(|v| rows[v * 8 + x] * cos[y][v]).sum();
            out[y * 8 + x] = (sum / 4.0 + 128.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

pub fn decode(data: &[u8]) -> Result<Bitmap, String> {
    let (segs, scan_start) = segments(data)?;
    let mut quant = [[0u16; 64]; 4];
    let (mut dc, mut ac) = (<[Huffman; 4]>::default(), <[Huffman; 4]>::default());
    let (mut frm, mut sos, mut restart) = (None, &[][..], 0);
    for &(marker, body) in &segs {
        match marker {
            0xdb => quant_tables(body, &mut quant)?,
            0xc4 => huffman_tables(body, &mut dc, &mut ac)?,
            0xc0 | 0xc1 => frm = Some(frame(body)?),
            0xc2 => return Err("progressive jpeg not supported".into()),
            0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => {
                return Err("unsupported kind of jpeg".into());
            }
            0xda => sos = body,
            0xdd if body.len() >= 2 => restart = be16(body),
            _ => {}
        }
    }
    let f = frm.ok_or("jpeg has no frame header")?;
    let n = f.components.len();
    if sos.first() != Some(&(n as u8)) || sos.len() < 1 + n * 2 {
        return Err("jpegs with more than one scan aren't supported".into());
    }
    let mut tables = vec![(0, 0); n];
    for s in sos[1..1 + n * 2].chunks(2) {
        let ci = f
            .components
            .iter()
            .position(|c| c.id == s[0])
            .ok_or("jpeg scan names as unknown compoenent")?;
        tables[ci] = ((s[1] >> 4).min(3) as usize, (s[1] & 15).min(3) as usize);
    }
    let hmax = f.components.iter().map(|c| c.h).max().unwrap_or(1);
    let vmax = f.components.iter().map(|c| c.v).max().unwrap_or(1);
    let (mcus_x, mcus_y) = (f.width.div_ceil(8 * hmax), f.height.div_ceil(8 * vmax));
    let mut planes: Vec<(Vec<u8>, usize)> = f
        .components
        .iter()
        .map(|c| (vec![0; mcus_x * c.h * 8], mcus_x * c.h * 8))
        .collect();
    let mut bits = Bits::new(&data[scan_start..]);
    let mut preds = vec![0i32; n];
    for my in 0..mcus_y {
        for mx in 0..mcus_x {
            let mcu = my * mcus_x + mx;
            if restart > 0 && mcu > 0 && mcu % restart == 0 {
                bits.restart()?;
                preds.fill(0);
            }
            for (ci, c) in f.components.iter().enumerate() {
                for by in 0..c.v {
                    for bx in 0..c.h {
                        let coef = block(
                            &mut bits,
                            &dc[tables[ci].0],
                            &ac[tables[ci].1],
                            &quant[c.quant],
                            &mut preds[ci],
                        )?;
                        let px = idct(&coef);
                        let (plane, pw) = &mut planes[ci];
                        let (x0, y0) = ((mx * c.h + bx) * 8, (my * c.v + by) * 8);
                        for y in 0..8 {
                            plane[(y0 + y) * *pw + x0..][..8]
                                .copy_from_slice(&px[y * 8..y + 8 + 8]);
                        }
                    }
                }
            }
        }
    }

    let cols: Vec<Vec<usize>> = f
        .components
        .iter()
        .map(|c| (0..f.width).map(|x| x * c.h / hmax).collect())
        .collect();
    let mut rgba = vec![255u8; f.width * f.height * 4];
    for (y, out) in rgba.chunks_exact_mut(f.width * 4).enumerate() {
        let row = |ci: usize| {
            let (plane, pw) = &planes[ci];
            &plane[y * f.components[ci].v / vmax * pw..]
        };
        let luma = row(0);
        if n == 1 {
            for (x, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                px[..3].fill(luma[x]);
            }
            continue;
        }
        let (cb_row, cr_row) = (row(1), row(2));
        for (x, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let l = (luma[x] as i32) << 16;
            let (cb, cr) = (
                cb_row[cols[1][x]] as i32 - 128,
                cr_row[cols[2][x]] as i32 - 128,
            );
            let clamp = |v: i32| ((v + 32768) >> 16).clamp(0, 255) as u8;
            px[0] = clamp(l + 91881 * cr);
            px[1] = clamp(l - 22554 * cb - 46802 * cr);
            px[2] = clamp(l + 116130 * cb);
        }
    }
    Ok(Bitmap {
        width: f.width as u32,
        height: f.height as u32,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(marker: u8, body: &[u8]) -> Vec<u8> {
        let mut s = vec![0xff, marker];
        s.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
        s.extend_from_slice(body);
        s
    }

    fn tiny_gray(w: u8, extra: &[u8], scan: &[u8]) -> Vec<u8> {
        let mut d = vec![0xff, 0xd8];
        d.extend(seg(0xdb, &[[0u8].as_slice(), &[8, 64]].concat()));
        d.extend(seg(0xc0, &[8, 0, 8, 0, w, 1, 1, 0x11, 0]));
        let one_code = |class_id: u8, sym: u8| [&[class_id, 1][..], &[0; 15], &[sym]].concat();
        d.extend(seg(0xc4, &[one_code(0x00, 3), one_code(0x10, 0)].concat()));
        d.extend_from_slice(extra);
        d.extend(seg(0xda, &[1, 1, 0x00, 0, 63, 0]));
        d.extend_from_slice(scan);
        d.extend_from_slice(&[0xff, 0xd9]);
        d
    }

    #[test]
    fn extend_sign() {
        assert_eq!(
            (extend(5, 3), extend(2, 3), extend(0, 1), extend(0, 0)),
            (5, -5, -1, 0)
        );
    }
}
