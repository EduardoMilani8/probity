use {
    anchor_lang::{
        prelude::{Clock, Pubkey},
        solana_program::{instruction::Instruction, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    litesvm::LiteSVM,
    probity::{ForecastArgs, Round, RoundStatus, Scoreboard},
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

const MIN_LEAD: i64 = 3_600;

struct Env {
    svm: LiteSVM,
    authority: Keypair,
    config: Pubkey,
    asset: Pubkey,
    scoreboard: Pubkey,
    pyth_feed: Pubkey,
    sb_feed: Pubkey,
}

fn pda(seeds: &[&[u8]]) -> Pubkey {
    Pubkey::find_program_address(seeds, &probity::id()).0
}

fn send(svm: &mut LiteSVM, ix: Instruction, signer: &Keypair) -> Result<(), String> {
    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&signer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[signer]).unwrap();
    svm.send_transaction(tx).map(|_| ()).map_err(|e| format!("{:?}", e.err))
}

fn setup() -> Env {
    let mut svm = LiteSVM::new();
    let bytes = include_bytes!(concat!(env!("CARGO_TARGET_TMPDIR"), "/../deploy/probity.so"));
    svm.add_program(probity::id(), bytes).unwrap();
    let authority = Keypair::new();
    svm.airdrop(&authority.pubkey(), 10_000_000_000).unwrap();

    let config = pda(&[probity::CONFIG_SEED]);
    let asset = pda(&[probity::ASSET_SEED, b"SOL"]);
    let scoreboard = pda(&[probity::SCORE_SEED, asset.as_ref()]);
    let pyth_feed = Pubkey::new_unique();
    let sb_feed = Pubkey::new_unique();

    let ix = Instruction::new_with_bytes(
        probity::id(),
        &probity::instruction::Initialize { max_divergence_bps: 50, min_lead_secs: MIN_LEAD }.data(),
        probity::accounts::Initialize { authority: authority.pubkey(), config, system_program: system_program::ID }
            .to_account_metas(None),
    );
    send(&mut svm, ix, &authority).expect("initialize");

    let ix = Instruction::new_with_bytes(
        probity::id(),
        &probity::instruction::AddAsset {
            symbol: "SOL".into(),
            pyth_feed,
            switchboard_feed: sb_feed,
        }
        .data(),
        probity::accounts::AddAsset {
            authority: authority.pubkey(),
            config,
            asset,
            scoreboard,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );
    send(&mut svm, ix, &authority).expect("add_asset");

    Env { svm, authority, config, asset, scoreboard, pyth_feed, sb_feed }
}

pub fn now(svm: &LiteSVM) -> i64 {
    svm.get_sysvar::<Clock>().unix_timestamp
}

pub fn args(close_ts: i64) -> ForecastArgs {
    ForecastArgs {
        close_ts,
        open_price: 18_000_000_000, // $180.00000000 with expo -8
        price_expo: -8,
        edges: [16_600_000_000, 17_300_000_000, 18_700_000_000, 19_500_000_000],
        probs_base: [230, 1_360, 6_820, 1_360, 230],
        probs_adjusted: [400, 1_500, 6_200, 1_500, 400],
        ai_class: 2,
    }
}

fn publish(env: &mut Env, signer: &Keypair, a: ForecastArgs) -> (Pubkey, Result<(), String>) {
    let round = pda(&[probity::ROUND_SEED, env.asset.as_ref(), &a.close_ts.to_le_bytes()]);
    let ix = Instruction::new_with_bytes(
        probity::id(),
        &probity::instruction::PublishForecast { args: a }.data(),
        probity::accounts::PublishForecast {
            authority: signer.pubkey(),
            config: env.config,
            asset: env.asset,
            round,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );
    (round, send(&mut env.svm, ix, signer))
}

fn read<T: AccountDeserialize>(svm: &LiteSVM, key: &Pubkey) -> T {
    let acc = svm.get_account(key).unwrap();
    T::try_deserialize(&mut acc.data.as_slice()).unwrap()
}

#[test]
fn publishes_forecast_and_stores_it() {
    let mut env = setup();
    let close = now(&env.svm) + 2 * MIN_LEAD;
    let authority = env.authority.insecure_clone();
    let (round, res) = publish(&mut env, &authority, args(close));
    res.expect("publish");

    let r: Round = read(&env.svm, &round);
    assert_eq!(r.asset, env.asset);
    assert_eq!(r.close_ts, close);
    assert_eq!(r.status, RoundStatus::Open);
    assert_eq!(r.probs_base, [230, 1_360, 6_820, 1_360, 230]);
    assert_eq!(r.ai_class, 2);

    let s: Scoreboard = read(&env.svm, &env.scoreboard);
    assert_eq!(s.resolved_rounds, 0);
}

#[test]
fn cannot_publish_twice_for_same_close() {
    let mut env = setup();
    let close = now(&env.svm) + 2 * MIN_LEAD;
    let authority = env.authority.insecure_clone();
    publish(&mut env, &authority, args(close)).1.expect("first publish");
    env.svm.expire_blockhash();
    let mut changed = args(close);
    changed.probs_base = [2_000; 5];
    assert!(publish(&mut env, &authority, changed).1.is_err(), "forecast must be immutable");
}

#[test]
fn rejects_late_forecast() {
    let mut env = setup();
    let close = now(&env.svm) + MIN_LEAD - 1;
    let authority = env.authority.insecure_clone();
    assert!(publish(&mut env, &authority, args(close)).1.is_err());
}

#[test]
fn rejects_probabilities_not_summing_to_100_percent() {
    let mut env = setup();
    let mut a = args(now(&env.svm) + 2 * MIN_LEAD);
    a.probs_adjusted = [2_000, 2_000, 2_000, 2_000, 1_999];
    let authority = env.authority.insecure_clone();
    assert!(publish(&mut env, &authority, a).1.is_err());
}

#[test]
fn rejects_non_authority() {
    let mut env = setup();
    let intruder = Keypair::new();
    env.svm.airdrop(&intruder.pubkey(), 1_000_000_000).unwrap();
    let close = now(&env.svm) + 2 * MIN_LEAD;
    assert!(publish(&mut env, &intruder, args(close)).1.is_err());
}

// ---------------------------------------------------------------- resolve

use probity::oracles::{fixtures, PYTH_RECEIVER_ID, SWITCHBOARD_DEVNET_ID};
use solana_account::Account;

/// $ price with 8 decimals, matching `args()`.
fn usd(dollars: f64) -> i64 {
    (dollars * 1e8).round() as i64
}

fn put(svm: &mut LiteSVM, key: Pubkey, owner: Pubkey, data: Vec<u8>) {
    let acc = Account { lamports: 1_000_000_000, data, owner, executable: false, rent_epoch: 0 };
    svm.set_account(key, acc).unwrap();
}

/// Publishes a round, then moves the clock 30 s past its close.
fn round_at_close(env: &mut Env) -> (Pubkey, i64) {
    let close = now(&env.svm) + 2 * MIN_LEAD;
    let authority = env.authority.insecure_clone();
    let (round, res) = publish(env, &authority, args(close));
    res.expect("publish");
    let mut clock: Clock = env.svm.get_sysvar();
    clock.unix_timestamp = close + 30;
    clock.slot += 10_000;
    env.svm.set_sysvar(&clock);
    env.svm.expire_blockhash();
    (round, close)
}

/// Writes oracle accounts with the given prices (USD), published right after `close`.
fn set_oracles(env: &mut Env, close: i64, pyth_usd: f64, sb_usd: f64) {
    let slot = env.svm.get_sysvar::<Clock>().slot;
    let (pyth, sb) = (env.pyth_feed, env.sb_feed);
    put(&mut env.svm, pyth, PYTH_RECEIVER_ID, fixtures::pyth_account(usd(pyth_usd), -8, close + 10, true));
    let sb_value = usd(sb_usd) as i128 * 10i128.pow(10); // 1e-8 -> 1e-18
    put(&mut env.svm, sb, SWITCHBOARD_DEVNET_ID, fixtures::switchboard_account(sb_value, slot));
}

fn resolve(env: &mut Env, signer: &Keypair, round: Pubkey, attested_price: Option<u64>) -> Result<(), String> {
    let ix = Instruction::new_with_bytes(
        probity::id(),
        &probity::instruction::Resolve { attested_price }.data(),
        probity::accounts::Resolve {
            caller: signer.pubkey(),
            config: env.config,
            asset: env.asset,
            round,
            scoreboard: env.scoreboard,
            pyth_price: env.pyth_feed,
            switchboard_feed: env.sb_feed,
        }
        .to_account_metas(None),
    );
    send(&mut env.svm, ix, signer)
}

#[test]
fn resolves_when_oracles_agree_and_scores_both_forecasts() {
    let mut env = setup();
    let (round, close) = round_at_close(&mut env);
    set_oracles(&mut env, close, 181.00, 181.20); // 11 bps apart, middle band
    let anyone = Keypair::new();
    env.svm.airdrop(&anyone.pubkey(), 1_000_000_000).unwrap();
    resolve(&mut env, &anyone, round, None).expect("resolve");

    let r: Round = read(&env.svm, &round);
    assert_eq!(r.status, RoundStatus::Resolved);
    assert_eq!(r.final_price, 18_110_000_000); // median of 2 = average
    assert_eq!(r.winning_band, 2);

    let s: Scoreboard = read(&env.svm, &env.scoreboard);
    let a = args(close);
    assert_eq!(s.resolved_rounds, 1);
    assert_eq!(s.brier_base_sum, probity::scoring::brier_bps2(&a.probs_base, 2));
    assert_eq!(s.brier_adjusted_sum, probity::scoring::brier_bps2(&a.probs_adjusted, 2));
}

#[test]
fn disputes_when_oracles_disagree() {
    let mut env = setup();
    let (round, close) = round_at_close(&mut env);
    set_oracles(&mut env, close, 181.00, 185.00); // ~221 bps > 50 bps limit
    let authority = env.authority.insecure_clone();
    resolve(&mut env, &authority, round, None).expect("resolve");

    let r: Round = read(&env.svm, &round);
    assert_eq!(r.status, RoundStatus::Disputed);
    let s: Scoreboard = read(&env.svm, &env.scoreboard);
    assert_eq!((s.resolved_rounds, s.disputed_rounds), (0, 1));
}

#[test]
fn cannot_resolve_twice() {
    let mut env = setup();
    let (round, close) = round_at_close(&mut env);
    set_oracles(&mut env, close, 181.00, 181.10);
    let authority = env.authority.insecure_clone();
    resolve(&mut env, &authority, round, None).expect("first resolve");
    env.svm.expire_blockhash();
    assert!(resolve(&mut env, &authority, round, None).is_err());
}

#[test]
fn rejects_resolve_before_close() {
    let mut env = setup();
    let close = now(&env.svm) + 2 * MIN_LEAD;
    let authority = env.authority.insecure_clone();
    let (round, res) = publish(&mut env, &authority, args(close));
    res.expect("publish");
    set_oracles(&mut env, close, 181.00, 181.10);
    assert!(resolve(&mut env, &authority, round, None).is_err());
}

#[test]
fn rejects_fake_pyth_account() {
    let mut env = setup();
    let (round, close) = round_at_close(&mut env);
    set_oracles(&mut env, close, 181.00, 181.10);
    // Same bytes, but owned by an impostor program.
    let pyth = env.pyth_feed;
    put(&mut env.svm, pyth, Pubkey::new_unique(), fixtures::pyth_account(usd(181.0), -8, close + 10, true));
    let authority = env.authority.insecure_clone();
    assert!(resolve(&mut env, &authority, round, None).is_err());
}

#[test]
fn rejects_price_published_before_close() {
    let mut env = setup();
    let (round, close) = round_at_close(&mut env);
    set_oracles(&mut env, close, 181.00, 181.10);
    let pyth = env.pyth_feed;
    put(&mut env.svm, pyth, PYTH_RECEIVER_ID, fixtures::pyth_account(usd(181.0), -8, close - 60, true));
    let authority = env.authority.insecure_clone();
    assert!(resolve(&mut env, &authority, round, None).is_err());
}

#[test]
fn only_authority_can_add_attested_price() {
    let mut env = setup();
    let (round, close) = round_at_close(&mut env);
    set_oracles(&mut env, close, 181.00, 181.20);
    let stranger = Keypair::new();
    env.svm.airdrop(&stranger.pubkey(), 1_000_000_000).unwrap();
    assert!(resolve(&mut env, &stranger, round, Some(18_115_000_000)).is_err());

    let authority = env.authority.insecure_clone();
    resolve(&mut env, &authority, round, Some(18_115_000_000)).expect("authority resolve");
    let r: Round = read(&env.svm, &round);
    assert_eq!(r.final_price, 18_115_000_000); // median of 3
}

/// Like the devnet today: Pyth is fresh, the Switchboard feed hasn't been cranked in ages.
fn set_oracles_stale_switchboard(env: &mut Env, close: i64, pyth_usd: f64) {
    set_oracles(env, close, pyth_usd, pyth_usd);
    let sb = env.sb_feed;
    put(&mut env.svm, sb, SWITCHBOARD_DEVNET_ID, fixtures::switchboard_account(usd(pyth_usd) as i128 * 10i128.pow(10), 1));
}

#[test]
fn stale_switchboard_is_skipped_and_attested_price_is_second_source() {
    let mut env = setup();
    let (round, close) = round_at_close(&mut env);
    set_oracles_stale_switchboard(&mut env, close, 181.00);
    let authority = env.authority.insecure_clone();
    resolve(&mut env, &authority, round, Some(18_120_000_000)).expect("resolve");

    let r: Round = read(&env.svm, &round);
    assert_eq!(r.status, RoundStatus::Resolved);
    assert_eq!(r.final_price, 18_110_000_000); // median(Pyth 181.00, attested 181.20)
    let s: Scoreboard = read(&env.svm, &env.scoreboard);
    assert_eq!(s.resolved_rounds, 1);
}

#[test]
fn pyth_alone_is_not_enough() {
    let mut env = setup();
    let (round, close) = round_at_close(&mut env);
    set_oracles_stale_switchboard(&mut env, close, 181.00);
    let authority = env.authority.insecure_clone();
    let err = resolve(&mut env, &authority, round, None).unwrap_err();
    let code = u32::from(probity::error::ProbityError::NotEnoughSources);
    assert!(err.contains(&format!("Custom({code})")), "{err}");
    let r: Round = read(&env.svm, &round);
    assert_eq!(r.status, RoundStatus::Open); // still settleable with a second source
}

#[test]
fn attested_price_far_from_pyth_disputes_the_round() {
    let mut env = setup();
    let (round, close) = round_at_close(&mut env);
    set_oracles_stale_switchboard(&mut env, close, 181.00);
    let authority = env.authority.insecure_clone();
    resolve(&mut env, &authority, round, Some(18_300_000_000)).expect("resolve"); // ~110 bps off
    let r: Round = read(&env.svm, &round);
    assert_eq!(r.status, RoundStatus::Disputed);
}
