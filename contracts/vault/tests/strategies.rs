//! Strategies: gains, partial and total losses, illiquidity, delayed strategy
//! changes and emergency exit.

mod common;

use common::*;
use soroban_sdk::{testutils::Address as _, Address};
use vaultkit_strategy_lossy::{LossyStrategy, LossyStrategyClient};
use vaultkit_strategy_stream::{StreamStrategy, StreamStrategyClient};
use vaultkit_vault::VaultError;

const DAY: u64 = 24 * 60 * 60;

fn stream_strategy<'a>(s: &Setup<'a>, sponsor: &Address) -> StreamStrategyClient<'a> {
    let id = s.env.register(
        StreamStrategy,
        (s.vault.address.clone(), s.asset.clone(), sponsor.clone()),
    );
    StreamStrategyClient::new(&s.env, &id)
}

fn lossy_strategy<'a>(s: &Setup<'a>, controller: &Address) -> LossyStrategyClient<'a> {
    let id = s.env.register(
        LossyStrategy,
        (s.vault.address.clone(), s.asset.clone(), controller.clone()),
    );
    LossyStrategyClient::new(&s.env, &id)
}

/// Attaches a strategy while the vault is empty (no delay needed).
fn attach(s: &Setup, strategy: &Address) {
    s.vault.propose_strategy(&Some(strategy.clone()));
    s.vault.accept_strategy();
    assert_eq!(s.vault.strategy(), Some(strategy.clone()));
}

#[test]
fn stream_gain_lets_depositor_withdraw_more() {
    let s = setup(0);
    let sponsor = s.user(100_0000000);
    let strat = stream_strategy(&s, &sponsor);
    attach(&s, &strat.address);

    let alice = s.user(1_000_0000000);
    s.deposit(&alice, 1_000_0000000);
    s.vault.invest(&900_0000000);
    assert_eq!(s.vault.idle_assets(), 100_0000000);
    assert_eq!(s.vault.invested_assets(), 900_0000000);
    assert_eq!(s.vault.total_assets(), 1_000_0000000);

    let now = s.env.ledger().timestamp();
    strat.fund(&100_0000000, &(now + 10 * DAY));
    // Funding alone does not change the value: rewards are not released yet.
    assert_eq!(s.vault.total_assets(), 1_000_0000000);

    s.advance(5 * DAY);
    assert_eq!(s.vault.total_assets(), 1_050_0000000);
    s.vault.sync();

    s.advance(10 * DAY);
    assert_eq!(s.vault.total_assets(), 1_100_0000000);

    let max = s.vault.max_withdraw(&alice);
    let shares = s.vault.balance(&alice);
    let preview = s.vault.preview_redeem(&shares);
    assert_eq!(max, preview);
    let paid = s.vault.redeem(&shares, &alice, &alice, &alice);
    assert_eq!(paid, preview);
    assert!(
        s.token.balance(&alice) > 1_000_0000000,
        "withdrew {}",
        s.token.balance(&alice)
    );
    // Rounding keeps at most one unit in the vault.
    assert!(s.token.balance(&alice) >= 1_100_0000000 - 1);
}

#[test]
fn sync_reports_gain_and_loss() {
    let s = setup(0);
    let ctl = Address::generate(&s.env);
    let strat = lossy_strategy(&s, &ctl);
    attach(&s, &strat.address);
    let alice = s.user(1_000_0000000);
    s.deposit(&alice, 1_000_0000000);
    s.vault.invest(&500_0000000);

    s.sac.mint(&strat.address, &20_0000000); // gain
    s.vault.sync();
    let names = event_names(&s.env, &s.vault.address);
    assert!(names.contains(&"synced".to_string()));
    let (_, data) = events_of(&s.env, &s.vault.address).last().unwrap().clone();
    let m: soroban_sdk::Map<soroban_sdk::Symbol, i128> =
        soroban_sdk::TryFromVal::try_from_val(&s.env, &data).unwrap();
    assert_eq!(
        m.get(soroban_sdk::Symbol::new(&s.env, "gain")),
        Some(20_0000000)
    );
    assert_eq!(m.get(soroban_sdk::Symbol::new(&s.env, "loss")), Some(0));

    strat.lose(&70_0000000);
    s.vault.sync();
    let (_, data) = events_of(&s.env, &s.vault.address).last().unwrap().clone();
    let m: soroban_sdk::Map<soroban_sdk::Symbol, i128> =
        soroban_sdk::TryFromVal::try_from_val(&s.env, &data).unwrap();
    assert_eq!(m.get(soroban_sdk::Symbol::new(&s.env, "gain")), Some(0));
    assert_eq!(
        m.get(soroban_sdk::Symbol::new(&s.env, "loss")),
        Some(70_0000000)
    );
    assert_eq!(s.vault.last_reported_assets(), 950_0000000);
}

#[test]
fn partial_loss_is_shared_equally() {
    let s = setup(3);
    let ctl = Address::generate(&s.env);
    let strat = lossy_strategy(&s, &ctl);
    attach(&s, &strat.address);
    let alice = s.user(600_0000000);
    let bob = s.user(400_0000000);
    s.deposit(&alice, 600_0000000);
    s.deposit(&bob, 400_0000000);
    s.vault.invest(&800_0000000);

    // Strategy loses 25% of what it holds = 200 of 1000 total (20%).
    strat.lose(&200_0000000);
    assert_eq!(s.vault.total_assets(), 800_0000000);

    let a = s.vault.max_withdraw(&alice);
    let b = s.vault.max_withdraw(&bob);
    // Each loses 20%, within rounding.
    assert!((480_0000000 - a).abs() <= 1, "alice {a}");
    assert!((320_0000000 - b).abs() <= 1, "bob {b}");

    // Both can still exit fully; the second exit pulls from the strategy.
    s.vault
        .redeem(&s.vault.balance(&alice), &alice, &alice, &alice);
    s.vault.redeem(&s.vault.balance(&bob), &bob, &bob, &bob);
    assert!((s.token.balance(&alice) - 480_0000000).abs() <= 1);
    assert!((s.token.balance(&bob) - 320_0000000).abs() <= 1);
    assert_eq!(s.vault.total_supply(), 0);
}

#[test]
fn total_loss_leaves_only_idle() {
    let s = setup(0);
    let ctl = Address::generate(&s.env);
    let strat = lossy_strategy(&s, &ctl);
    attach(&s, &strat.address);
    let alice = s.user(1_000_0000000);
    s.deposit(&alice, 1_000_0000000);
    s.vault.invest(&900_0000000);
    strat.lose(&900_0000000);

    assert_eq!(s.vault.total_assets(), 100_0000000);
    assert_eq!(s.vault.max_withdraw(&alice), 100_0000000);
    let shares = s.vault.balance(&alice);
    assert_eq!(s.vault.max_redeem(&alice), shares);
    s.vault.redeem(&shares, &alice, &alice, &alice);
    assert_eq!(s.token.balance(&alice), 100_0000000);
}

#[test]
fn illiquid_strategy_limits_max_withdraw() {
    let s = setup(0);
    let ctl = Address::generate(&s.env);
    let strat = lossy_strategy(&s, &ctl);
    attach(&s, &strat.address);
    let alice = s.user(1_000_0000000);
    s.deposit(&alice, 1_000_0000000);
    s.vault.invest(&900_0000000);

    strat.set_liquidity_limit(&Some(50_0000000));
    // Value is unchanged, but only idle + 50 can be paid.
    assert_eq!(s.vault.total_assets(), 1_000_0000000);
    assert_eq!(s.vault.available_liquidity(), 150_0000000);
    assert_eq!(s.vault.max_withdraw(&alice), 150_0000000);
    let max_redeem = s.vault.max_redeem(&alice);
    assert!(s.vault.preview_redeem(&max_redeem) <= 150_0000000);

    assert_eq!(
        s.vault.try_withdraw(&150_0000001, &alice, &alice, &alice),
        Err(Ok(VaultError::ExceededMaxWithdraw.into()))
    );
    assert_eq!(
        s.vault
            .try_redeem(&(max_redeem + 1), &alice, &alice, &alice),
        Err(Ok(VaultError::ExceededMaxRedeem.into()))
    );
    // Withdrawing exactly the maximum works and pulls 50 from the strategy.
    let p = s.vault.preview_withdraw(&150_0000000);
    assert_eq!(s.vault.withdraw(&150_0000000, &alice, &alice, &alice), p);
    assert_eq!(s.token.balance(&alice), 150_0000000);
    assert_eq!(s.vault.max_withdraw(&alice), 0);

    strat.set_liquidity_limit(&None);
    assert_eq!(s.vault.max_withdraw(&alice), 850_0000000);
}

#[test]
fn withdraw_pulls_shortfall_from_strategy() {
    let s = setup(0);
    let sponsor = s.user(0);
    let strat = stream_strategy(&s, &sponsor);
    attach(&s, &strat.address);
    let alice = s.user(1_000_0000000);
    s.deposit(&alice, 1_000_0000000);
    s.vault.invest(&900_0000000);
    s.vault.withdraw(&400_0000000, &alice, &alice, &alice);
    let names = event_names(&s.env, &s.vault.address);
    assert!(names.contains(&"divested".to_string()));
    assert!(names.contains(&"withdraw".to_string()));
    assert_eq!(s.vault.idle_assets(), 0);
    assert_eq!(s.vault.invested_assets(), 600_0000000);
}

#[test]
fn short_paying_strategy_is_caught() {
    let s = setup(0);
    let ctl = Address::generate(&s.env);
    let strat = lossy_strategy(&s, &ctl);
    attach(&s, &strat.address);
    let alice = s.user(1_000_0000000);
    s.deposit(&alice, 1_000_0000000);
    s.vault.invest(&900_0000000);
    strat.set_short_pay(&true);
    assert_eq!(
        s.vault.try_divest(&10_0000000),
        Err(Ok(VaultError::StrategyShortfall.into()))
    );
    assert_eq!(
        s.vault.try_withdraw(&500_0000000, &alice, &alice, &alice),
        Err(Ok(VaultError::StrategyShortfall.into()))
    );
}

#[test]
fn invest_keeps_minimum_idle() {
    let s = setup(0);
    let sponsor = s.user(0);
    let strat = stream_strategy(&s, &sponsor);
    attach(&s, &strat.address);
    let alice = s.user(1_000_0000000);
    s.deposit(&alice, 1_000_0000000);
    // Default minimum idle is 10%.
    assert_eq!(
        s.vault.try_invest(&900_0000001),
        Err(Ok(VaultError::IdleBelowMinimum.into()))
    );
    s.vault.invest(&900_0000000);
    assert_eq!(
        s.vault.try_invest(&1),
        Err(Ok(VaultError::IdleBelowMinimum.into()))
    );
    s.vault.set_min_idle_bps(&0);
    s.vault.invest(&100_0000000);
    assert_eq!(s.vault.idle_assets(), 0);
    assert_eq!(
        s.vault.try_invest(&0),
        Err(Ok(VaultError::InvalidAmount.into()))
    );
    s.vault.divest(&1_0000000);
    assert_eq!(s.vault.idle_assets(), 1_0000000);
}

#[test]
fn strategy_change_waits_for_delay() {
    let s = setup(0);
    let sponsor = s.user(0);
    let first = stream_strategy(&s, &sponsor);
    attach(&s, &first.address);
    let alice = s.user(1_000_0000000);
    s.deposit(&alice, 1_000_0000000);
    s.vault.invest(&500_0000000);

    let second = stream_strategy(&s, &sponsor);
    let eta = s.vault.propose_strategy(&Some(second.address.clone()));
    assert_eq!(eta, s.env.ledger().timestamp() + DAY);
    let info = s.vault.vault_info();
    assert!(info.has_pending_strategy);
    assert_eq!(info.pending_strategy, Some(second.address.clone()));
    assert_eq!(info.pending_strategy_eta, eta);

    assert_eq!(
        s.vault.try_accept_strategy(),
        Err(Ok(VaultError::StrategyDelayNotPassed.into()))
    );
    s.advance(DAY - 10);
    assert_eq!(
        s.vault.try_accept_strategy(),
        Err(Ok(VaultError::StrategyDelayNotPassed.into()))
    );
    // Depositors can leave during the delay.
    s.vault.withdraw(&100_0000000, &alice, &alice, &alice);

    s.advance(10);
    s.vault.accept_strategy();
    assert_eq!(s.vault.strategy(), Some(second.address.clone()));
    // Old strategy was emptied back to idle; value unchanged.
    assert_eq!(s.vault.invested_assets(), 0);
    assert_eq!(s.vault.total_assets(), 900_0000000);
    assert_eq!(s.vault.pending_strategy(), None);
}

#[test]
fn strategy_change_can_be_cancelled_and_removed() {
    let s = setup(0);
    let sponsor = s.user(0);
    let first = stream_strategy(&s, &sponsor);
    attach(&s, &first.address);
    let alice = s.user(100_0000000);
    s.deposit(&alice, 100_0000000);

    s.vault.propose_strategy(&None);
    s.vault.cancel_strategy();
    assert_eq!(
        s.vault.try_accept_strategy(),
        Err(Ok(VaultError::NoPendingStrategy.into()))
    );
    assert_eq!(
        s.vault.try_cancel_strategy(),
        Err(Ok(VaultError::NoPendingStrategy.into()))
    );
    s.vault.propose_strategy(&None);
    s.advance(DAY);
    s.vault.accept_strategy();
    assert_eq!(s.vault.strategy(), None);
}

#[test]
fn illiquid_old_strategy_blocks_change() {
    let s = setup(0);
    let ctl = Address::generate(&s.env);
    let first = lossy_strategy(&s, &ctl);
    attach(&s, &first.address);
    let alice = s.user(100_0000000);
    s.deposit(&alice, 100_0000000);
    s.vault.invest(&50_0000000);
    first.set_liquidity_limit(&Some(10_0000000));
    s.vault.propose_strategy(&None);
    s.advance(DAY);
    assert_eq!(
        s.vault.try_accept_strategy(),
        Err(Ok(VaultError::StrategyNotEmpty.into()))
    );
}

#[test]
fn strategy_asset_must_match() {
    let s = setup(0);
    let (other_asset, _, _) = new_asset(&s.env);
    let id = s.env.register(
        StreamStrategy,
        (s.vault.address.clone(), other_asset, s.admin.clone()),
    );
    assert_eq!(
        s.vault.try_propose_strategy(&Some(id)),
        Err(Ok(VaultError::StrategyAssetMismatch.into()))
    );
    assert_eq!(
        s.vault.try_propose_strategy(&Some(s.vault.address.clone())),
        Err(Ok(VaultError::InvalidStrategy.into()))
    );
}

#[test]
fn strategy_only_serves_its_vault() {
    let s = setup(0);
    let sponsor = s.user(0);
    let strat = stream_strategy(&s, &sponsor);
    let stranger = Address::generate(&s.env);
    assert!(strat.try_deposit(&stranger, &1).is_err());
    assert!(strat.try_withdraw(&stranger, &1, &stranger).is_err());
    assert_eq!(strat.total_value(&stranger), 0);
    // The vault's own address, without the vault's authorization, fails too.
    s.env.set_auths(&[]);
    assert!(strat.try_withdraw(&s.vault.address, &1, &stranger).is_err());
    s.env.mock_all_auths();
}

#[test]
fn emergency_exit_recovers_and_keeps_withdrawals_open() {
    let s = setup(0);
    let ctl = Address::generate(&s.env);
    let strat = lossy_strategy(&s, &ctl);
    attach(&s, &strat.address);
    let alice = s.user(1_000_0000000);
    s.deposit(&alice, 1_000_0000000);
    s.vault.invest(&900_0000000);
    strat.set_liquidity_limit(&Some(600_0000000));

    s.vault.emergency_exit();
    assert!(s.vault.emergency());
    assert!(s.vault.deposits_paused());
    assert_eq!(s.vault.idle_assets(), 700_0000000);
    assert_eq!(s.vault.invested_assets(), 300_0000000);
    assert_eq!(s.vault.max_deposit(&alice), 0);

    // Investing and resuming deposits are blocked.
    assert_eq!(
        s.vault.try_invest(&1),
        Err(Ok(VaultError::EmergencyActive.into()))
    );
    assert_eq!(
        s.vault.try_pause_deposits(&false),
        Err(Ok(VaultError::EmergencyActive.into()))
    );
    // Withdrawals work, limited by what can be paid.
    assert_eq!(s.vault.max_withdraw(&alice), 700_0000000);
    s.vault.withdraw(&700_0000000, &alice, &alice, &alice);

    s.vault.end_emergency();
    assert_eq!(
        s.vault.try_end_emergency(),
        Err(Ok(VaultError::NotInEmergency.into()))
    );
    assert!(s.vault.deposits_paused());
    s.vault.pause_deposits(&false);
    assert!(s.vault.max_deposit(&alice) > 0);
}

#[test]
fn previews_match_mid_stream() {
    let s = setup(2);
    let sponsor = s.user(77_0000000);
    let strat = stream_strategy(&s, &sponsor);
    attach(&s, &strat.address);
    let alice = s.user(10_000_0000000);
    let bob = s.user(10_000_0000000);
    s.deposit(&alice, 1_234_5678901);
    s.vault.invest(&1_000_0000000);
    let now = s.env.ledger().timestamp();
    strat.fund(&77_0000000, &(now + 7 * DAY + 13));
    for i in 0..20u64 {
        s.advance(DAY / 3 + i * 17);
        let amount = 1_0000000 + (i as i128) * 3_3333333;
        let p = s.vault.preview_deposit(&amount);
        assert_eq!(s.vault.deposit(&amount, &bob, &bob, &bob), p);
        let p = s.vault.preview_mint(&(amount / 2));
        assert_eq!(s.vault.mint(&(amount / 2), &bob, &bob, &bob), p);
        let p = s.vault.preview_withdraw(&(amount / 3));
        assert_eq!(s.vault.withdraw(&(amount / 3), &bob, &bob, &bob), p);
        let p = s.vault.preview_redeem(&(amount / 5));
        assert_eq!(s.vault.redeem(&(amount / 5), &bob, &bob, &bob), p);
    }
}

#[test]
fn manager_can_be_separate_from_admin() {
    let s = setup(0);
    let sponsor = s.user(0);
    let strat = stream_strategy(&s, &sponsor);
    attach(&s, &strat.address);
    let alice = s.user(100_0000000);
    s.deposit(&alice, 100_0000000);
    let m = Address::generate(&s.env);
    s.vault.set_manager(&m);
    s.vault.invest(&10_0000000);
    assert_eq!(s.env.auths()[0].0, m);
    s.vault.divest(&10_0000000);
    assert_eq!(s.env.auths()[0].0, m);
}
