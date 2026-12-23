//! Numbers about sound, for the tests and demos: nobody was able to listen
//! while this was built, so everything is checked this way.

/// Integrated loudness in LUFS (ITU-R BS.1770: K weighting, 400 ms blocks,
/// both gates) of interleaved stereo.
pub fn lufs(x: &[f32], sr: f32) -> f32 {
    let sr = sr as f64;
    // Shelf and high-pass of the standard, recomputed for any sample rate.
    let shelf = {
        let k = (std::f64::consts::PI * 1681.974450955533 / sr).tan();
        let (q, vh) = (0.7071752369554196, 10f64.powf(3.999843853973347 / 20.0));
        let vb = vh.powf(0.4996667741545416);
        let a0 = 1.0 + k / q + k * k;
        [
            (vh + vb * k / q + k * k) / a0,
            2.0 * (k * k - vh) / a0,
            (vh - vb * k / q + k * k) / a0,
            2.0 * (k * k - 1.0) / a0,
            (1.0 - k / q + k * k) / a0,
        ]
    };
    let high = {
        let k = (std::f64::consts::PI * 38.13547087602444 / sr).tan();
        let q = 0.5003270373238773;
        let a0 = 1.0 + k / q + k * k;
        [1.0, -2.0, 1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0]
    };
    let hop = (sr * 0.1) as usize;
    let mut power = vec![0.0f64; x.len() / 2 / hop];
    for ch in 0..2 {
        let mut z = [[0.0f64; 2]; 2];
        for (i, f) in x.as_chunks::<2>().0.iter().enumerate() {
            let mut v = f[ch] as f64;
            for (c, z) in [&shelf, &high].iter().zip(&mut z) {
                let y = c[0] * v + z[0];
                z[0] = c[1] * v - c[3] * y + z[1];
                z[1] = c[2] * v - c[4] * y;
                v = y;
            }
            if let Some(p) = power.get_mut(i / hop) {
                *p += v * v / hop as f64;
            }
        }
    }
    let blocks: Vec<f64> = power.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect();
    let loud = |p: f64| -0.691 + 10.0 * p.max(1e-12).log10();
    let mean = |gate: f64| {
        let k: Vec<f64> = blocks.iter().copied().filter(|&p| loud(p) > gate).collect();
        k.iter().sum::<f64>() / k.len().max(1) as f64
    };
    let first = mean(-70.0);
    loud(mean(loud(first) - 10.0)) as f32
}

/// Magnitudes 0..=n/2 of a Blackman-Harris windowed block; `x.len()` must be a
/// power of two. A full-scale sine reads 1.
pub fn spectrum(x: &[f32]) -> Vec<f32> {
    let n = x.len();
    assert!(n.is_power_of_two());
    let tau = std::f64::consts::TAU;
    let mut re: Vec<f64> = (0..n)
        .map(|i| {
            let p = tau * i as f64 / n as f64;
            let w = 0.35875 - 0.48829 * p.cos() + 0.14128 * (2.0 * p).cos() - 0.01168 * (3.0 * p).cos();
            x[i] as f64 * w
        })
        .collect();
    let mut im = vec![0.0f64; n];
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i {
            re.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (ws, wc) = (-tau / len as f64).sin_cos();
        for s in (0..n).step_by(len) {
            let (mut c, mut d) = (1.0, 0.0);
            for k in s..s + len / 2 {
                let m = k + len / 2;
                let (a, b) = (re[m] * c - im[m] * d, re[m] * d + im[m] * c);
                (re[m], im[m]) = (re[k] - a, im[k] - b);
                re[k] += a;
                im[k] += b;
                (c, d) = (c * wc - d * ws, c * ws + d * wc);
            }
        }
        len *= 2;
    }
    (0..=n / 2).map(|i| (re[i].hypot(im[i]) * 2.0 / (n as f64 * 0.35875)) as f32).collect()
}

/// Share of the power in each band of `edges` (Hz), in dB below the total.
pub fn bands(x: &[f32], sr: f32, edges: &[f32]) -> Vec<f32> {
    let n = 8192;
    let mono: Vec<f32> = x.as_chunks::<2>().0.iter().map(|f| (f[0] + f[1]) * 0.5).collect();
    let mut p = vec![0.0f64; edges.len() - 1];
    for w in mono.as_chunks::<8192>().0.iter().step_by(2) {
        for (i, m) in spectrum(w).iter().enumerate() {
            let hz = i as f32 * sr / n as f32;
            if let Some(b) = edges.windows(2).position(|e| hz >= e[0] && hz < e[1]) {
                p[b] += (*m as f64).powi(2);
            }
        }
    }
    let total: f64 = p.iter().sum::<f64>().max(1e-20);
    p.iter().map(|v| 10.0 * (v / total).max(1e-12).log10() as f32).collect()
}
