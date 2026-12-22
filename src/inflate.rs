struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u32,
    count: u32,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Bits {
            data,
            pos: 0,
            buf: 0,
            count: 0,
        }
    }

    fn get(&mut self, n: u32) -> Result<u32, String> {
        while self.count < n {
            let byte = *self.data.get(self.pos).ok_or("defalte data ends early")?;
            self.pos += 1;
            self.buf |= (byte as u32) << self.count;
            self.count += 8;
        }
        let v = self.buf & ((1u32 << n) - 1);
        self.buf >>= n;
        self.count -= n;
        Ok(v)
    }

    fn skip_to_byte(&mut self) {
        self.buf = 0;
        self.count = 0;
    }
}

pub fn zlib_decompress(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 2
        || data[0] & 0x0f != 8
        || (data[0] as u32 * 256 + data[1] as u32) % 31 != 0
        || data[1] & 0x20 != 0
    {
        return Err("bad zlib header".into());
    }
    inflate(&data[2..])
}

pub fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut bits = Bits::new(data);
    let mut out = Vec::new();
    loop {
        let last = bits.get(1)?;
        match bits.get(2)? {
            0 => stored(&mut bits, &mut out)?,
            t => return Err(format!("defalte block type {t} not done yet")),
        }
        if last == 1 {
            return Ok(out);
        }
    }
}

fn stored(bits: &mut Bits, out: &mut Vec<u8>) -> Result<(), String> {
    bits.skip_to_byte();
    let p = bits.pos;
    let head = bits.data.get(p..p + 4).ok_or("deflate data ends early")?;
    let len = u16::from_le_bytes([head[0], head[1]]);
    if len != !u16::from_le_bytes([head[2], head[3]]) {
        return Err("stored block length check failed".into());
    }
    let body = bits
        .data
        .get(p + 4..p + 4 + len as usize)
        .ok_or("deflate data ends early")?;
    out.extend_from_slice(body);
    bits.pos = p + 4 + len as usize;
    Ok(())
}

struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Huffman {
        let mut counts = [0u16; 16];
        lengths.iter().for_each(|&l| counts[l as usize] += 1);
        counts[0] = 0;
        let mut offsets = [0u16; 16];
        for i in 1..16 {
            offsets[i] = offsets[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (sym, &l) in lengths.iter().enumerate().filter(|(_, l)| **l != 0) {
            symbols[offsets[l as usize] as usize] = sym as u16;
            offsets[l as usize] += 1;
        }
        Huffman { counts, symbols }
    }

    fn decode(&self, bits: &mut Bits) -> Result<u16, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= bits.get(1)? as i32;
            let count = self.counts[len] as i32;
            if code - first < count {
                return Ok(self.symbols[(index + code - first) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("bad huffman code".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stored_block_by_hand() {
        // zlib header 78 01, last + stored, len 3, !len, "abc", adler32
        let z = [
            0x78, 0x01, 0x01, 3, 0, 0xfc, 0xff, b'a', b'b', b'c', 0x02, 0x4d, 0x01, 0x27,
        ];
        assert_eq!(zlib_decompress(&z).unwrap(), b"abc");
        assert!(zlib_decompress(&z[..9]).is_err());
        assert!(zlib_decompress(&[0x78, 0x02]).is_err());
    }
    #[test]
    fn several_stored_blocks() {
        // level 0 = stored only, 70k bytes needs 2 blocks (max 65535 each)
        let data: Vec<u8> = (0..70_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let z = miniz_oxide::deflate::compress_to_vec_zlib(&data, 0);
        assert_eq!(zlib_decompress(&z).unwrap(), data);
    }
}
