pub mod constants;
pub mod error;
pub mod instructions;
pub mod oracles;
pub mod scoring;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use state::*;

declare_id!("GwMJ3wXrmUSmcg3rKdkNPXJ1DCcxpn2Z1Uqp9ZAvEnob");

#[program]
pub mod probity {
    use super::*;

    /// One-time setup: who publishes, dispute threshold, minimum lead time.
    pub fn initialize(
        ctx: Context<Initialize>,
        max_divergence_bps: u16,
        min_lead_secs: i64,
    ) -> Result<()> {
        crate::instructions::initialize::handle_initialize(ctx, max_divergence_bps, min_lead_secs)
    }

    /// Register an asset (e.g. "SOL") with its oracle feeds and an empty scoreboard.
    pub fn add_asset(
        ctx: Context<AddAsset>,
        symbol: String,
        pyth_feed: Pubkey,
        switchboard_feed: Pubkey,
    ) -> Result<()> {
        crate::instructions::add_asset::handle_add_asset(ctx, symbol, pyth_feed, switchboard_feed)
    }

    /// Write a forecast on-chain before the close. Cannot be edited afterwards.
    pub fn publish_forecast(ctx: Context<PublishForecast>, args: ForecastArgs) -> Result<()> {
        crate::instructions::publish_forecast::handle_publish_forecast(ctx, args)
    }

    /// Settle a round after the close: reads Pyth, Switchboard when its feed is
    /// fresh, and an optional exchange price attested by the authority; needs
    /// at least two sources, takes the median, scores the forecast or marks it
    /// disputed. Anyone can call it.
    pub fn resolve(ctx: Context<Resolve>, attested_price: Option<u64>) -> Result<()> {
        crate::instructions::resolve::handle_resolve(ctx, attested_price)
    }
}
