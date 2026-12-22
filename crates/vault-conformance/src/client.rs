use soroban_sdk::{contractclient, Address, Env, MuxedAddress, String};

/// The SEP-56 interface plus the SEP-41 functions the kit uses, as a client.
/// Any vault implementing the standard can be called through it.
#[allow(dead_code)]
#[contractclient(name = "Sep56Client")]
pub trait Sep56 {
    // SEP-41
    fn balance(e: Env, account: Address) -> i128;
    fn allowance(e: Env, owner: Address, spender: Address) -> i128;
    fn approve(e: Env, owner: Address, spender: Address, amount: i128, live_until_ledger: u32);
    fn transfer(e: Env, from: Address, to: MuxedAddress, amount: i128);
    fn decimals(e: Env) -> u32;
    fn name(e: Env) -> String;
    fn symbol(e: Env) -> String;

    // SEP-56
    fn total_supply(e: Env) -> i128;
    fn query_asset(e: Env) -> Address;
    fn total_assets(e: Env) -> i128;
    fn convert_to_shares(e: Env, assets: i128) -> i128;
    fn convert_to_assets(e: Env, shares: i128) -> i128;
    fn max_deposit(e: Env, receiver: Address) -> i128;
    fn preview_deposit(e: Env, assets: i128) -> i128;
    fn deposit(e: Env, assets: i128, receiver: Address, from: Address, operator: Address) -> i128;
    fn max_mint(e: Env, receiver: Address) -> i128;
    fn preview_mint(e: Env, shares: i128) -> i128;
    fn mint(e: Env, shares: i128, receiver: Address, from: Address, operator: Address) -> i128;
    fn max_withdraw(e: Env, owner: Address) -> i128;
    fn preview_withdraw(e: Env, assets: i128) -> i128;
    fn withdraw(e: Env, assets: i128, receiver: Address, owner: Address, operator: Address)
        -> i128;
    fn max_redeem(e: Env, owner: Address) -> i128;
    fn preview_redeem(e: Env, shares: i128) -> i128;
    fn redeem(e: Env, shares: i128, receiver: Address, owner: Address, operator: Address) -> i128;
}
