use crate::bitmap::Bitmap;

pub fn decode(data: &[u8]) -> Result<Bitmap, String> {
    let (fields, pos) = header(data)?;
    let num = |s: &str| {
        s.parse::<usize>()
            .map_err(|_| format!("bad number in ppm header: {s}"))
    };
    let (w, h, max) = (num(&fields[1])?, num(&fields[2])?, num(&fields[3])?);
    if max != 255 {
        return Err(format!("ppm maxval {max} not supported"));
    }
    let samples: Vec<u8> = match fields[0].as_str() {
        "P6" => data
            .get(pos..pos + w * h * 3)
            .ok_or("ppm pixel data is cut short")?
            .to_vec(),
        "P3" => String::from_utf8_lossy(&data[pos.min(data.len())..])
            .is_ascii_whitespace()
            .take(w * h * 3)
            .map(|s| {
                s.parse::<u8>()
                    .map_err(|_| format!("bad sample is ppm: {s}"))
            })
            .collect::<Result<_, _>>()?,
        m => return Err(format!("not a ppm (magic {m})")),
    };
    if samples.len() < w * h * 3 {
        return Err("ppm pixel data is cut short".into());
    }
    let rgba = samples
        .chunks(3)
        .flat_map(|c| [c[0], c[1], c[2], 255])
        .collect();
    Ok(Bitmap {
        width: w as u32,
        height: h as u32,
        rgba,
    })
}

fn header(data: &[u8]) -> Result<(Vec<String>, usize), String> {
    let mut pos = 0;
    let mut fields = Vec::new();
    while fields.len() < 4 {
        while pos < data.len() && (data[pos].is_ascii_whitespace() || data[pos] == b'#') {
            if data[pos] == b'#' {
                while pos < data.len() && data[pos] != b'\n' {
                    pos += 1;
                }
            } else {
                pos += 1;
            }
        }
        let start = pos;
        while pos < data.len() && !data[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if start == pos {
            return Err("ppm header ends early".into());
        }
        fields.push(String::from_utf8_lossy(&data[start..pos]).into_owned());
    }
    Ok((fields, pos + 1))
}
