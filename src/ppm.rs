use crate::bitmap::Bitmap;

pub fn decode(data: &[u8]) -> Result<Bitmap, String> {
    let (fields, pos) = header(data)?;
    let num = |s: &str| {
        s.parse::<usize>()
            .map_err(|_| format!("bad number in ppm header: {s}"))
    };
    let (w, h, max) = (num(&fields[1])?, num(&fields[2])?, num(&fields[3])?);
    if max == 0 || max > 65535 {
        return Err(format!("ppm maxval {max} out of range"));
    }
    let n = w * h * 3;
    let short = "ppm pixel data is cut short";
    let samples: Vec<usize> = match fields[0].as_str() {
        "P6" if max < 256 => data
            .get(pos..pos + n)
            .ok_or(short)?
            .iter()
            .map(|&b| b as usize)
            .collect(),
        "P6" => data
            .get(pos..pos + n * 2)
            .ok_or(short)?
            .chunks(2)
            .map(|c| (c[0] as usize) << 8 | c[1] as usize)
            .collect(),
        "P3" => String::from_utf8_lossy(&data[pos.min(data.len())..])
            .split_ascii_whitespace()
            .take(n)
            .map(|s| {
                s.parse::<usize>()
                    .map_err(|_| format!("bad sample in ppm: {s}"))
            })
            .collect::<Result<_, _>>()?,
        m => return Err(format!("not a ppm (magic {m})")),
    };
    if samples.len() < n {
        return Err(short.into());
    }
    let to8 = |v: usize| ((v.min(max) * 255 + max / 2) / max) as u8;
    let rgba = samples
        .chunks(3)
        .flat_map(|c| [to8(c[0]), to8(c[1]), to8(c[2]), 255])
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p6_with_comment() {
        let mut data = b"P6\n# hi\n2 1\n255\n".to_vec();
        data.extend_from_slice(&[255, 0, 0, 0, 0, 255]);
        let bmp = decode(&data).unwrap();
        assert_eq!((bmp.width, bmp.height), (2, 1));
        assert_eq!(bmp.rgba, vec![255, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn p3_and_16_bit() {
        let bmp = decode(b"P3 1 1 15\n15 0 7 \n").unwrap();
        assert_eq!(bmp.rgba, vec![255, 0, 119, 255]);
        let bmp = decode(b"P6 1 1 65535\n\xff\xff\x00\x00\x80\x00").unwrap();
        assert_eq!(bmp.rgba, vec![255, 0, 128, 255]);
    }

    #[test]
    fn broken_files_are_errors() {
        assert!(decode(b"P6 2 2 255\n\x00\x00").is_err());
        assert!(decode(b"P6 2").is_err());
        assert!(decode(b"P5 1 1 255\n\x00").is_err());
        assert!(decode(b"").is_err());
    }
}
