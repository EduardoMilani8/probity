use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::ProbityError,
    state::{Asset, Config, Scoreboard},
};

#[derive(Accounts)]
#[instruction(symbol: String)]
pub struct AddAsset<'info> {
    #[account(mut, address = config.authority @ ProbityError::Unauthorized)]
    pub authority: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,
    #[account(
        init,
        payer = authority,
        space = 8 + Asset::INIT_SPACE,
        seeds = [ASSET_SEED, symbol.as_bytes()],
        bump
    )]
    pub asset: Account<'info, Asset>,
    #[account(
        init,
        payer = authority,
        space = 8 + Scoreboard::INIT_SPACE,
        seeds = [SCORE_SEED, asset.key().as_ref()],
        bump
    )]
    pub scoreboard: Account<'info, Scoreboard>,
    pub system_program: Program<'info, System>,
}

pub fn handle_add_asset(
    ctx: Context<AddAsset>,
    symbol: String,
    pyth_feed: Pubkey,
    switchboard_feed: Pubkey,
) -> Result<()> {
    require!(
        !symbol.is_empty() && symbol.len() <= MAX_SYMBOL_LEN,
        ProbityError::InvalidSymbol
    );

    let asset = &mut ctx.accounts.asset;
    asset.symbol = symbol;
    asset.pyth_feed = pyth_feed;
    asset.switchboard_feed = switchboard_feed;
    asset.bump = ctx.bumps.asset;

    let scoreboard = &mut ctx.accounts.scoreboard;
    scoreboard.asset = asset.key();
    scoreboard.bump = ctx.bumps.scoreboard;
    Ok(())
}
