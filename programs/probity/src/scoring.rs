//! Pure settlement math, integer-only so it runs the same on-chain and in tests.

use crate::constants::*;

/// Index (0..=4) of the band a price falls into.
/// A price exactly on an edge belongs to the band above it.
pub fn band_index(price: u64, edges: &[u64; EDGES]) -> u8 {
    edges.iter().take_while(|&&edge| price >= edge).count() as u8
}

/// Multi-class Brier score in bps²: sum over bands of (p - o)², with p in
/// basis points and o = 10,000 for the winning band, 0 elsewhere.
/// 0 = perfect, 2 * 10^8 = worst.
pub fn brier_bps2(probs: &[u16; BANDS], winning_band: u8) -> u64 {
    probs
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let outcome: i64 = if i as u8 == winning_band { BPS_TOTAL as i64 } else { 0 };
            let diff = p as i64 - outcome;
            (diff * diff) as u64
        })
        .sum()
}

/// Median of a non-empty slice (sorts it in place). Even length: lower-middle
/// average, rounded down.
pub fn median(prices: &mut [u64]) -> u64 {
    prices.sort_unstable();
    let n = prices.len();
    if n % 2 == 1 {
        prices[n / 2]
    } else {
        // Average without overflow.
        let (a, b) = (prices[n / 2 - 1], prices[n / 2]);
        a / 2 + b / 2 + (a % 2 + b % 2) / 2
    }
}

/// Largest spread between sources, in basis points of the smallest price.
pub fn spread_bps(prices: &[u64]) -> u64 {
    let lo = *prices.iter().min().unwrap_or(&0);
    let hi = *prices.iter().max().unwrap_or(&0);
    if lo == 0 {
        return u64::MAX;
    }
    ((hi - lo) as u128 * BPS_TOTAL as u128 / lo as u128) as u64
}

pub fn sums_to_total(probs: &[u16; BANDS]) -> bool {
    probs.iter().map(|&p| p as u32).sum::<u32>() == BPS_TOTAL as u32
}

pub fn edges_valid(edges: &[u64; EDGES]) -> bool {
    edges[0] > 0 && edges.windows(2).all(|w| w[0] < w[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    const E: [u64; 4] = [90, 95, 105, 110];

    #[test]
    fn band_index_covers_all_bands() {
        assert_eq!(band_index(50, &E), 0);
        assert_eq!(band_index(92, &E), 1);
        assert_eq!(band_index(100, &E), 2);
        assert_eq!(band_index(105, &E), 3); // on an edge -> band above
        assert_eq!(band_index(500, &E), 4);
    }

    #[test]
    fn brier_perfect_and_worst() {
        assert_eq!(brier_bps2(&[0, 0, 10_000, 0, 0], 2), 0);
        assert_eq!(brier_bps2(&[10_000, 0, 0, 0, 0], 4), 200_000_000);
    }

    #[test]
    fn brier_matches_python_engine() {
        // Python: brier_score([0.1,0.2,0.4,0.2,0.1], 2) = 0.01+0.04+0.36+0.04+0.01 = 0.46
        assert_eq!(brier_bps2(&[1_000, 2_000, 4_000, 2_000, 1_000], 2), 46_000_000);
    }

    #[test]
    fn median_odd_and_even() {
        assert_eq!(median(&mut [3, 1, 2]), 2);
        assert_eq!(median(&mut [4, 1, 3, 2]), 2);
        assert_eq!(median(&mut [u64::MAX, u64::MAX]), u64::MAX);
    }

    #[test]
    fn spread_in_bps() {
        assert_eq!(spread_bps(&[10_000, 10_050]), 50);
        assert_eq!(spread_bps(&[100, 100, 100]), 0);
    }

    #[test]
    fn validators() {
        assert!(sums_to_total(&[2_000; 5]));
        assert!(!sums_to_total(&[2_000, 2_000, 2_000, 2_000, 1_999]));
        assert!(edges_valid(&E));
        assert!(!edges_valid(&[90, 90, 105, 110]));
        assert!(!edges_valid(&[0, 95, 105, 110]));
    }
}
