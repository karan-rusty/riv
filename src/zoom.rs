pub const MAX: u32 = 16;

pub fn visible(scaled: u32, window: u32) -> (u32, u32, u32) {
    if scaled <= window {
        ((window - scaled) / 2, 0, scaled)
    } else {
        (0, (scaled - window) / 2, window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_small_and_crops_big() {
        assert_eq!(visible(100, 300), (100, 0, 100));
        assert_eq!(visible(500, 300), (0, 100, 300));
    }
}
