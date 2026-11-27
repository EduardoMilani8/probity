use anchor_lang::prelude::*;

#[error_code]
pub enum ProbityError {
    #[msg("Only the configured authority can do this")]
    Unauthorized,
    #[msg("Band probabilities must sum to exactly 10,000 basis points")]
    ProbabilitiesDontSum,
    #[msg("Band edges must be strictly increasing and positive")]
    InvalidEdges,
    #[msg("Forecast published too close to (or after) the close")]
    TooLateToPublish,
    #[msg("AI class must be between 0 and 3")]
    InvalidAiClass,
    #[msg("Asset symbol is empty or too long")]
    InvalidSymbol,
    #[msg("Opening price must be positive")]
    InvalidPrice,
}
