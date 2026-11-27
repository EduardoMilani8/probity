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
    #[msg("Oracle account data is malformed")]
    InvalidOracleAccount,
    #[msg("Pyth update is not fully verified")]
    OracleNotFullyVerified,
    #[msg("Oracle price is zero, negative or out of range")]
    InvalidOraclePrice,
    #[msg("Oracle account is not owned by the oracle program")]
    WrongOracleOwner,
    #[msg("Oracle account is not the feed registered for this asset")]
    WrongOracleFeed,
    #[msg("Round is not open")]
    RoundNotOpen,
    #[msg("Round cannot be resolved before its close time")]
    TooEarlyToResolve,
    #[msg("Oracle price is not from the close window")]
    StalePrice,
    #[msg("Only the authority may supply an attested price")]
    AttestedPriceNotAllowed,
    #[msg("Need at least two independent price sources to settle")]
    NotEnoughSources,
}
