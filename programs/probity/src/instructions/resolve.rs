use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::ProbityError,
    oracles::{self, PYTH_RECEIVER_ID, SWITCHBOARD_DEVNET_ID, SWITCHBOARD_MAINNET_ID},
    scoring::{band_index, brier_bps2, median, spread_bps},
    state::{Asset, Config, Round, RoundStatus, Scoreboard},
};

#[derive(Accounts)]
pub struct Resolve<'info> {
    /// Anyone can settle a round; only the authority may add a DEX price.
    pub caller: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,
    #[account(seeds = [ASSET_SEED, asset.symbol.as_bytes()], bump = asset.bump)]
    pub asset: Account<'info, Asset>,
    #[account(
        mut,
        seeds = [ROUND_SEED, asset.key().as_ref(), &round.close_ts.to_le_bytes()],
        bump = round.bump,
        has_one = asset,
    )]
    pub round: Account<'info, Round>,
    #[account(mut, seeds = [SCORE_SEED, asset.key().as_ref()], bump = scoreboard.bump)]
    pub scoreboard: Account<'info, Scoreboard>,
    /// CHECK: owner and address are verified in the handler, bytes parsed by `oracles`.
    #[account(
        address = asset.pyth_feed @ ProbityError::WrongOracleFeed,
        owner = PYTH_RECEIVER_ID @ ProbityError::WrongOracleOwner,
    )]
    pub pyth_price: UncheckedAccount<'info>,
    /// CHECK: owner and address are verified in the handler, bytes parsed by `oracles`.
    #[account(address = asset.switchboard_feed @ ProbityError::WrongOracleFeed)]
    pub switchboard_feed: UncheckedAccount<'info>,
}

#[event]
pub struct RoundResolved {
    pub round: Pubkey,
    pub status: RoundStatus,
    pub pyth_price: u64,
    pub switchboard_price: u64,
    pub dex_price: Option<u64>,
    pub final_price: u64,
    pub spread_bps: u64,
    pub winning_band: u8,
    pub brier_base: u64,
    pub brier_adjusted: u64,
}

pub fn handle_resolve(ctx: Context<Resolve>, dex_price: Option<u64>) -> Result<()> {
    let clock = Clock::get()?;
    let round = &mut ctx.accounts.round;
    require!(round.status == RoundStatus::Open, ProbityError::RoundNotOpen);
    require!(clock.unix_timestamp >= round.close_ts, ProbityError::TooEarlyToResolve);
    if dex_price.is_some() {
        require_keys_eq!(
            ctx.accounts.caller.key(),
            ctx.accounts.config.authority,
            ProbityError::DexPriceNotAllowed
        );
    }

    let board = &mut ctx.accounts.scoreboard;

    // Too late: the oracles have moved on, the closing price can't be proven.
    if clock.unix_timestamp > round.close_ts + RESOLVE_WINDOW_SECS {
        round.status = RoundStatus::Disputed;
        board.disputed_rounds += 1;
        emit!(RoundResolved {
            round: round.key(),
            status: round.status,
            pyth_price: 0,
            switchboard_price: 0,
            dex_price,
            final_price: 0,
            spread_bps: 0,
            winning_band: 0,
            brier_base: 0,
            brier_adjusted: 0,
        });
        return Ok(());
    }

    // Pyth: published inside [close, close + window].
    let pyth = oracles::parse_pyth(&ctx.accounts.pyth_price.try_borrow_data()?)?;
    require!(
        pyth.publish_time >= round.close_ts && pyth.publish_time <= round.close_ts + PRICE_WINDOW_SECS,
        ProbityError::StalePrice
    );
    let pyth_price = oracles::rescale(pyth.price as i128, pyth.expo, round.price_expo)?;

    // Switchboard: owned by the On-Demand program, result recent.
    let sb_owner = *ctx.accounts.switchboard_feed.owner;
    require!(
        sb_owner == SWITCHBOARD_DEVNET_ID || sb_owner == SWITCHBOARD_MAINNET_ID,
        ProbityError::WrongOracleOwner
    );
    let sb = oracles::parse_switchboard(&ctx.accounts.switchboard_feed.try_borrow_data()?)?;
    require!(
        sb.slot > 0 && clock.slot.saturating_sub(sb.slot) <= SWITCHBOARD_MAX_STALE_SLOTS,
        ProbityError::StalePrice
    );
    let sb_price = oracles::rescale(sb.value, -oracles::SWITCHBOARD_PRECISION, round.price_expo)?;

    // Median of the sources; disputed if they disagree too much.
    let mut prices = vec![pyth_price, sb_price];
    if let Some(p) = dex_price {
        require!(p > 0, ProbityError::InvalidOraclePrice);
        prices.push(p);
    }
    let spread = spread_bps(&prices);
    let final_price = median(&mut prices);

    let (status, band, brier_base, brier_adjusted) =
        if spread > ctx.accounts.config.max_divergence_bps as u64 {
            board.disputed_rounds += 1;
            (RoundStatus::Disputed, 0, 0, 0)
        } else {
            let band = band_index(final_price, &round.edges);
            let base = brier_bps2(&round.probs_base, band);
            let adjusted = brier_bps2(&round.probs_adjusted, band);
            board.resolved_rounds += 1;
            board.brier_base_sum += base;
            board.brier_adjusted_sum += adjusted;
            (RoundStatus::Resolved, band, base, adjusted)
        };

    round.status = status;
    round.final_price = final_price;
    round.winning_band = band;

    emit!(RoundResolved {
        round: round.key(),
        status,
        pyth_price,
        switchboard_price: sb_price,
        dex_price,
        final_price,
        spread_bps: spread,
        winning_band: band,
        brier_base,
        brier_adjusted,
    });
    Ok(())
}
