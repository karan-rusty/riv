static COS: std::sync::LazyLock<[[f32; 8]; 8]> = std::sync::LazyLock::new(|| {
    let mut t = [[0.0; 8]; 8];
    for (x, row) in t.iter_mut().enumerate() {
        for (u, c) in row.iter_mut().enumerate() {
            let cu = if u == 0 {
                std::f32::consts::FRAC_1_SQRT_2
            } else {
                1.0
            };
            *c = cu * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos();
        }
    }
    t
});

pub fn idct(coef: &[i32; 64]) -> [u8; 64] {
    let cos = &*COS;
    let mut rows = [0.0f32; 64];
    let mut used = 0;
    for v in 0..8 {
        let r = &coef[v * 8..v * 8 + 8];
        if r.iter().all(|&c| c == 0) {
            continue;
        }
        used = v + 1;
        for x in 0..8 {
            rows[v * 8 + x] = (0..8).map(|u| r[u] as f32 * cos[x][u]).sum();
        }
    }
    let mut out = [0u8; 64];
    for y in 0..8 {
        for x in 0..8 {
            let sum: f32 = (0..used).map(|v| rows[v * 8 + x] * cos[y][v]).sum();
            out[y * 8 + x] = (sum / 4.0 + 128.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}
