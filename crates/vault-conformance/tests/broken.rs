//! Self-test: deliberately broken vaults must each be caught by the kit, and
//! the same vault without the bug must pass.

use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, token, Address, Env, MuxedAddress,
    String,
};
use stellar_tokens::{
    fungible::{
        total_supply::{
            decrease_total_supply, increase_total_supply, total_supply, FungibleTotalSupply,
            TotalSupply,
        },
        Base, Compose, FungibleToken, FungibleTokenError,
    },
    vault::{emit_deposit, emit_withdraw},
};
use vault_conformance::{Check, Kit};
use vault_math::{Rounding, VaultState};

/// Which bug the vault has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Bug {
    None = 0,
    /// deposit and preview_deposit round shares up.
    RoundsDepositUp = 1,
    /// withdraw and redeem skip authorization and allowance checks.
    MissingAuth = 2,
    /// the Deposit event swaps the `from` and `receiver` topics.
    WrongEvent = 3,
    /// deposit mints one share less than preview_deposit reports.
    PreviewMismatch = 4,
    /// classic vault without virtual shares and without a zero-share check.
    NoInflationGuard = 5,
}

#[contracttype]
enum Key {
    Asset,
    Bug,
}

#[contract]
pub struct BrokenVault;

fn bug(e: &Env) -> u32 {
    e.storage().instance().get(&Key::Bug).unwrap()
}

fn asset(e: &Env) -> Address {
    e.storage().instance().get(&Key::Asset).unwrap()
}

fn total(e: &Env) -> i128 {
    token::Client::new(e, &asset(e)).balance(&e.current_contract_address())
}

fn neg(e: &Env, x: i128) {
    if x < 0 {
        panic_with_error!(e, FungibleTokenError::LessThanZero);
    }
}

fn to_shares(e: &Env, a: i128, r: Rounding) -> i128 {
    neg(e, a);
    if bug(e) == Bug::NoInflationGuard as u32 {
        let (s, t) = (total_supply(e), total(e));
        if s == 0 || t == 0 {
            return a;
        }
        return vault_math::mul_div(a, s, t, r).unwrap();
    }
    VaultState::new(total_supply(e), total(e), 0)
        .to_shares(a, r)
        .unwrap()
}

fn to_assets(e: &Env, s: i128, r: Rounding) -> i128 {
    neg(e, s);
    if bug(e) == Bug::NoInflationGuard as u32 {
        let (sup, t) = (total_supply(e), total(e));
        if sup == 0 {
            return s;
        }
        return vault_math::mul_div(s, t, sup, r).unwrap();
    }
    VaultState::new(total_supply(e), total(e), 0)
        .to_assets(s, r)
        .unwrap()
}

fn pull(e: &Env, from: &Address, operator: &Address, assets: i128) {
    let t = token::Client::new(e, &asset(e));
    let me = e.current_contract_address();
    if from == operator {
        t.transfer(from, &me, &assets);
    } else {
        t.transfer_from(operator, from, &me, &assets);
    }
}

#[contractimpl]
impl BrokenVault {
    pub fn __constructor(e: &Env, asset: Address, bug: u32) {
        e.storage().instance().set(&Key::Asset, &asset);
        e.storage().instance().set(&Key::Bug, &bug);
        Base::set_metadata(
            e,
            7,
            String::from_str(e, "Broken"),
            String::from_str(e, "brk"),
        );
    }
    pub fn query_asset(e: &Env) -> Address {
        asset(e)
    }
    pub fn total_assets(e: &Env) -> i128 {
        total(e)
    }
    pub fn convert_to_shares(e: &Env, assets: i128) -> i128 {
        to_shares(e, assets, Rounding::Down)
    }
    pub fn convert_to_assets(e: &Env, shares: i128) -> i128 {
        to_assets(e, shares, Rounding::Down)
    }
    pub fn max_deposit(_e: &Env, _receiver: Address) -> i128 {
        i128::MAX
    }
    pub fn max_mint(_e: &Env, _receiver: Address) -> i128 {
        i128::MAX
    }
    pub fn max_withdraw(e: &Env, owner: Address) -> i128 {
        to_assets(e, Base::balance(e, &owner), Rounding::Down)
    }
    pub fn max_redeem(e: &Env, owner: Address) -> i128 {
        let b = Base::balance(e, &owner);
        if to_assets(e, b, Rounding::Down) == 0 {
            0
        } else {
            b
        }
    }
    pub fn preview_deposit(e: &Env, assets: i128) -> i128 {
        let r = if bug(e) == Bug::RoundsDepositUp as u32 {
            Rounding::Up
        } else {
            Rounding::Down
        };
        to_shares(e, assets, r)
    }
    pub fn preview_mint(e: &Env, shares: i128) -> i128 {
        to_assets(e, shares, Rounding::Up)
    }
    pub fn preview_withdraw(e: &Env, assets: i128) -> i128 {
        to_shares(e, assets, Rounding::Up)
    }
    pub fn preview_redeem(e: &Env, shares: i128) -> i128 {
        to_assets(e, shares, Rounding::Down)
    }

    pub fn deposit(
        e: &Env,
        assets: i128,
        receiver: Address,
        from: Address,
        operator: Address,
    ) -> i128 {
        operator.require_auth();
        neg(e, assets);
        let mut shares = Self::preview_deposit(e, assets);
        if bug(e) == Bug::PreviewMismatch as u32 && shares > 0 {
            shares -= 1;
        }
        if shares == 0 && assets > 0 && bug(e) != Bug::NoInflationGuard as u32 {
            panic_with_error!(e, FungibleTokenError::LessThanZero);
        }
        pull(e, &from, &operator, assets);
        increase_total_supply(e, shares);
        Base::update(e, None, Some(&receiver), shares);
        if bug(e) == Bug::WrongEvent as u32 {
            emit_deposit(e, &operator, &receiver, &from, assets, shares);
        } else {
            emit_deposit(e, &operator, &from, &receiver, assets, shares);
        }
        shares
    }

    pub fn mint(
        e: &Env,
        shares: i128,
        receiver: Address,
        from: Address,
        operator: Address,
    ) -> i128 {
        operator.require_auth();
        neg(e, shares);
        let assets = Self::preview_mint(e, shares);
        pull(e, &from, &operator, assets);
        increase_total_supply(e, shares);
        Base::update(e, None, Some(&receiver), shares);
        emit_deposit(e, &operator, &from, &receiver, assets, shares);
        assets
    }

    pub fn withdraw(
        e: &Env,
        assets: i128,
        receiver: Address,
        owner: Address,
        operator: Address,
    ) -> i128 {
        neg(e, assets);
        let shares = Self::preview_withdraw(e, assets);
        Self::exit(e, assets, shares, &receiver, &owner, &operator);
        shares
    }

    pub fn redeem(
        e: &Env,
        shares: i128,
        receiver: Address,
        owner: Address,
        operator: Address,
    ) -> i128 {
        neg(e, shares);
        let assets = Self::preview_redeem(e, shares);
        Self::exit(e, assets, shares, &receiver, &owner, &operator);
        assets
    }

    fn exit(
        e: &Env,
        assets: i128,
        shares: i128,
        receiver: &Address,
        owner: &Address,
        operator: &Address,
    ) {
        if bug(e) != Bug::MissingAuth as u32 {
            operator.require_auth();
            if operator != owner {
                Base::spend_allowance(e, owner, operator, shares);
            }
        }
        Base::update(e, Some(owner), None, shares);
        decrease_total_supply(e, shares);
        token::Client::new(e, &asset(e)).transfer(&e.current_contract_address(), receiver, &assets);
        emit_withdraw(e, operator, receiver, owner, assets, shares);
    }
}

#[contractimpl(contracttrait)]
impl FungibleToken for BrokenVault {
    type ContractType = Compose<(TotalSupply,)>;
}

#[contractimpl(contracttrait)]
impl FungibleTotalSupply for BrokenVault {}

fn kit(bug: Bug) -> Kit<impl Fn(&Env, &Address, &Address) -> Address> {
    Kit::new(move |env, asset, _admin| env.register(BrokenVault, (asset.clone(), bug as u32)))
}

#[test]
fn control_vault_without_bug_passes() {
    let report = kit(Bug::None).run();
    println!("{report}");
    report.assert_passed();
}

#[test]
fn wrong_rounding_is_caught() {
    let report = kit(Bug::RoundsDepositUp).run();
    println!("{report}");
    assert!(report.failed(Check::Rounding), "{report}");
}

#[test]
fn missing_authorization_is_caught() {
    let report = kit(Bug::MissingAuth).run();
    println!("{report}");
    assert!(report.failed(Check::Authorization), "{report}");
}

#[test]
fn wrong_event_is_caught() {
    let report = kit(Bug::WrongEvent).run();
    println!("{report}");
    assert!(report.failed(Check::Events), "{report}");
    assert!(!report.failed(Check::Rounding));
}

#[test]
fn preview_mismatch_is_caught() {
    let report = kit(Bug::PreviewMismatch).run();
    println!("{report}");
    assert!(report.failed(Check::Previews), "{report}");
}

#[test]
fn missing_inflation_guard_is_caught() {
    let report = kit(Bug::NoInflationGuard).run();
    println!("{report}");
    assert!(report.failed(Check::DonationAttack), "{report}");
}

// Keeps the MuxedAddress import used by the generated FungibleToken code.
#[allow(dead_code)]
fn _muxed(_: MuxedAddress) {}
