//! A seeded white-noise stimulus for tests.

/// `len` samples of white noise in `[-1, 1)` from a SplitMix64 stream seeded with `seed`.
///
/// Each draw is the top 24 bits of the generator's 32-bit output, so it is exact in `f32`.
#[must_use]
pub fn noise(seed: u32, len: usize) -> Vec<f32> {
    let mut state = u64::from(seed);
    (0..len)
        .map(|_| {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            ((z >> 32) as u32 >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::noise;

    #[test]
    fn noise_stays_in_the_unit_interval_and_repeats_per_seed() {
        let a = noise(7, 1000);
        assert!(a.iter().all(|x| (-1.0..1.0).contains(x)));
        assert_eq!(a, noise(7, 1000));
        assert_ne!(a, noise(8, 1000));
    }
}
