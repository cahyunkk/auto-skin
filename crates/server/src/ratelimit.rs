//! Rate limiter sederhana: 10 request/jam per IP, in-memory.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Maksimal request per IP dalam satu jam.
pub const MAX_REQUESTS_PER_HOUR: usize = 10;
/// Jendela waktu.
pub const WINDOW: Duration = Duration::from_secs(60 * 60);

#[derive(Default)]
pub struct RateLimiter {
    hits: Mutex<HashMap<IpAddr, Vec<Instant>>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// `true` = IP ini masih boleh; `false` = sudah melewati batas.
    ///
    /// Tidak pernah panic: mutex yang teracuni dipulihkan lewat `into_inner`.
    pub fn allow(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let mut map = self
            .hits
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let entry = map.entry(ip).or_default();
        entry.retain(|t| now.duration_since(*t) < WINDOW);
        if entry.len() >= MAX_REQUESTS_PER_HOUR {
            return false;
        }
        entry.push(now);

        // Buang entri yang sudah kosong agar peta tidak membengkak.
        if map.len() > 10_000 {
            map.retain(|_, v| !v.is_empty());
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn batas_10_per_jam() {
        let limiter = RateLimiter::new();
        let ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
        for i in 0..MAX_REQUESTS_PER_HOUR {
            assert!(limiter.allow(ip), "request ke-{} harusnya lolos", i + 1);
        }
        assert!(!limiter.allow(ip), "request ke-11 harus ditolak");
        // IP lain tidak terpengaruh.
        let other = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2));
        assert!(limiter.allow(other));
    }
}
