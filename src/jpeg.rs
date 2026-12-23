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

pub fn segments(data: &[u8]) -> Result<(Vec<(u8, &[u8])>, usize), String> {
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
