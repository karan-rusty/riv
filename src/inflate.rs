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

    fn peek(&mut self, n: u32) -> u32 {
        while self.count < n && self.pos < self.data.len() {
            self.buf |= (self.data[self.pos] as u32) << self.count;
            self.pos += 1;
            self.count += 8;
        }
        self.buf & ((1u32 << n) - 1)
    }

    fn consume(&mut self, n: u32) -> Result<(), String> {
        if self.count < n {
            return Err("deflate data ends early".into());
        }
        self.buf >>= n;
        self.count -= n;
        Ok(())
    }

    fn skip_to_byte(&mut self) {
        self.pos -= (self.count / 8) as usize;
        self.buf = 0;
        self.count = 0;
    }
}

pub fn zlib_decompress(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 2
        || data[0] & 0x0f != 8
        || !(data[0] as u32 * 256 + data[1] as u32).is_multiple_of(31)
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
            1 => fixed(&mut bits, &mut out)?,
            2 => dynamic(&mut bits, &mut out)?,
            _ => return Err("bad deflate block type 3".into()),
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
    fast: Vec<u16>,
}

const FAST_BITS: u32 = 9;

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
        let mut fast = vec![0u16; 1 << FAST_BITS];
        let mut next = [0u32; 16];
        for len in 1..16 {
            next[len] = (next[len - 1] + counts[len - 1] as u32) << 1;
        }
        for (sym, &l) in lengths.iter().enumerate().filter(|(_, l)| **l != 0) {
            let code = next[l as usize];
            next[l as usize] += 1;
            if l as u32 <= FAST_BITS {
                let mut i = code.reverse_bits() >> (32 - l as u32);
                while i < 1 << FAST_BITS {
                    fast[i as usize] = (sym as u16) << 4 | l as u16;
                    i += 1 << l;
                }
            }
        }
        Huffman {
            counts,
            symbols,
            fast,
        }
    }

    fn decode(&self, bits: &mut Bits) -> Result<u16, String> {
        let entry = self.fast[bits.peek(FAST_BITS) as usize];
        if entry != 0 {
            bits.consume((entry & 15) as u32)?;
            return Ok(entry >> 4);
        }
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

fn fixed(bits: &mut Bits, out: &mut Vec<u8>) -> Result<(), String> {
    let mut lengths = [8u8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    codes(bits, out, &Huffman::new(&lengths), &Huffman::new(&[5; 30]))
}

const CL_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn dynamic(bits: &mut Bits, out: &mut Vec<u8>) -> Result<(), String> {
    let nlit = bits.get(5)? as usize + 257;
    let ndist = bits.get(5)? as usize + 1;
    let ncl = bits.get(4)? as usize + 4;
    let mut cl = [0u8; 19];
    for &i in &CL_ORDER[..ncl] {
        cl[i] = bits.get(3)? as u8;
    }
    let cl_code = Huffman::new(&cl);
    let mut lengths = Vec::with_capacity(nlit + ndist);
    while lengths.len() < nlit + ndist {
        let (value, repeat) = match cl_code.decode(bits)? {
            sym @ 0..=15 => (sym as u8, 1),
            16 => (
                *lengths
                    .last()
                    .ok_or("length repeat with nothing before it")?,
                3 + bits.get(2)?,
            ),
            17 => (0, 3 + bits.get(3)?),
            18 => (0, 11 + bits.get(7)?),
            s => return Err(format!("bad code length symbol {s}")),
        };
        lengths.extend(std::iter::repeat_n(value, repeat as usize));
    }
    if lengths.len() > nlit + ndist {
        return Err("code lengths run past the end".into());
    }
    codes(
        bits,
        out,
        &Huffman::new(&lengths[..nlit]),
        &Huffman::new(&lengths[nlit..]),
    )
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];

const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];

const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];

const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn codes(bits: &mut Bits, out: &mut Vec<u8>, lit: &Huffman, dist: &Huffman) -> Result<(), String> {
    loop {
        let sym = lit.decode(bits)? as usize;
        if sym < 256 {
            out.push(sym as u8);
            continue;
        }
        if sym == 256 {
            return Ok(());
        }
        let i = sym - 257;
        if i >= LEN_BASE.len() {
            return Err(format!("bad length symbol {sym}"));
        }
        let len = LEN_BASE[i] as usize + bits.get(LEN_EXTRA[i] as u32)? as usize;
        let d = dist.decode(bits)? as usize;
        if d >= DIST_BASE.len() {
            return Err(format!("bad distance symbol {d}"));
        }
        let distance = DIST_BASE[d] as usize + bits.get(DIST_EXTRA[d] as u32)? as usize;
        if distance > out.len() {
            return Err("back reference before the start of the data".into());
        }
        let start = out.len() - distance;
        for k in 0..len {
            out.push(out[start + k]);
        }
    }
}

#[cfg(test)]
pub fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = data.chunks(65535).collect();
    for (i, block) in blocks.iter().enumerate() {
        let len = block.len() as u16;
        z.push((i + 1 == blocks.len()) as u8);
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (a, b) = data.iter().fold((1u32, 0u32), |(a, b), &x| {
        ((a + x as u32) % 65521, (b + a + x as u32) % 65521)
    });
    z.extend_from_slice(&(b << 16 | a).to_be_bytes());
    z
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stored_block_by_hand() {
        let z = [
            0x78, 0x01, 0x01, 3, 0, 0xfc, 0xff, b'a', b'b', b'c', 0x02, 0x4d, 0x01, 0x27,
        ];
        assert_eq!(zlib_decompress(&z).unwrap(), b"abc");
        assert!(zlib_decompress(&z[..9]).is_err());
        assert!(zlib_decompress(&[0x78, 0x02]).is_err());
    }
    #[test]
    fn several_stored_blocks() {
        let data: Vec<u8> = (0..70_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let z = zlib_stored(&data);
        assert_eq!(zlib_decompress(&z).unwrap(), data);
    }

    #[test]
    fn fixed_huffman_blocks() {
        let z = [
            0x78, 0xda, 0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0x40, 0x27, 0x15, 0x01, 0x70,
            0xd5, 0x08, 0xd2,
        ];
        assert_eq!(zlib_decompress(&z).unwrap(), b"hello hello hello hello!");
        let z = [
            0x78, 0xda, 0x4b, 0x4c, 0x24, 0x0e, 0x00, 0x00, 0x36, 0xeb, 0x0f, 0x29,
        ];
        assert_eq!(zlib_decompress(&z).unwrap(), [b'a'; 40]);
    }

    #[test]
    fn dynamic_huffman_block() {
        let z = [
            0x78, 0xda, 0x25, 0x85, 0x01, 0x0d, 0x00, 0x00, 0x08, 0x83, 0xb2, 0xc2, 0xed, 0x9f,
            0x41, 0x3f, 0x19, 0x8c, 0x48, 0x09, 0x88, 0xb1, 0xfb, 0x3a, 0x19, 0xea, 0xb1, 0x38,
            0x9c, 0x0f, 0x3d,
        ];
        assert_eq!(
            zlib_decompress(&z).unwrap(),
            b"cbaaaaacaababcbaabaaabaaaaaabbadaadaaaaa"
        );
    }

    #[test]
    fn skip_to_byte_gives_back_peeked_bytes() {
        let mut bits = Bits::new(&[0xff, 0x12, 0x34]);
        bits.peek(9);
        bits.consume(3).unwrap();
        bits.skip_to_byte();
        assert_eq!(bits.pos, 1);
    }
}
