//! OpenZeppelin's reference vault from `stellar-tokens` 0.8.0, configured as
//! in the library's `fungible-vault` example (tag `v0.8.0`).
//!
//! VaultKit uses this contract only in tests: to compare results operation by
//! operation, and as the worked example for the conformance kit.
#![no_std]

use soroban_sdk::{contract, contractimpl, Address, Env, MuxedAddress, String};
use stellar_tokens::{
    fungible::{
        total_supply::{FungibleTotalSupply, TotalSupply},
        Base, Compose, FungibleToken,
    },
    vault::{FungibleVault, Vault},
};

#[contract]
pub struct OzVault;

#[contractimpl]
impl OzVault {
    pub fn __constructor(
        e: &Env,
        name: String,
        symbol: String,
        asset: Address,
        decimals_offset: u32,
    ) {
        Vault::set_asset(e, asset);
        Vault::set_decimals_offset(e, decimals_offset);
        Base::set_metadata(e, Self::decimals(e), name, symbol);
    }
}

#[contractimpl(contracttrait)]
impl FungibleToken for OzVault {
    type ContractType = Compose<(Vault, TotalSupply)>;

    fn decimals(e: &Env) -> u32 {
        Vault::decimals(e)
    }
}

#[contractimpl(contracttrait)]
impl FungibleTotalSupply for OzVault {}

#[contractimpl(contracttrait)]
impl FungibleVault for OzVault {}
