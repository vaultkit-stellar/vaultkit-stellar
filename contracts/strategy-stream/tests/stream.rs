use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    Address, Env,
};
use vaultkit_strategy_stream::{StreamStrategy, StreamStrategyClient};

const DAY: u64 = 86_400;

struct T<'a> {
    env: Env,
    vault: Address,
    sponsor: Address,
    token: TokenClient<'a>,
    s: StreamStrategyClient<'a>,
}

fn setup() -> T<'static> {
    let env: &'static Env = Box::leak(Box::new(Env::default()));
    env.mock_all_auths();
    env.ledger().set_timestamp(1_000_000);
    let issuer = Address::generate(env);
    let sac = env.register_stellar_asset_contract_v2(issuer);
    let asset = sac.address();
    let vault = Address::generate(env);
    let sponsor = Address::generate(env);
    StellarAssetClient::new(env, &asset).mint(&sponsor, &1_000_0000000);
    StellarAssetClient::new(env, &asset).mint(&vault, &1_000_0000000);
    let id = env.register(
        StreamStrategy,
        (vault.clone(), asset.clone(), sponsor.clone()),
    );
    T {
        env: env.clone(),
        vault,
        sponsor,
        token: TokenClient::new(env, &asset),
        s: StreamStrategyClient::new(env, &id),
    }
}

fn at(t: &T, ts: u64) {
    t.env.ledger().set_timestamp(ts);
}

#[test]
fn releases_linearly() {
    let t = setup();
    t.s.fund(&100_0000000, &(1_000_000 + 10 * DAY));
    assert_eq!(t.s.total_value(&t.vault), 0);
    at(&t, 1_000_000 + DAY);
    assert_eq!(t.s.total_value(&t.vault), 10_0000000);
    at(&t, 1_000_000 + 5 * DAY);
    assert_eq!(t.s.total_value(&t.vault), 50_0000000);
    at(&t, 1_000_000 + 20 * DAY);
    assert_eq!(t.s.total_value(&t.vault), 100_0000000);
    let info = t.s.info();
    assert_eq!(info.unreleased, 0);
    assert_eq!(info.total_funded, 100_0000000);
}

#[test]
fn value_never_runs_ahead_of_schedule() {
    let t = setup();
    // 7 units over 3 seconds: released amount must round down.
    t.s.fund(&7, &(1_000_000 + 3));
    at(&t, 1_000_001);
    assert_eq!(t.s.total_value(&t.vault), 2); // 7/3 = 2.33 -> 2
    at(&t, 1_000_002);
    assert_eq!(t.s.total_value(&t.vault), 4); // 4.67 -> 4
}

#[test]
fn refund_carries_over_unreleased() {
    let t = setup();
    t.s.fund(&100_0000000, &(1_000_000 + 10 * DAY));
    at(&t, 1_000_000 + 5 * DAY);
    // 50 released, 50 carried into a new 10-day stream with 50 more.
    t.s.fund(&50_0000000, &(1_000_000 + 15 * DAY));
    let st = t.s.stream();
    assert_eq!(st.amount, 100_0000000);
    assert_eq!(st.start, 1_000_000 + 5 * DAY);
    assert_eq!(t.s.total_value(&t.vault), 50_0000000);
    at(&t, 1_000_000 + 10 * DAY);
    assert_eq!(t.s.total_value(&t.vault), 100_0000000);
    at(&t, 1_000_000 + 15 * DAY);
    assert_eq!(t.s.total_value(&t.vault), 150_0000000);
}

#[test]
fn only_sponsor_funds() {
    let t = setup();
    t.s.fund(&1, &(1_000_000 + DAY));
    assert_eq!(t.env.auths()[0].0, t.sponsor);
    t.env.set_auths(&[]);
    assert!(t.s.try_fund(&1, &(1_000_000 + DAY)).is_err());
}

#[test]
fn rejects_bad_funding() {
    let t = setup();
    assert!(t.s.try_fund(&0, &(1_000_000 + DAY)).is_err());
    assert!(t.s.try_fund(&1, &1_000_000).is_err());
    assert!(t.s.try_fund(&1, &(1_000_000 + 6 * 365 * DAY)).is_err());
}

#[test]
fn vault_deposit_and_withdraw() {
    let t = setup();
    t.token.transfer(&t.vault, &t.s.address, &500_0000000);
    t.s.deposit(&t.vault, &500_0000000);
    assert_eq!(t.s.total_value(&t.vault), 500_0000000);
    assert_eq!(t.s.max_withdraw(&t.vault), 500_0000000);
    t.s.fund(&10_0000000, &(1_000_000 + DAY));
    at(&t, 1_000_000 + DAY / 2);
    assert_eq!(t.s.total_value(&t.vault), 505_0000000);
    // Cannot withdraw unreleased rewards.
    assert!(t.s.try_withdraw(&t.vault, &505_0000001, &t.vault).is_err());
    t.s.withdraw(&t.vault, &505_0000000, &t.vault);
    assert_eq!(t.s.total_value(&t.vault), 0);
    assert_eq!(t.s.info().principal, 0);
    assert_eq!(t.token.balance(&t.s.address), 5_0000000);
}
