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
