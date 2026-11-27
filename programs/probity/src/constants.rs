use anchor_lang::prelude::*;

#[constant]
pub const CONFIG_SEED: &[u8] = b"config";
#[constant]
pub const ASSET_SEED: &[u8] = b"asset";
#[constant]
pub const ROUND_SEED: &[u8] = b"round";
#[constant]
pub const SCORE_SEED: &[u8] = b"score";

/// Number of price bands per forecast.
pub const BANDS: usize = 5;
/// Edges between bands (always BANDS - 1). Separate constant because
/// `#[derive(InitSpace)]` misreads arithmetic in array lengths.
pub const EDGES: usize = 4;
/// Band probabilities are basis points and must sum to exactly this.
pub const BPS_TOTAL: u16 = 10_000;
/// Longest asset symbol accepted (e.g. "SOL", "BTC", "ETH").
pub const MAX_SYMBOL_LEN: usize = 10;
/// Highest AI risk class: 0 = AI off, 1 = calm, 2 = agitated, 3 = critical.
pub const MAX_AI_CLASS: u8 = 3;

/// Pyth price must be published within this many seconds after the close.
pub const PRICE_WINDOW_SECS: i64 = 300;
/// After this many seconds past the close, a round can only end as disputed
/// (the oracles no longer hold the closing price).
pub const RESOLVE_WINDOW_SECS: i64 = 600;
/// Max age of the Switchboard result, in slots (~400 ms each, so ~5 min).
pub const SWITCHBOARD_MAX_STALE_SLOTS: u64 = 750;
