//! Behaviour of the vault without a strategy: SEP-56 flows, events, caps,
//! pausing, permissions and the donation attack.

mod common;

use common::*;
use soroban_sdk::{
    symbol_short, testutils::Address as _, Address, IntoVal, String, Symbol, TryFromVal, Val,
};
use vaultkit_vault::{VaultContract, VaultError};

#[test]
fn constructor_sets_metadata() {
    let s = setup(3);
    assert_eq!(s.vault.decimals(), 7 + 3);
    assert_eq!(s.vault.name(), String::from_str(&s.env, "VaultKit XLM"));
    assert_eq!(s.vault.symbol(), String::from_str(&s.env, "vkXLM"));
    assert_eq!(s.vault.query_asset(), s.asset);
    assert_eq!(s.vault.admin(), s.admin);
    assert_eq!(s.vault.manager(), s.admin);
    assert_eq!(s.vault.decimals_offset(), 3);
    assert_eq!(s.vault.strategy_delay(), 24 * 60 * 60);
    assert_eq!(s.vault.min_idle_bps(), 1_000);
    assert_eq!(s.vault.total_assets(), 0);
    assert_eq!(s.vault.total_supply(), 0);
    assert_eq!(s.vault.snapshot_count(), 1);
}

#[test]
#[should_panic(expected = "Error(Contract, #409)")]
fn constructor_rejects_offset_above_10() {
    let env = new_env();
    let admin = Address::generate(&env);
    let (asset, _, _) = new_asset(&env);
    deploy_vault(&env, &admin, &asset, 11, i128::MAX);
}

#[test]
#[should_panic(expected = "Error(Contract, #1000)")]
fn constructor_rejects_zero_cap() {
    let env = new_env();
    let admin = Address::generate(&env);
    let (asset, _, _) = new_asset(&env);
    let _ = env.register(
        VaultContract,
        (
            admin,
            asset,
            String::from_str(&env, "v"),
            String::from_str(&env, "v"),
            0u32,
            0i128,
        ),
    );
}

#[test]
fn deposit_mint_withdraw_redeem_round_trip() {
    let s = setup(0);
    let alice = s.user(1_000_0000000);

    let shares = s.deposit(&alice, 100_0000000);
    assert_eq!(shares, 100_0000000);
    assert_eq!(s.vault.balance(&alice), shares);
    assert_eq!(s.vault.total_assets(), 100_0000000);

    let cost = s.vault.mint(&50_0000000, &alice, &alice, &alice);
    assert_eq!(cost, 50_0000000);

    let burned = s.vault.withdraw(&30_0000000, &alice, &alice, &alice);
    assert_eq!(burned, 30_0000000);

    let paid = s
        .vault
        .redeem(&s.vault.balance(&alice), &alice, &alice, &alice);
    assert_eq!(paid, 120_0000000);
    assert_eq!(s.token.balance(&alice), 1_000_0000000);
    assert_eq!(s.vault.total_supply(), 0);
}

#[test]
fn previews_equal_results() {
    let s = setup(2);
    let alice = s.user(1_000_000_0000000);
    let bob = s.user(1_000_000_0000000);
    s.deposit(&alice, 777_0000001);
    // Donation makes the price non-trivial.
    s.token.transfer(&bob, &s.vault.address, &123_4567891);

    let p = s.vault.preview_deposit(&10_0000003);
    assert_eq!(s.vault.deposit(&10_0000003, &bob, &bob, &bob), p);
    let p = s.vault.preview_mint(&99_999);
    assert_eq!(s.vault.mint(&99_999, &bob, &bob, &bob), p);
    let p = s.vault.preview_withdraw(&5_0000007);
    assert_eq!(s.vault.withdraw(&5_0000007, &bob, &bob, &bob), p);
    let p = s.vault.preview_redeem(&12_345);
    assert_eq!(s.vault.redeem(&12_345, &bob, &bob, &bob), p);
}

#[test]
fn deposit_emits_sep56_event() {
    let s = setup(0);
    let alice = s.user(10_0000000);
    let bob = Address::generate(&s.env);
    s.vault.deposit(&10_0000000, &bob, &alice, &alice);
    let ours = events_of(&s.env, &s.vault.address);
    let (topics, _) = ours.last().expect("event").clone();
    assert_eq!(topics.len(), 4);
    let name = Symbol::try_from_val(&s.env, &topics[0]).unwrap();
    assert_eq!(name, symbol_short!("deposit"));
    let operator = Address::try_from_val(&s.env, &topics[1]).unwrap();
    let from = Address::try_from_val(&s.env, &topics[2]).unwrap();
    let receiver = Address::try_from_val(&s.env, &topics[3]).unwrap();
    assert_eq!((operator, from, receiver), (alice.clone(), alice, bob));
}

#[test]
fn withdraw_emits_sep56_event() {
    let s = setup(0);
    let alice = s.user(10_0000000);
    let carol = Address::generate(&s.env);
    s.deposit(&alice, 10_0000000);
    s.vault.withdraw(&4_0000000, &carol, &alice, &alice);
    let (topics, _) = events_of(&s.env, &s.vault.address).last().unwrap().clone();
    let name = Symbol::try_from_val(&s.env, &topics[0]).unwrap();
    assert_eq!(name, Symbol::new(&s.env, "withdraw"));
    // topics: operator, receiver, owner
    let receiver = Address::try_from_val(&s.env, &topics[2]).unwrap();
    let owner = Address::try_from_val(&s.env, &topics[3]).unwrap();
    assert_eq!((receiver, owner), (carol, alice));
}

#[test]
fn operator_deposit_uses_allowance() {
    let s = setup(0);
    let alice = s.user(10_0000000);
    let op = Address::generate(&s.env);
    // Without allowance, the asset transfer fails.
    assert!(s
        .vault
        .try_deposit(&1_0000000, &alice, &alice, &op)
        .is_err());
    s.token.approve(&alice, &op, &5_0000000, &1000);
    s.vault.deposit(&5_0000000, &alice, &alice, &op);
    assert_eq!(s.vault.balance(&alice), 5_0000000);
    assert_eq!(s.token.allowance(&alice, &op), 0);
}

#[test]
fn operator_withdraw_spends_share_allowance() {
    let s = setup(0);
    let alice = s.user(10_0000000);
    let op = Address::generate(&s.env);
    s.deposit(&alice, 10_0000000);
    assert!(s.vault.try_withdraw(&1_0000000, &op, &alice, &op).is_err());
    s.vault.approve(&alice, &op, &3_0000000, &1000);
    s.vault.withdraw(&3_0000000, &op, &alice, &op);
    assert_eq!(s.token.balance(&op), 3_0000000);
    assert_eq!(s.vault.allowance(&alice, &op), 0);
}

#[test]
fn deposit_cap_limits_deposits() {
    let s = setup(0);
    s.vault.set_deposit_cap(&100_0000000);
    let alice = s.user(1_000_0000000);
    assert_eq!(s.vault.max_deposit(&alice), 100_0000000);
    s.deposit(&alice, 60_0000000);
    assert_eq!(s.vault.max_deposit(&alice), 40_0000000);
    let max_mint = s.vault.max_mint(&alice);
    assert!(s.vault.preview_mint(&max_mint) <= 40_0000000);
    assert_eq!(
        s.vault.try_deposit(&40_0000001, &alice, &alice, &alice),
        Err(Ok(VaultError::ExceededMaxDeposit.into()))
    );
    assert_eq!(
        s.vault.try_mint(&(max_mint + 1), &alice, &alice, &alice),
        Err(Ok(VaultError::ExceededMaxMint.into()))
    );
    s.deposit(&alice, 40_0000000);
    assert_eq!(s.vault.max_deposit(&alice), 0);
    assert_eq!(
        s.vault.try_set_deposit_cap(&0),
        Err(Ok(VaultError::InvalidCap.into()))
    );
}

#[test]
fn pause_blocks_deposits_not_withdrawals() {
    let s = setup(0);
    let alice = s.user(100_0000000);
    s.deposit(&alice, 50_0000000);
    s.vault.pause_deposits(&true);
    assert!(s.vault.deposits_paused());
    assert_eq!(s.vault.max_deposit(&alice), 0);
    assert_eq!(s.vault.max_mint(&alice), 0);
    assert_eq!(
        s.vault.try_deposit(&1, &alice, &alice, &alice),
        Err(Ok(VaultError::ExceededMaxDeposit.into()))
    );
    assert_eq!(
        s.vault.try_mint(&1, &alice, &alice, &alice),
        Err(Ok(VaultError::ExceededMaxMint.into()))
    );
    // Withdrawals and redemptions still work.
    assert_eq!(s.vault.max_withdraw(&alice), 50_0000000);
    s.vault.withdraw(&20_0000000, &alice, &alice, &alice);
    s.vault
        .redeem(&s.vault.balance(&alice), &alice, &alice, &alice);
    assert_eq!(s.token.balance(&alice), 100_0000000);
    s.vault.pause_deposits(&false);
    s.deposit(&alice, 1_0000000);
}

#[test]
fn zero_share_deposit_rejected() {
    let s = setup(0);
    let alice = s.user(1_000_0000000);
    let bob = s.user(10);
    s.deposit(&alice, 1);
    s.token.transfer(&alice, &s.vault.address, &100_0000000);
    assert_eq!(
        s.vault.try_deposit(&10, &bob, &bob, &bob),
        Err(Ok(VaultError::ZeroShares.into()))
    );
    // max_redeem reports 0 when shares are worth nothing.
    let dust = Address::generate(&s.env);
    assert_eq!(s.vault.max_redeem(&dust), 0);
}

#[test]
fn share_token_is_sep41() {
    let s = setup(0);
    let alice = s.user(10_0000000);
    let bob = Address::generate(&s.env);
    s.deposit(&alice, 10_0000000);
    s.vault.transfer(
        &alice,
        soroban_sdk::MuxedAddress::from(bob.clone()),
        &4_0000000,
    );
    assert_eq!(s.vault.balance(&bob), 4_0000000);
    s.vault.approve(&bob, &alice, &1_0000000, &500);
    s.vault.transfer_from(&alice, &bob, &alice, &1_0000000);
    assert_eq!(s.vault.balance(&alice), 7_0000000);
    // Burning shares donates their value to everyone else.
    s.vault.burn(&bob, &3_0000000);
    assert_eq!(s.vault.total_supply(), 7_0000000);
    assert_eq!(s.vault.max_withdraw(&alice), 10_0000000 - 1);
}

// ---------------------------------------------------------------- permissions

fn assert_only(s: &Setup, who: &Address) {
    let auths = s.env.auths();
    assert_eq!(auths.len(), 1, "expected exactly one authorizer");
    assert_eq!(auths[0].0, *who);
}

#[test]
fn admin_functions_require_admin() {
    let s = setup(0);
    let m = Address::generate(&s.env);

    s.vault.set_deposit_cap(&5);
    assert_only(&s, &s.admin);
    s.vault.pause_deposits(&true);
    assert_only(&s, &s.admin);
    s.vault.pause_deposits(&false);
    s.vault.set_manager(&m);
    assert_only(&s, &s.admin);
    s.vault.set_min_idle_bps(&500);
    assert_only(&s, &s.admin);
    s.vault.set_strategy_delay(&(48 * 3600));
    assert_only(&s, &s.admin);
    s.vault.propose_strategy(&None);
    assert_only(&s, &s.admin);
    s.vault.cancel_strategy();
    assert_only(&s, &s.admin);
    s.vault.emergency_exit();
    assert_only(&s, &s.admin);
    s.vault.end_emergency();
    assert_only(&s, &s.admin);
    s.vault.propose_admin(&m);
    assert_only(&s, &s.admin);
    s.vault.accept_admin();
    assert_only(&s, &m);
    assert_eq!(s.vault.admin(), m);

    // With no authorization at all, every admin function fails.
    s.env.set_auths(&[]);
    assert!(s.vault.try_set_deposit_cap(&5).is_err());
    assert!(s.vault.try_pause_deposits(&true).is_err());
    assert!(s.vault.try_set_manager(&m).is_err());
    assert!(s.vault.try_set_min_idle_bps(&1).is_err());
    assert!(s.vault.try_set_strategy_delay(&(72 * 3600)).is_err());
    assert!(s.vault.try_propose_strategy(&None).is_err());
    assert!(s.vault.try_emergency_exit().is_err());
    assert!(s.vault.try_propose_admin(&m).is_err());
    s.env.mock_all_auths();
}

#[test]
fn manager_functions_require_manager() {
    let s = setup(0);
    let m = Address::generate(&s.env);
    s.vault.set_manager(&m);
    // No strategy: the call fails on NoStrategy after the auth check, and the
    // recorded authorizer is the manager.
    assert_eq!(
        s.vault.try_invest(&1),
        Err(Ok(VaultError::NoStrategy.into()))
    );
    s.env.set_auths(&[]);
    assert!(s.vault.try_invest(&1).is_err());
    assert!(s.vault.try_divest(&1).is_err());
    s.env.mock_all_auths();
}

#[test]
fn deposit_requires_operator_auth() {
    let s = setup(0);
    let alice = s.user(10_0000000);
    s.vault.deposit(&1_0000000, &alice, &alice, &alice);
    let auths = s.env.auths();
    assert_eq!(auths[0].0, alice);
    s.env.set_auths(&[]);
    assert!(s.vault.try_deposit(&1, &alice, &alice, &alice).is_err());
    assert!(s.vault.try_withdraw(&1, &alice, &alice, &alice).is_err());
    s.env.mock_all_auths();
}

#[test]
fn sync_is_public_and_records_snapshots() {
    let s = setup(0);
    let alice = s.user(100_0000000);
    s.deposit(&alice, 100_0000000);
    s.env.set_auths(&[]);
    // Deposits are not gains.
    assert_eq!(s.vault.sync(), 100_0000000);
    s.env.mock_all_auths();
    s.advance(2 * 3600);
    s.token.transfer(&alice, &s.vault.address, &0);
    s.vault.sync();
    let snaps = s.vault.snapshots(&0, &10);
    assert!(snaps.len() >= 2);
    assert_eq!(snaps.last().unwrap().total_assets, 100_0000000);
}

#[test]
fn snapshots_are_a_bounded_ring() {
    let s = setup(0);
    for _ in 0..300 {
        s.advance(3601);
        s.vault.sync();
    }
    assert_eq!(s.vault.snapshot_count(), 256);
    let all = s.vault.snapshots(&0, &1000);
    assert_eq!(all.len(), 256);
    for w in 0..all.len() - 1 {
        assert!(all.get(w).unwrap().timestamp < all.get(w + 1).unwrap().timestamp);
    }
    // Frequent syncs replace the latest snapshot instead of adding one.
    s.vault.sync();
    s.vault.sync();
    assert_eq!(s.vault.snapshot_count(), 256);
}

#[test]
fn strategy_delay_can_only_grow() {
    let s = setup(0);
    assert_eq!(
        s.vault.try_set_strategy_delay(&3600),
        Err(Ok(VaultError::InvalidDelay.into()))
    );
    assert_eq!(
        s.vault.try_set_strategy_delay(&(31 * 24 * 3600)),
        Err(Ok(VaultError::InvalidDelay.into()))
    );
    s.vault.set_strategy_delay(&(2 * 24 * 3600));
    assert_eq!(s.vault.strategy_delay(), 2 * 24 * 3600);
}

#[test]
fn invalid_bps_rejected() {
    let s = setup(0);
    assert_eq!(
        s.vault.try_set_min_idle_bps(&10_001),
        Err(Ok(VaultError::InvalidBps.into()))
    );
}

#[test]
fn vault_info_reports_state() {
    let s = setup(1);
    let alice = s.user(10_0000000);
    s.deposit(&alice, 10_0000000);
    let info = s.vault.vault_info();
    assert_eq!(info.total_assets, 10_0000000);
    assert_eq!(info.idle, 10_0000000);
    assert_eq!(info.invested, 0);
    assert_eq!(info.liquidity, 10_0000000);
    assert_eq!(info.decimals, 8);
    assert!(!info.has_pending_strategy);
    assert_eq!(info.strategy, None);
}

// ---------------------------------------------------------------- donation attack

/// Attacker deposits `seed`, donates `donation`, victim deposits `victim`,
/// attacker redeems. Returns the attacker's profit (negative = loss), or None
/// if the victim's deposit was rejected (zero shares).
fn donation_attack(offset: u32, seed: i128, donation: i128, victim_amount: i128) -> Option<i128> {
    let s = setup(offset);
    let attacker = s.user(seed + donation);
    let victim = s.user(victim_amount);
    let start = s.token.balance(&attacker);

    s.deposit(&attacker, seed);
    s.token.transfer(&attacker, &s.vault.address, &donation);
    let res = s
        .vault
        .try_deposit(&victim_amount, &victim, &victim, &victim);
    match res {
        Ok(Ok(_)) => {}
        Err(Ok(e)) => {
            assert_eq!(e, VaultError::ZeroShares.into());
            return None;
        }
        other => panic!("unexpected {other:?}"),
    }
    let shares = s.vault.balance(&attacker);
    s.vault.redeem(&shares, &attacker, &attacker, &attacker);
    Some(s.token.balance(&attacker) - start)
}

#[test]
fn donation_attack_loses_money_more_with_offset() {
    let victim = 1_000_0000000; // 1,000 tokens
    let mut compared = 0;
    for donation in [
        1i128,
        1_000,
        1_0000000,
        100_0000000,
        500_0000000,
        999_9999999,
        1_000_0000000,
    ] {
        let p0 = donation_attack(0, 1, donation, victim);
        let p3 = donation_attack(3, 1, donation, victim);
        if let Some(p) = p0 {
            assert!(p <= 0, "offset 0, donation {donation}: attacker profit {p}");
        }
        if let Some(p) = p3 {
            assert!(p <= 0, "offset 3, donation {donation}: attacker profit {p}");
        }
        if let (Some(a), Some(b)) = (p0, p3) {
            assert!(
                b <= a,
                "donation {donation}: offset 3 loss {b} smaller than offset 0 loss {a}"
            );
            compared += 1;
        }
    }
    assert!(compared >= 5);
    // A donation equal to the victim's deposit: the attacker loses a third of
    // it at offset 0 and about half of it at offset 3.
    let a = donation_attack(0, 1, victim, victim).unwrap();
    let b = donation_attack(3, 1, victim, victim).unwrap();
    assert!(a < -(victim / 4), "offset 0 loss {a}");
    assert!(b < -(victim * 4 / 10), "offset 3 loss {b}");
    assert!(b < a);
}

#[test]
fn donation_large_enough_to_zero_victim_is_rejected() {
    // At offset 0 a donation 10x the victim's deposit would round the
    // victim's shares to zero; the vault refuses instead of taking the funds.
    assert_eq!(donation_attack(0, 1, 10_000_0000000, 1_000_0000000), None);
}

#[test]
fn convert_functions_match_spec_formulas() {
    let s = setup(2);
    let alice = s.user(1_000_0000000);
    s.deposit(&alice, 300_0000000);
    s.token.transfer(&alice, &s.vault.address, &17_0000000);
    let supply = s.vault.total_supply();
    let total = s.vault.total_assets();
    let a: i128 = 123_4567891;
    assert_eq!(
        s.vault.convert_to_shares(&a),
        a * (supply + 100) / (total + 1)
    );
    assert_eq!(
        s.vault.convert_to_assets(&a),
        a * (total + 1) / (supply + 100)
    );
    let v: Val = a.into_val(&s.env);
    let _ = v;
}
