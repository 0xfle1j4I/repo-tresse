//! Limiteur de débit global (T2.8, ENG-12) : seau à jetons partagé par toutes les connexions.
//!
//! Un bloc plus gros que le crédit disponible est accepté à crédit : l'attente qui suit rend le
//! débit moyen exact. Le temps vient de `tokio::time` : testé en temps simulé.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::time::Instant;
use tresse_core::SpeedLimit;

/// Limiteur partagé (clonable).
#[derive(Debug, Clone)]
pub struct Limiter {
    bucket: Arc<Mutex<Bucket>>,
}

#[derive(Debug)]
struct Bucket {
    limit: SpeedLimit,
    /// Octets disponibles (négatif : dette à rembourser par l'attente).
    credit: f64,
    last: Instant,
}

impl Limiter {
    /// Limiteur réglé sur `limit`.
    pub fn new(limit: SpeedLimit) -> Self {
        Self {
            bucket: Arc::new(Mutex::new(Bucket {
                limit,
                credit: 0.0,
                last: Instant::now(),
            })),
        }
    }

    /// Change la limite (réglages), sans attendre.
    pub fn set(&self, limit: SpeedLimit) {
        let mut bucket = self.bucket.lock().unwrap_or_else(PoisonError::into_inner);
        bucket.limit = limit;
        bucket.credit = 0.0;
        bucket.last = Instant::now();
    }

    /// Prend `bytes` octets ; attend ce qu'il faut pour tenir la limite.
    pub async fn take(&self, bytes: u64) {
        let wait = {
            let mut bucket = self.bucket.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(rate) = bucket.limit.bytes_per_second() else {
                return;
            };
            #[expect(
                clippy::cast_precision_loss,
                reason = "débits et tailles bien en dessous de 2^52 octets"
            )]
            let (rate, bytes) = (rate.get() as f64, bytes as f64);
            let now = Instant::now();
            let elapsed = now.duration_since(bucket.last).as_secs_f64();
            bucket.last = now;
            // Une seconde de débit au plus en réserve : pas de rafale après un long arrêt.
            bucket.credit = (bucket.credit + elapsed * rate).min(rate) - bytes;
            if bucket.credit >= 0.0 {
                return;
            }
            Duration::from_secs_f64(-bucket.credit / rate)
        };
        tokio::time::sleep(wait).await;
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;
    use std::time::Duration;

    use tokio::time::Instant;
    use tresse_core::SpeedLimit;

    use super::Limiter;

    #[tokio::test(start_paused = true)]
    async fn eng_12_speed_limit_slows_down_the_transfer() {
        let limiter = Limiter::new(SpeedLimit::BytesPerSecond(
            NonZeroU64::new(100_000).unwrap(),
        ));
        let start = Instant::now();
        // 1 Mo en blocs de 16 Kio, à 100 Ko/s : 10 secondes (à la seconde de réserve près).
        for _ in 0..64 {
            limiter.take(16_384).await;
        }
        let elapsed = start.elapsed();
        assert!(elapsed >= Duration::from_millis(10_400), "{elapsed:?}");
        assert!(elapsed <= Duration::from_millis(10_600), "{elapsed:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn several_connections_share_the_same_limit() {
        let limiter = Limiter::new(SpeedLimit::BytesPerSecond(NonZeroU64::new(50_000).unwrap()));
        let start = Instant::now();
        let mut tasks = Vec::new();
        for _ in 0..4 {
            let limiter = limiter.clone();
            tasks.push(tokio::spawn(async move {
                for _ in 0..10 {
                    limiter.take(5_000).await;
                }
            }));
        }
        for task in tasks {
            task.await.unwrap();
        }
        // 200 000 octets à 50 000 o/s : 4 secondes en tout, pas 1 par connexion.
        let elapsed = start.elapsed();
        assert!(elapsed >= Duration::from_millis(3_900), "{elapsed:?}");
        assert!(elapsed <= Duration::from_millis(4_100), "{elapsed:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn no_limit_means_no_wait_and_the_limit_can_change() {
        let limiter = Limiter::new(SpeedLimit::Unlimited);
        let start = Instant::now();
        limiter.take(u64::MAX).await;
        assert_eq!(start.elapsed(), Duration::ZERO);
        limiter.set(SpeedLimit::BytesPerSecond(NonZeroU64::new(1_000).unwrap()));
        limiter.take(2_000).await;
        assert!(start.elapsed() >= Duration::from_secs(2));
    }
}
