//! PRNG deterministik (mulberry32) dan fungsi hash integer untuk noise.
//!
//! Semua kerandoman di renderer berasal dari sini agar hasil render
//! IDENTIK di browser (WASM) maupun server (native) untuk seed yang sama.

/// PRNG mulberry32: cepat, deterministik, cukup untuk noise visual.
#[derive(Debug, Clone)]
pub struct Mulberry32 {
    state: u32,
}

impl Mulberry32 {
    /// Buat generator baru dari seed 32-bit.
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    /// Angka u32 berikutnya.
    pub fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x9E37_79B9);
        let mut z = self.state;
        z = (z ^ (z >> 16)).wrapping_mul(0x21F0_AAAD);
        z = (z ^ (z >> 15)).wrapping_mul(0x735A_2D97);
        z ^ (z >> 15)
    }

    /// Bilangan acak dalam [0, 1).
    pub fn next_f32(&mut self) -> f32 {
        // Ambil 24 bit atas agar hasilnya eksak sebagai f32.
        ((self.next_u32() >> 8) as f32) / ((1u32 << 24) as f32)
    }

    /// Bilangan acak bulat dalam [0, n). n == 0 menghasilkan 0.
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            self.next_u32() % n
        }
    }
}

/// Hash integer deterministik lintas platform (FNV-1a + avalanching).
///
/// Dipakai untuk noise per-voxel (camo, glitch, zigzag, scatter) supaya
/// warna depan/samping/belakang nyambung pada koordinat 3D yang sama.
pub fn hash3(seed: u32, x: i32, y: i32, z: i32) -> u32 {
    let mut h: u32 = 0x811C_9DC5 ^ seed;
    for v in [x, y, z] {
        let bits = v as u32;
        for byte in bits.to_le_bytes() {
            h ^= u32::from(byte);
            h = h.wrapping_mul(0x0100_0193); // FNV prime 32-bit
        }
        // Mix tambahan antar koordinat agar tidak ada pola linier.
        h ^= h.rotate_left(7);
        h = h.wrapping_mul(0x85EB_CA6B);
    }
    // Avalanching final (variant splitmix32).
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

/// Hash 2 dimensi (pakai z = 0).
pub fn hash2(seed: u32, x: i32, y: i32) -> u32 {
    hash3(seed, x, y, 0)
}

/// Hash seed-arah tunggal (untuk zigzag batas split per baris).
pub fn hash1(seed: u32, y: i32) -> u32 {
    hash3(seed, y, 0x51ED_2701u32 as i32, 0)
}

/// Hash ke [0, 1).
pub fn hash01(seed: u32, x: i32, y: i32, z: i32) -> f32 {
    ((hash3(seed, x, y, z) >> 8) as f32) / ((1u32 << 24) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mulberry32_deterministik() {
        let mut a = Mulberry32::new(42);
        let mut b = Mulberry32::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
        let mut c = Mulberry32::new(43);
        let mut d = Mulberry32::new(42);
        assert_ne!(c.next_u32(), d.next_u32());
    }

    #[test]
    fn hash_stabil_lintas_panggilan() {
        assert_eq!(hash3(1, 2, 3, 4), hash3(1, 2, 3, 4));
        assert_ne!(hash3(1, 2, 3, 4), hash3(1, 2, 3, 5));
        let v = hash01(7, -3, 9, 0);
        assert!((0.0..1.0).contains(&v));
    }

    #[test]
    fn next_f32_dalam_rentang() {
        let mut rng = Mulberry32::new(0);
        for _ in 0..1000 {
            let v = rng.next_f32();
            assert!((0.0..1.0).contains(&v));
        }
    }
}
