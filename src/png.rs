// start on png: walk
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
        out.push((kind, body));
        pos += 12 + len;
        if kind == b"IEND" {
            break;
        }
    }
    Ok(out)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(kind: &[u8], body: &[u8]) -> Vec<u8> {
        let mut c = (body.len() as u32).to_be_bytes().to_vec();
        c.extend_from_slice(kind);
        c.extend_from_slice(body);
        c.extend_from_slice(&[0; 4]);
        c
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
}
