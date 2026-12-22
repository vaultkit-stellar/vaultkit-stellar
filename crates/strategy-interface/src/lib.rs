//! Interface between a VaultKit vault and its strategy.
#![no_std]

use soroban_sdk::{contractclient, Address, Env};

/// Interface every VaultKit strategy implements.
///
/// A strategy serves exactly one vault, and only that vault may move its
/// funds. The vault transfers assets to the strategy before calling
/// [`StrategyInterface::deposit`], and the strategy transfers assets out in
/// [`StrategyInterface::withdraw`].
#[contractclient(name = "StrategyClient")]
pub trait StrategyInterface {
    /// The asset the strategy manages.
    fn asset(e: Env) -> Address;

    /// Value currently attributable to `vault`, in units of the asset. Includes
    /// gains and reflects losses as soon as they happen.
    fn total_value(e: Env, vault: Address) -> i128;

    /// Largest amount `vault` could withdraw right now.
    fn max_withdraw(e: Env, vault: Address) -> i128;

    /// Records `amount` that the vault has already transferred in. Requires
    /// the vault's authorization.
    fn deposit(e: Env, vault: Address, amount: i128);

    /// Sends `amount` to `to`. Requires the vault's authorization. Returns the
    /// amount sent.
    fn withdraw(e: Env, vault: Address, amount: i128, to: Address) -> i128;
}
