use super::{FAST_BITS, Huffman};

impl Huffman {
    pub fn new(lengths: &[u8]) -> Huffman {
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
}
