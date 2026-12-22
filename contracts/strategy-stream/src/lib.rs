//! # Stream strategy
//!
//! Holds a vault's invested funds and adds a reward stream on top. A sponsor
//! funds rewards that become available to the vault evenly between two
//! times. The yield is sponsor-funded: it does not come from lending or
//! trading, and it stops when the stream ends.
//!
//! ```text
//! total_value(vault) = asset balance - rewards not yet released
//! ```
//!
//! Funding again before the end carries the unreleased remainder into the new
//! stream, so a schedule is always one straight line from now to `end`.
//!
//! Testnet, unaudited.
#![no_std]

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, token,
    Address, Env,
};
use vault_math::{mul_div, Rounding};
use vaultkit_strategy_interface::StrategyInterface;

const DAY_IN_LEDGERS: u32 = 17_280;
const INSTANCE_EXTEND_AMOUNT: u32 = 30 * DAY_IN_LEDGERS;
const INSTANCE_TTL_THRESHOLD: u32 = INSTANCE_EXTEND_AMOUNT - DAY_IN_LEDGERS;
/// Longest stream accepted: 5 years.
pub const MAX_DURATION: u64 = 5 * 365 * 24 * 60 * 60;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum StreamError {
    /// Only the vault this strategy serves may move funds.
    NotVault = 1,
    /// Amount must be positive.
    InvalidAmount = 2,
    /// End time must be in the future and within the maximum duration.
    InvalidEnd = 3,
    /// Not enough value to withdraw that amount.
    InsufficientValue = 4,
}

#[contracttype]
#[derive(Clone)]
enum Key {
    Vault,
    Asset,
    Sponsor,
    Stream,
    Principal,
    TotalFunded,
}

/// Current reward schedule: `amount` released linearly from `start` to `end`.
#[contracttype]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Stream {
    pub amount: i128,
    pub start: u64,
    pub end: u64,
}

/// Display data for the strategy.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StreamInfo {
    pub vault: Address,
    pub asset: Address,
    pub sponsor: Address,
    pub stream: Stream,
    /// Rewards in the current stream not yet released.
    pub unreleased: i128,
    /// Rewards released per second in the current stream (rounded down).
    pub rate_per_second: i128,
    /// Net amount the vault has invested (deposits minus withdrawals, floored at 0).
    pub principal: i128,
    /// All rewards ever funded.
    pub total_funded: i128,
    /// Value the vault could withdraw now.
    pub total_value: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RewardsFunded {
    #[topic]
    pub sponsor: Address,
    pub amount: i128,
    pub carried_over: i128,
    pub start: u64,
    pub end: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StrategyDeposit {
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StrategyWithdraw {
    pub amount: i128,
    pub to: Address,
}

#[contract]
pub struct StreamStrategy;

fn extend(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_EXTEND_AMOUNT);
}

fn vault(e: &Env) -> Address {
    e.storage().instance().get(&Key::Vault).expect("vault set")
}

fn asset(e: &Env) -> Address {
    e.storage().instance().get(&Key::Asset).expect("asset set")
}

fn stream(e: &Env) -> Stream {
    e.storage().instance().get(&Key::Stream).unwrap_or_default()
}

fn principal(e: &Env) -> i128 {
    e.storage().instance().get(&Key::Principal).unwrap_or(0)
}

/// Rewards of the current stream that are not released yet, rounded up so the
/// reported value never runs ahead of the schedule.
fn unreleased(e: &Env, s: &Stream) -> i128 {
    let now = e.ledger().timestamp();
    if s.amount <= 0 || now >= s.end {
        return 0;
    }
    if now <= s.start {
        return s.amount;
    }
    let remaining = (s.end - now) as i128;
    let duration = (s.end - s.start) as i128;
    mul_div(s.amount, remaining, duration, Rounding::Up).unwrap_or(s.amount)
}

fn balance(e: &Env) -> i128 {
    token::Client::new(e, &asset(e)).balance(&e.current_contract_address())
}

fn value(e: &Env) -> i128 {
    (balance(e) - unreleased(e, &stream(e))).max(0)
}

fn only_vault(e: &Env, who: &Address) {
    if *who != vault(e) {
        panic_with_error!(e, StreamError::NotVault);
    }
    who.require_auth();
    extend(e);
}

#[contractimpl]
impl StreamStrategy {
    /// `vault` is the only vault this strategy serves; `sponsor` may fund
    /// rewards.
    pub fn __constructor(e: &Env, vault: Address, asset: Address, sponsor: Address) {
        e.storage().instance().set(&Key::Vault, &vault);
        e.storage().instance().set(&Key::Asset, &asset);
        e.storage().instance().set(&Key::Sponsor, &sponsor);
        extend(e);
    }

    /// Adds `amount` of rewards, released evenly from now until `end` (unix
    /// seconds), together with any rewards not yet released. Only the sponsor
    /// can fund, so nobody else can stretch the schedule.
    pub fn fund(e: &Env, amount: i128, end: u64) {
        let sponsor = Self::sponsor(e);
        sponsor.require_auth();
        extend(e);
        if amount <= 0 {
            panic_with_error!(e, StreamError::InvalidAmount);
        }
        let now = e.ledger().timestamp();
        if end <= now || end - now > MAX_DURATION {
            panic_with_error!(e, StreamError::InvalidEnd);
        }
        let carried_over = unreleased(e, &stream(e));
        token::Client::new(e, &asset(e)).transfer(&sponsor, e.current_contract_address(), &amount);
        let new_amount = carried_over + amount;
        e.storage().instance().set(
            &Key::Stream,
            &Stream {
                amount: new_amount,
                start: now,
                end,
            },
        );
        let funded: i128 = e.storage().instance().get(&Key::TotalFunded).unwrap_or(0);
        e.storage()
            .instance()
            .set(&Key::TotalFunded, &funded.saturating_add(amount));
        RewardsFunded {
            sponsor,
            amount,
            carried_over,
            start: now,
            end,
        }
        .publish(e);
    }

    pub fn vault(e: &Env) -> Address {
        vault(e)
    }

    pub fn sponsor(e: &Env) -> Address {
        e.storage()
            .instance()
            .get(&Key::Sponsor)
            .expect("sponsor set")
    }

    pub fn stream(e: &Env) -> Stream {
        stream(e)
    }

    pub fn info(e: &Env) -> StreamInfo {
        let s = stream(e);
        let duration = s.end.saturating_sub(s.start) as i128;
        let rate = if duration > 0 { s.amount / duration } else { 0 };
        StreamInfo {
            vault: vault(e),
            asset: asset(e),
            sponsor: Self::sponsor(e),
            unreleased: unreleased(e, &s),
            rate_per_second: rate,
            stream: s,
            principal: principal(e),
            total_funded: e.storage().instance().get(&Key::TotalFunded).unwrap_or(0),
            total_value: value(e),
        }
    }
}

#[contractimpl]
impl StrategyInterface for StreamStrategy {
    fn asset(e: Env) -> Address {
        asset(&e)
    }

    fn total_value(e: Env, vault: Address) -> i128 {
        if vault != self::vault(&e) {
            return 0;
        }
        value(&e)
    }

    fn max_withdraw(e: Env, vault: Address) -> i128 {
        Self::total_value(e, vault)
    }

    fn deposit(e: Env, vault: Address, amount: i128) {
        only_vault(&e, &vault);
        if amount <= 0 {
            panic_with_error!(&e, StreamError::InvalidAmount);
        }
        e.storage()
            .instance()
            .set(&Key::Principal, &principal(&e).saturating_add(amount));
        StrategyDeposit { amount }.publish(&e);
    }

    fn withdraw(e: Env, vault: Address, amount: i128, to: Address) -> i128 {
        only_vault(&e, &vault);
        if amount <= 0 {
            panic_with_error!(&e, StreamError::InvalidAmount);
        }
        if amount > value(&e) {
            panic_with_error!(&e, StreamError::InsufficientValue);
        }
        token::Client::new(&e, &asset(&e)).transfer(&e.current_contract_address(), &to, &amount);
        e.storage()
            .instance()
            .set(&Key::Principal, &(principal(&e) - amount).max(0));
        StrategyWithdraw { amount, to }.publish(&e);
        amount
    }
}
