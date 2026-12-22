//! # Lossy strategy (test only)
//!
//! A strategy whose controller can make it lose money, limit how much can be
//! withdrawn, or return less than asked. VaultKit uses it to test loss
//! handling. It is never deployed by the app or the deployment script.
#![no_std]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, panic_with_error, token, Address, Env,
};
use vaultkit_strategy_interface::StrategyInterface;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum LossyError {
    NotVault = 1,
    InvalidAmount = 2,
    Illiquid = 3,
}

#[contracttype]
#[derive(Clone)]
enum Key {
    Vault,
    Asset,
    Controller,
    LiquidityLimit,
    ShortPay,
}

#[contract]
pub struct LossyStrategy;

fn get_vault(e: &Env) -> Address {
    e.storage().instance().get(&Key::Vault).unwrap()
}

fn get_asset(e: &Env) -> Address {
    e.storage().instance().get(&Key::Asset).unwrap()
}

fn controller(e: &Env) -> Address {
    let c: Address = e.storage().instance().get(&Key::Controller).unwrap();
    c.require_auth();
    c
}

fn balance(e: &Env) -> i128 {
    token::Client::new(e, &get_asset(e)).balance(&e.current_contract_address())
}

fn limit(e: &Env) -> Option<i128> {
    e.storage().instance().get(&Key::LiquidityLimit)
}

#[contractimpl]
impl LossyStrategy {
    pub fn __constructor(e: &Env, vault: Address, asset: Address, controller: Address) {
        e.storage().instance().set(&Key::Vault, &vault);
        e.storage().instance().set(&Key::Asset, &asset);
        e.storage().instance().set(&Key::Controller, &controller);
    }

    /// Sends `amount` of the strategy's funds to the controller: a loss.
    pub fn lose(e: &Env, amount: i128) {
        let c = controller(e);
        token::Client::new(e, &get_asset(e)).transfer(&e.current_contract_address(), &c, &amount);
    }

    /// Caps how much can be withdrawn (`None` = no cap).
    pub fn set_liquidity_limit(e: &Env, limit: Option<i128>) {
        controller(e);
        match limit {
            Some(l) => e.storage().instance().set(&Key::LiquidityLimit, &l),
            None => e.storage().instance().remove(&Key::LiquidityLimit),
        }
    }

    /// When set, `withdraw` silently sends one unit less than asked.
    pub fn set_short_pay(e: &Env, on: bool) {
        controller(e);
        e.storage().instance().set(&Key::ShortPay, &on);
    }
}

#[contractimpl]
impl StrategyInterface for LossyStrategy {
    fn asset(e: Env) -> Address {
        get_asset(&e)
    }

    fn total_value(e: Env, vault: Address) -> i128 {
        if vault != get_vault(&e) {
            return 0;
        }
        balance(&e)
    }

    fn max_withdraw(e: Env, vault: Address) -> i128 {
        let v = Self::total_value(e.clone(), vault);
        match limit(&e) {
            Some(l) => v.min(l),
            None => v,
        }
    }

    fn deposit(e: Env, vault: Address, amount: i128) {
        if vault != get_vault(&e) {
            panic_with_error!(&e, LossyError::NotVault);
        }
        vault.require_auth();
        if amount <= 0 {
            panic_with_error!(&e, LossyError::InvalidAmount);
        }
    }

    fn withdraw(e: Env, vault: Address, amount: i128, to: Address) -> i128 {
        if vault != get_vault(&e) {
            panic_with_error!(&e, LossyError::NotVault);
        }
        vault.require_auth();
        if amount <= 0 {
            panic_with_error!(&e, LossyError::InvalidAmount);
        }
        if let Some(l) = limit(&e) {
            if amount > l {
                panic_with_error!(&e, LossyError::Illiquid);
            }
            e.storage()
                .instance()
                .set(&Key::LiquidityLimit, &(l - amount));
        }
        let short: bool = e.storage().instance().get(&Key::ShortPay).unwrap_or(false);
        let pay = if short { amount - 1 } else { amount };
        token::Client::new(&e, &get_asset(&e)).transfer(&e.current_contract_address(), &to, &pay);
        pay
    }
}
