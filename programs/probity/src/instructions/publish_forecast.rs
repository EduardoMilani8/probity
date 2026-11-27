use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::ProbityError,
    scoring::{edges_valid, sums_to_total},
    state::{Asset, Config, Round, RoundStatus},
};

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct ForecastArgs {
    pub close_ts: i64,
    pub open_price: u64,
    pub price_expo: i32,
    pub edges: [u64; EDGES],
    pub probs_base: [u16; BANDS],
    pub probs_adjusted: [u16; BANDS],
    pub ai_class: u8,
}

#[derive(Accounts)]
#[instruction(args: ForecastArgs)]
pub struct PublishForecast<'info> {
    #[account(mut, address = config.authority @ ProbityError::Unauthorized)]
    pub authority: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,
    #[account(seeds = [ASSET_SEED, asset.symbol.as_bytes()], bump = asset.bump)]
    pub asset: Account<'info, Asset>,
    /// `init` makes the round write-once: a second publish for the same
    /// asset and close time fails because the account already exists.
    #[account(
        init,
        payer = authority,
        space = 8 + Round::INIT_SPACE,
        seeds = [ROUND_SEED, asset.key().as_ref(), &args.close_ts.to_le_bytes()],
        bump
    )]
    pub round: Account<'info, Round>,
    pub system_program: Program<'info, System>,
}

#[event]
pub struct ForecastPublished {
    pub round: Pubkey,
    pub asset: Pubkey,
    pub close_ts: i64,
    pub published_at: i64,
    pub probs_base: [u16; BANDS],
    pub probs_adjusted: [u16; BANDS],
    pub ai_class: u8,
}

pub fn handle_publish_forecast(ctx: Context<PublishForecast>, args: ForecastArgs) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    require!(
        now.saturating_add(ctx.accounts.config.min_lead_secs) <= args.close_ts,
        ProbityError::TooLateToPublish
    );
    require!(args.open_price > 0, ProbityError::InvalidPrice);
    require!(edges_valid(&args.edges), ProbityError::InvalidEdges);
    require!(
        sums_to_total(&args.probs_base) && sums_to_total(&args.probs_adjusted),
        ProbityError::ProbabilitiesDontSum
    );
    require!(args.ai_class <= MAX_AI_CLASS, ProbityError::InvalidAiClass);

    let round = &mut ctx.accounts.round;
    round.asset = ctx.accounts.asset.key();
    round.close_ts = args.close_ts;
    round.published_at = now;
    round.open_price = args.open_price;
    round.price_expo = args.price_expo;
    round.edges = args.edges;
    round.probs_base = args.probs_base;
    round.probs_adjusted = args.probs_adjusted;
    round.ai_class = args.ai_class;
    round.status = RoundStatus::Open;
    round.bump = ctx.bumps.round;

    emit!(ForecastPublished {
        round: round.key(),
        asset: round.asset,
        close_ts: round.close_ts,
        published_at: now,
        probs_base: round.probs_base,
        probs_adjusted: round.probs_adjusted,
        ai_class: round.ai_class,
    });
    Ok(())
}
