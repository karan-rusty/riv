use crate::bitmap::Bitmap;

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];

pub struct Header {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    pub color_type: u8,
    pub interlace: u8,
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

pub fn chunks(data: &[u8]) -> Result<Vec<(&[u8], &[u8])>, String> {
    if !data.starts_with(&SIGNATURE) {
        return Err("not a png".into());
    }
    let mut pos = SIGNATURE.len();
    let mut out = Vec::new();
    while pos + 8 <= data.len() {
        let len = be32(&data[pos..]) as usize;
        let kind = &data[pos + 4..pos + 8];
        let body = data
            .get(pos + 8..pos + 8 + len)
            .ok_or("png chunk is cut short")?;
        let crc = data
            .get(pos + 8 + len..pos + 12 + len)
            .ok_or("png chunk is cut short")?;
        if be32(crc) != crc32(&data[pos + 4..pos + 8 + len]) {
            return Err(format!(
                "png {} chunk is corrupt (crc mismatch)",
                String::from_utf8_lossy(kind)
            ));
        }
        out.push((kind, body));
        pos += 12 + len;
        if kind == b"IEND" {
            break;
        }
    }
    Ok(out)
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xedb88320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
};

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |c, &b| {
        CRC_TABLE[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8)
    })
}

pub fn header(chunks: &[(&[u8], &[u8])]) -> Result<Header, String> {
    let ihdr = match chunks.first() {
        Some((b"IHDR", body)) if body.len() >= 13 => body,
        _ => return Err("png doesn't start with an IHDR chunk".into()),
    };
    Ok(Header {
        width: be32(&ihdr[0..]),
        height: be32(&ihdr[4..]),
        bit_depth: ihdr[8],
        color_type: ihdr[9],
        interlace: ihdr[12],
    })
}

pub fn unfilter(raw: &[u8], width: usize, height: usize, bpp: usize) -> Result<Vec<u8>, String> {
    let stride = width * bpp;
    if raw.len() < height * (stride + 1) {
        return Err("png image data is too short".into());
    }
    let mut out = vec![0u8; height * stride];
    let zeros = vec![0u8; stride];
    for y in 0..height {
        let filter = raw[y * (stride + 1)];
        let src = &raw[y * (stride + 1) + 1..][..stride];
        let (above, rest) = out.split_at_mut(y * stride);
        let prev = if y > 0 {
            &above[(y - 1) * stride..]
        } else {
            &zeros[..]
        };
        let row = &mut rest[..stride];
        match filter {
            0 => row.copy_from_slice(src),
            1 => (0..stride).for_each(|x| {
                row[x] = src[x].wrapping_add(if x >= bpp { row[x - bpp] } else { 0 })
            }),
            2 => (0..stride).for_each(|x| row[x] = src[x].wrapping_add(prev[x])),
            3 => (0..stride).for_each(|x| {
                let a = if x >= bpp { row[x - bpp] } else { 0 };
                row[x] = src[x].wrapping_add(((a as u16 + prev[x] as u16) / 2) as u8)
            }),
            4 => (0..stride).for_each(|x| {
                let (a, c) = if x >= bpp {
                    (row[x - bpp], prev[x - bpp])
                } else {
                    (0, 0)
                };
                row[x] = src[x].wrapping_add(paeth(a, prev[x], c))
            }),
            f => return Err(format!("bad png filter type {f}")),
        }
    }
    Ok(out)
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let (pa, pb, pc) = (
        (p - a as i16).abs(),
        (p - b as i16).abs(),
        (p - c as i16).abs(),
    );
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

pub fn decode(data: &[u8]) -> Result<Bitmap, String> {
    let chunks = chunks(data)?;
    let h = header(&chunks)?;
    if h.bit_depth != 8 {
        return Err(format!("{} bit png not supported", h.bit_depth));
    }
    if h.interlace != 0 {
        return Err("interlaced png not supported".into());
    }
    let channels = match h.color_type {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        c => return Err(format!("bad png color type {c}")),
    };
    let find = |kind: &[u8]| chunks.iter().find(|c| c.0 == kind).map(|c| c.1);
    let mut idat = Vec::new();
    for (_, body) in chunks.iter().filter(|c| c.0 == b"IDAT") {
        idat.extend_from_slice(body);
    }
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat)
        .map_err(|e| format!("png data doesn't inflate: {:?}", e.status))?;
    let (w, hgt) = (h.width as usize, h.height as usize);
    let px = unfilter(&raw, w, hgt, channels)?;
    let rgba: Vec<u8> = match h.color_type {
        0 => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        2 => px.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        4 => px
            .chunks(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        6 => px,
        _ => {
            let plte = find(b"PLTE").ok_or("palette png without a PLTE chunk")?;
            let trns = find(b"tRNs").unwrap_or(&[]);
            let mut out = Vec::with_capacity(w * hgt * 4);
            for &i in &px {
                let i = i as usize;
                let rgb = plte
                    .get(i * 3..i * 3 + 3)
                    .ok_or("png palette index out of range")?;
                out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], *trns.get(i).unwrap_or(&255)]);
            }
            out
        }
    };
    Ok(Bitmap {
        width: h.width,
        height: h.height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(kind: &[u8], body: &[u8]) -> Vec<u8> {
        let mut c = (body.len() as u32).to_be_bytes().to_vec();
        c.extend_from_slice(kind);
        c.extend_from_slice(body);
        c.extend_from_slice(&crc32(&c[4..]).to_be_bytes());
        c
    }

    #[test]
    fn crc_of_iend() {
        assert_eq!(crc32(b"IEND"), 0xae426082);
    }

    #[test]
    fn reads_chunks_and_header() {
        let mut data = SIGNATURE.to_vec();
        data.extend(chunk(b"IHDR", &[0, 0, 1, 0, 0, 0, 0, 2, 8, 6, 0, 0, 0]));
        data.extend(chunk(b"IDAT", &[1, 2, 3]));
        data.extend(chunk(b"IEND", &[]));
        let c = chunks(&data).unwrap();
        assert_eq!(c.len(), 3);
        assert_eq!(c[1], (&b"IDAT"[..], &[1u8, 2, 3][..]));
        let h = header(&c).unwrap();
        assert_eq!(
            (h.width, h.height, h.bit_depth, h.color_type),
            (256, 2, 8, 6)
        );
    }

    #[test]
    fn cut_short_or_wrong_signature() {
        let mut data = SIGNATURE.to_vec();
        data.extend_from_slice(&[0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0]);
        assert!(chunks(&data).is_err());
        assert!(chunks(b"GIF89a").is_err());
    }

    #[test]
    fn unfilter_each_type() {
        let raw = [1, 10, 5, 2, 1, 1];
        assert_eq!(unfilter(&raw, 2, 2, 1).unwrap(), vec![10, 15, 11, 16]);
        let avg = [1, 10, 5, 3, 1, 1];
        assert_eq!(unfilter(&avg, 2, 2, 1).unwrap(), vec![10, 15, 6, 11]);
        let paeth_rows = [0, 10, 15, 4, 1, 1];
        assert_eq!(
            unfilter(&paeth_rows, 2, 2, 1).unwrap(),
            vec![10, 15, 11, 16]
        );
        assert!(unfilter(&[9, 0], 1, 1, 1).is_err());
    }

    fn png(w: u32, h: u32, color_type: u8, scanlines: &[u8], extra: &[(&[u8], &[u8])]) -> Vec<u8> {
        let mut ihdr = w.to_be_bytes().to_vec();
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, color_type, 0, 0, 0]);
        let mut data = SIGNATURE.to_vec();
        data.extend(chunk(b"IHDR", &ihdr));
        for (kind, body) in extra {
            data.extend(chunk(kind, body));
        }
        data.extend(chunk(
            b"IDAT",
            &miniz_oxide::deflate::compress_to_vec_zlib(scanlines, 6),
        ));
        data.extend(chunk(b"IEND", &[]));
        data
    }

    #[test]
    fn palette_with_transparency() {
        let (plte, trns) = ([255, 0, 0, 0, 255, 0], [128]);
        let data = png(2, 1, 3, &[0, 0, 1], &[(b"PLTE", &plte), (b"tRNs", &trns)]);
        assert_eq!(
            decode(&data).unwrap().rgba,
            vec![255, 0, 0, 128, 0, 255, 0, 255]
        );
    }

    #[test]
    fn gray_and_gray_alpha() {
        assert_eq!(
            decode(&png(1, 1, 0, &[0, 77], &[])).unwrap().rgba,
            vec![77, 77, 77, 255]
        );
        assert_eq!(
            decode(&png(1, 1, 4, &[0, 77, 200], &[])).unwrap().rgba,
            vec![77, 77, 77, 200]
        );
    }

    #[test]
    fn rejects_what_it_cant_do() {
        let mut data = png(1, 1, 0, &[0, 0], &[]);
        data[24] = 16;
        let crc = crc32(&data[12..29]);
        data[29..33].copy_from_slice(&crc.to_be_bytes());
        assert!(decode(&data).unwrap_err().contains("16 bit"));
        data[24] = 8;
        assert!(decode(&data).unwrap_err().contains("crc"));
        let data = png(2, 1, 3, &[0, 0, 5], &[(b"PLTE", &[1, 2, 3])]);
        assert!(decode(&data).unwrap_err().contains("palette index"));
    }
}
