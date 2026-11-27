use anchor_lang::prelude::*;

use crate::constants::*;

/// Global settings, one per program.
#[account]
#[derive(InitSpace)]
pub struct Config {
    /// Only this key can register assets and publish forecasts.
    pub authority: Pubkey,
    /// Max spread between price sources before a round is marked disputed.
    pub max_divergence_bps: u16,
    /// Forecasts must be published at least this many seconds before close.
    pub min_lead_secs: i64,
    pub bump: u8,
}

/// A tracked asset and the oracle feeds used to settle it.
#[account]
#[derive(InitSpace)]
pub struct Asset {
    #[max_len(MAX_SYMBOL_LEN)]
    pub symbol: String,
    pub pyth_feed: Pubkey,
    pub switchboard_feed: Pubkey,
    pub bump: u8,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace, Debug)]
pub enum RoundStatus {
    Open,
    Resolved,
    Disputed,
}

/// One forecast for one asset and one close time. Immutable once published,
/// except for the settlement fields written by `resolve`.
#[account]
#[derive(InitSpace)]
pub struct Round {
    pub asset: Pubkey,
    pub close_ts: i64,
    pub published_at: i64,
    /// Prices are integers scaled by 10^price_expo (same convention as Pyth).
    pub open_price: u64,
    pub price_expo: i32,
    /// Four edges split the price line into five bands.
    pub edges: [u64; EDGES],
    /// Pure statistical forecast, basis points per band.
    pub probs_base: [u16; BANDS],
    /// Forecast after the AI risk adjustment (equals base when AI is off).
    pub probs_adjusted: [u16; BANDS],
    pub ai_class: u8,
    pub status: RoundStatus,
    // Settlement, filled by `resolve`.
    pub final_price: u64,
    pub winning_band: u8,
    pub bump: u8,
}

/// Running track record of one asset.
#[account]
#[derive(InitSpace)]
pub struct Scoreboard {
    pub asset: Pubkey,
    pub resolved_rounds: u32,
    pub disputed_rounds: u32,
    /// Sum of per-round Brier scores in bps² (divide by 10^8 for the 0..2 scale).
    pub brier_base_sum: u64,
    pub brier_adjusted_sum: u64,
    pub bump: u8,
}
