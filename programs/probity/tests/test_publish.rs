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
            pyth_feed: Pubkey::new_unique(),
            switchboard_feed: Pubkey::new_unique(),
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

    Env { svm, authority, config, asset, scoreboard }
}

fn now(svm: &LiteSVM) -> i64 {
    svm.get_sysvar::<Clock>().unix_timestamp
}

fn args(close_ts: i64) -> ForecastArgs {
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
