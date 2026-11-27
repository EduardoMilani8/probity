//! Minimal readers for Pyth and Switchboard price accounts.
//!
//! We parse the raw bytes instead of depending on the oracle SDK crates, which
//! pin older `anchor-lang` versions than the 1.2.x this program uses. Each
//! reader checks the account discriminator and length; the caller must also
//! check the account OWNER (the oracle program) and the account ADDRESS (the
//! feed registered for the asset), otherwise anyone could pass a fake account.

use anchor_lang::prelude::*;

use crate::error::ProbityError;

/// Pyth Solana Receiver program (same address on mainnet and devnet).
pub const PYTH_RECEIVER_ID: Pubkey = pubkey!("rec5EKMGg6MxZYaMdyBfgwp4d5rB9T1VQH5pJv5LtFJ");
/// Switchboard On-Demand programs.
pub const SWITCHBOARD_MAINNET_ID: Pubkey = pubkey!("SBondMDrcV3K4kxZR1HNVT7osZxAHVHgYXL5Ze1oMUv");
pub const SWITCHBOARD_DEVNET_ID: Pubkey = pubkey!("Aio4gaXjXzJNVLtzwtNVmSqGKpANtXhybbkhtAC94ji2");

/// sha256("account:PriceUpdateV2")[..8]
pub const PYTH_PRICE_UPDATE_DISC: [u8; 8] = [34, 241, 35, 99, 157, 126, 244, 205];
/// PullFeedAccountData discriminator, from the Switchboard SDK.
pub const SWITCHBOARD_FEED_DISC: [u8; 8] = [196, 27, 108, 196, 10, 215, 219, 40];

/// Switchboard values are fixed-point with 18 decimals.
pub const SWITCHBOARD_PRECISION: i32 = 18;

// PriceUpdateV2 = disc(8) | write_authority(32) | verification_level(1 or 2) | PriceFeedMessage | posted_slot
// VerificationLevel (borsh): Partial { num_signatures: u8 } = [0, n] | Full = [1]
const PYTH_LEVEL_OFFSET: usize = 8 + 32;
const PYTH_LEVEL_FULL: u8 = 1;
// PriceFeedMessage = feed_id(32) | price i64 | conf u64 | exponent i32 | publish_time i64 | ...
const PYTH_MSG_LEN: usize = 32 + 8 + 8 + 4 + 8 + 8 + 8 + 8;

// PullFeedAccountData (repr(C), no implicit padding): 32 submissions x 64 bytes,
// then header fields; CurrentResult starts 2256 bytes into the struct.
const SB_RESULT_OFFSET: usize = 8 + 2256;
const SB_RESULT_VALUE: usize = SB_RESULT_OFFSET; // i128
const SB_RESULT_SLOT: usize = SB_RESULT_OFFSET + 104; // u64
const SB_MIN_LEN: usize = SB_RESULT_SLOT + 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PythPrice {
    pub price: i64,
    pub expo: i32,
    pub publish_time: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwitchboardPrice {
    /// Scaled by 10^-18.
    pub value: i128,
    pub slot: u64,
}

fn read<const N: usize>(data: &[u8], at: usize) -> Result<[u8; N]> {
    data.get(at..at + N)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| error!(ProbityError::InvalidOracleAccount))
}

/// Parse a Pyth PriceUpdateV2. Only fully verified updates are accepted.
pub fn parse_pyth(data: &[u8]) -> Result<PythPrice> {
    require!(data.get(..8) == Some(&PYTH_PRICE_UPDATE_DISC[..]), ProbityError::InvalidOracleAccount);
    let level = read::<1>(data, PYTH_LEVEL_OFFSET)?[0];
    require!(level == PYTH_LEVEL_FULL, ProbityError::OracleNotFullyVerified);
    let msg = PYTH_LEVEL_OFFSET + 1;
    require!(data.len() >= msg + PYTH_MSG_LEN, ProbityError::InvalidOracleAccount);
    Ok(PythPrice {
        price: i64::from_le_bytes(read(data, msg + 32)?),
        expo: i32::from_le_bytes(read(data, msg + 48)?),
        publish_time: i64::from_le_bytes(read(data, msg + 52)?),
    })
}

/// Parse the current result of a Switchboard On-Demand pull feed.
pub fn parse_switchboard(data: &[u8]) -> Result<SwitchboardPrice> {
    require!(data.get(..8) == Some(&SWITCHBOARD_FEED_DISC[..]), ProbityError::InvalidOracleAccount);
    require!(data.len() >= SB_MIN_LEN, ProbityError::InvalidOracleAccount);
    Ok(SwitchboardPrice {
        value: i128::from_le_bytes(read(data, SB_RESULT_VALUE)?),
        slot: u64::from_le_bytes(read(data, SB_RESULT_SLOT)?),
    })
}

/// Re-scale a positive fixed-point number from 10^from_expo to 10^to_expo.
pub fn rescale(value: i128, from_expo: i32, to_expo: i32) -> Result<u64> {
    require!(value > 0, ProbityError::InvalidOraclePrice);
    let shift = from_expo - to_expo;
    let pow = 10i128
        .checked_pow(shift.unsigned_abs())
        .ok_or_else(|| error!(ProbityError::InvalidOraclePrice))?;
    let scaled = if shift >= 0 { value.checked_mul(pow) } else { Some(value / pow) };
    scaled
        .and_then(|v| u64::try_from(v).ok())
        .filter(|&v| v > 0)
        .ok_or_else(|| error!(ProbityError::InvalidOraclePrice))
}

/// Test helpers that build oracle account bytes; also used by integration tests.
pub mod fixtures {
    use super::*;

    pub fn pyth_account(price: i64, expo: i32, publish_time: i64, full: bool) -> Vec<u8> {
        let mut d = PYTH_PRICE_UPDATE_DISC.to_vec();
        d.extend([0u8; 32]); // write_authority
        if full {
            d.push(PYTH_LEVEL_FULL);
        } else {
            d.extend([0u8, 3]);
        }
        d.extend([7u8; 32]); // feed_id
        d.extend(price.to_le_bytes());
        d.extend(0u64.to_le_bytes()); // conf
        d.extend(expo.to_le_bytes());
        d.extend(publish_time.to_le_bytes());
        d.extend([0u8; 8 * 3]); // prev_publish_time, ema_price, ema_conf
        d.extend(0u64.to_le_bytes()); // posted_slot
        d
    }

    pub fn switchboard_account(value: i128, slot: u64) -> Vec<u8> {
        let mut d = vec![0u8; SB_MIN_LEN + 1024];
        d[..8].copy_from_slice(&SWITCHBOARD_FEED_DISC);
        d[SB_RESULT_VALUE..SB_RESULT_VALUE + 16].copy_from_slice(&value.to_le_bytes());
        d[SB_RESULT_SLOT..SB_RESULT_SLOT + 8].copy_from_slice(&slot.to_le_bytes());
        d
    }
}

#[cfg(test)]
mod tests {
    use super::{fixtures::*, *};

    #[test]
    fn parses_pyth_full_update() {
        let p = parse_pyth(&pyth_account(18_012_345_678, -8, 1_700_000_000, true)).unwrap();
        assert_eq!(p, PythPrice { price: 18_012_345_678, expo: -8, publish_time: 1_700_000_000 });
    }

    #[test]
    fn rejects_partial_pyth_update() {
        assert!(parse_pyth(&pyth_account(1, -8, 0, false)).is_err());
    }

    #[test]
    fn rejects_wrong_discriminator() {
        let mut d = pyth_account(1, -8, 0, true);
        d[0] ^= 1;
        assert!(parse_pyth(&d).is_err());
        assert!(parse_switchboard(&d).is_err());
    }

    #[test]
    fn parses_switchboard_result() {
        let v: i128 = 180_123_456_789_000_000_000; // 180.123456789 * 10^18
        let s = parse_switchboard(&switchboard_account(v, 42)).unwrap();
        assert_eq!(s, SwitchboardPrice { value: v, slot: 42 });
    }

    #[test]
    fn rescales_between_exponents() {
        // Switchboard 1e-18 -> Pyth-style 1e-8
        assert_eq!(rescale(180_123_456_789_000_000_000, -18, -8).unwrap(), 18_012_345_678);
        assert_eq!(rescale(180, -5, -8).unwrap(), 180_000);
        assert!(rescale(-1, -8, -8).is_err());
    }
}
