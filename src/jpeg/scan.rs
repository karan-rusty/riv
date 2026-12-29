#[derive(Clone, Default)]
pub struct Huffman {
    pub first: [i32; 17],
    pub count: [i32; 17],
    pub index: [i32; 17],
    pub symbols: Vec<u8>,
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
            t.index[len] = index;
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
        match (b, self.data.get(self.pos + 1)) {
            (0xff, Some(0)) => self.pos += 2,
            (0xff, _) => return Err("hit a jpeg marker in the middle of the image data".into()),
            _ => self.pos += 1,
        }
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
            _ => return Err("expected a jpeg restart marker".into()),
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

    pub fn block(
        &mut self,
        dc: &Huffman,
        ac: &Huffman,
        quant: &[u16; 64],
        pred: &mut i32,
    ) -> Result<[i32; 64], String> {
        let mut coef = [0i32; 64];
        let size = self.decode(dc)? as u32;
        if size > 11 {
            return Err("bad jpeg dc value".into());
        }
        *pred += extend(self.bits(size)?, size);
        coef[0] = *pred * quant[0] as i32;
        let mut k = 1;
        while k < 64 {
            let rs = self.decode(ac)?;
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
            coef[ZIGZAG[k]] = extend(self.bits(size)?, size) * quant[k] as i32;
            k += 1;
        }
        Ok(coef)
    }
}

pub const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];
pub fn extend(v: u32, size: u32) -> i32 {
    if size > 0 && v < 1 << (size - 1) {
        v as i32 - (1 << size) + 1
    } else {
        v as i32
    }
}
