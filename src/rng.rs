/// Platform-agnostic random number generation.
/// Uses `js_sys::Math::random()` on WASM, `rand` crate on native.

#[cfg(target_arch = "wasm32")]
pub fn random() -> f64 {
    js_sys::Math::random()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn random() -> f64 {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    rng.gen()
}

/// Shuffle a slice in place (Fisher-Yates)
pub fn shuffle<T>(slice: &mut [T]) {
    let len = slice.len();
    for i in (1..len).rev() {
        let j = (random() * (i as f64 + 1.0)) as usize;
        slice.swap(i, j);
    }
}
