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
