use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, token, Address, Env, MuxedAddress,
    String, Vec,
};
use stellar_tokens::{
    fungible::{
        burnable::{Burnable, FungibleBurnable},
        total_supply::{
            decrease_total_supply, increase_total_supply, total_supply, FungibleTotalSupply,
            TotalSupply,
        },
        Base, Compose, FungibleToken,
    },
    vault::{emit_deposit, emit_withdraw},
};
use vault_math::{MathError, Rounding, VaultState, MAX_OFFSET};
use vaultkit_strategy_interface::StrategyClient;

use crate::{
    errors::VaultError,
    events::*,
    storage::{self, PendingStrategy, Snapshot, VaultConfig},
};

/// Longest strategy change delay an admin can set: 30 days.
pub const MAX_STRATEGY_DELAY: u64 = 30 * 24 * 60 * 60;
const BPS: i128 = 10_000;

/// Everything a front end needs to show a vault, in one call.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VaultInfo {
    pub asset: Address,
    pub name: String,
    pub symbol: String,
    pub decimals: u32,
    pub asset_decimals: u32,
    pub offset: u32,
    pub admin: Address,
    pub pending_admin: Option<Address>,
    pub manager: Address,
    pub strategy: Option<Address>,
    /// True when a strategy change is waiting for its delay.
    pub has_pending_strategy: bool,
    /// The proposed strategy (`None` with `has_pending_strategy` = removal).
    pub pending_strategy: Option<Address>,
    /// Earliest acceptance time of the pending change, 0 when none.
    pub pending_strategy_eta: u64,
    pub strategy_delay: u64,
    pub min_idle_bps: u32,
    pub deposit_cap: i128,
    pub deposits_paused: bool,
    pub emergency: bool,
    pub total_assets: i128,
    pub total_supply: i128,
    pub idle: i128,
    pub invested: i128,
    pub liquidity: i128,
}

#[contract]
pub struct VaultContract;

// ---------------------------------------------------------------- internals

fn math<T>(e: &Env, r: Result<T, MathError>) -> T {
    match r {
        Ok(v) => v,
        Err(MathError::Negative) => panic_with_error!(e, VaultError::InvalidAssetsAmount),
        Err(MathError::InvalidOffset) => {
            panic_with_error!(e, VaultError::MaxDecimalsOffsetExceeded)
        }
        Err(_) => panic_with_error!(e, VaultError::MathOverflow),
    }
}

fn asset_client(e: &Env) -> token::Client<'_> {
    token::Client::new(e, &storage::config(e).asset)
}

fn idle(e: &Env) -> i128 {
    asset_client(e).balance(&e.current_contract_address())
}

fn invested(e: &Env) -> i128 {
    match storage::strategy(e) {
        Some(s) => StrategyClient::new(e, &s).total_value(&e.current_contract_address()),
        None => 0,
    }
}

fn total_assets(e: &Env) -> i128 {
    idle(e)
        .checked_add(invested(e))
        .unwrap_or_else(|| panic_with_error!(e, VaultError::MathOverflow))
}

/// Assets the vault could pay out right now: idle plus what the strategy can
/// return.
fn liquidity(e: &Env) -> i128 {
    let idle = idle(e);
    let from_strategy = match storage::strategy(e) {
        Some(s) => {
            let c = StrategyClient::new(e, &s);
            let me = e.current_contract_address();
            c.max_withdraw(&me).min(c.total_value(&me)).max(0)
        }
        None => 0,
    };
    idle.saturating_add(from_strategy)
}

fn state(e: &Env) -> VaultState {
    VaultState::new(total_supply(e), total_assets(e), storage::config(e).offset)
}

fn virtual_shares(e: &Env) -> i128 {
    math(e, vault_math::virtual_shares(storage::config(e).offset))
}

/// Shares that can still be minted before `supply + 10^offset` would overflow.
fn max_mint_under_supply_bound(e: &Env, supply: i128) -> i128 {
    (i128::MAX - virtual_shares(e) - supply).max(0)
}

/// Uncapped mint limit, identical to the reference implementation.
fn uncapped_max_mint(e: &Env, s: &VaultState) -> i128 {
    let supply_limit = max_mint_under_supply_bound(e, s.total_supply);
    if supply_limit == 0 {
        return 0;
    }
    let Some(assets_plus_one) = s.total_assets.checked_add(1) else {
        return 0;
    };
    let effective_supply = i128::MAX - supply_limit;
    let payable = vault_math::mul_div(i128::MAX, effective_supply, assets_plus_one, Rounding::Down)
        .unwrap_or(i128::MAX);
    supply_limit.min(payable)
}

/// Converts shares to assets for a limit view; never panics.
fn max_assets_for_shares(s: &VaultState, shares: i128) -> i128 {
    if shares <= 0 {
        return 0;
    }
    match s.to_assets(shares, Rounding::Down) {
        Ok(v) => v,
        Err(MathError::Overflow) => {
            // Distinguish an overflowing sum (no deposit possible) from an
            // overflowing result (anything goes).
            if s.total_assets.checked_add(1).is_none() {
                0
            } else {
                i128::MAX
            }
        }
        Err(_) => 0,
    }
}

fn deposits_closed(e: &Env) -> bool {
    storage::deposits_paused(e) || storage::emergency(e)
}

fn compute_max_deposit(e: &Env) -> i128 {
    if deposits_closed(e) {
        return 0;
    }
    let s = state(e);
    let uncapped = max_assets_for_shares(&s, uncapped_max_mint(e, &s));
    let cap = storage::deposit_cap(e);
    if cap == i128::MAX {
        return uncapped;
    }
    uncapped.min(cap.saturating_sub(s.total_assets).max(0))
}

fn compute_max_mint(e: &Env) -> i128 {
    if deposits_closed(e) {
        return 0;
    }
    let s = state(e);
    let uncapped = uncapped_max_mint(e, &s);
    let cap = storage::deposit_cap(e);
    if cap == i128::MAX {
        return uncapped;
    }
    let room = cap.saturating_sub(s.total_assets).max(0);
    let shares = s.to_shares(room, Rounding::Down).unwrap_or(0);
    uncapped.min(shares)
}

fn compute_max_withdraw(e: &Env, owner: &Address) -> i128 {
    let s = state(e);
    let owned = math(e, s.to_assets(Base::balance(e, owner), Rounding::Down));
    owned.min(liquidity(e))
}

fn compute_max_redeem(e: &Env, owner: &Address) -> i128 {
    let s = state(e);
    let mut shares = Base::balance(e, owner);
    let liquid = liquidity(e);
    if math(e, s.to_assets(shares, Rounding::Down)) > liquid {
        // floor(L * S / A) shares are always worth at most L assets.
        shares = math(e, s.to_shares(liquid, Rounding::Down)).min(shares);
    }
    // A redemption that pays zero assets is rejected, so such a balance is
    // not redeemable.
    if math(e, s.to_assets(shares, Rounding::Down)) == 0 {
        return 0;
    }
    shares
}

fn deposit_internal(
    e: &Env,
    receiver: &Address,
    assets: i128,
    shares: i128,
    from: &Address,
    operator: &Address,
) {
    // Keep `supply + 10^offset` representable so exits can never overflow.
    total_supply(e)
        .checked_add(shares)
        .and_then(|n| n.checked_add(virtual_shares(e)))
        .unwrap_or_else(|| panic_with_error!(e, VaultError::MathOverflow));

    let token = asset_client(e);
    let me = e.current_contract_address();
    if operator == from {
        token.transfer(from, &me, &assets);
    } else {
        token.transfer_from(operator, from, &me, &assets);
    }
    increase_total_supply(e, shares);
    Base::update(e, None, Some(receiver), shares);
    storage::set_last_reported_assets(e, storage::last_reported_assets(e).saturating_add(assets));
}

/// Makes sure at least `needed` assets are idle, pulling the shortfall from
/// the strategy.
fn ensure_idle(e: &Env, needed: i128) {
    let have = idle(e);
    if have >= needed {
        return;
    }
    let Some(strategy) = storage::strategy(e) else {
        panic_with_error!(e, VaultError::InsufficientLiquidity)
    };
    let me = e.current_contract_address();
    let shortfall = needed - have;
    StrategyClient::new(e, &strategy).withdraw(&me, &shortfall, &me);
    if idle(e) < needed {
        panic_with_error!(e, VaultError::StrategyShortfall);
    }
    Divested {
        strategy,
        amount: shortfall,
    }
    .publish(e);
}

fn withdraw_internal(
    e: &Env,
    receiver: &Address,
    owner: &Address,
    assets: i128,
    shares: i128,
    operator: &Address,
) {
    if operator != owner {
        Base::spend_allowance(e, owner, operator, shares);
    }
    Base::update(e, Some(owner), None, shares);
    decrease_total_supply(e, shares);
    ensure_idle(e, assets);
    asset_client(e).transfer(&e.current_contract_address(), receiver, &assets);
    storage::set_last_reported_assets(e, storage::last_reported_assets(e).saturating_sub(assets));
}

fn require_admin(e: &Env) -> Address {
    let admin = storage::admin(e);
    admin.require_auth();
    storage::extend_instance(e);
    admin
}

fn require_manager(e: &Env) {
    storage::manager(e).require_auth();
    storage::extend_instance(e);
}

/// Pulls as much as possible out of the strategy. Returns (recovered, left).
fn pull_all(e: &Env, strategy: &Address) -> (i128, i128) {
    let me = e.current_contract_address();
    let c = StrategyClient::new(e, strategy);
    let available = c.max_withdraw(&me).min(c.total_value(&me));
    let mut recovered = 0;
    if available > 0 {
        let before = idle(e);
        c.withdraw(&me, &available, &me);
        recovered = idle(e) - before;
        Divested {
            strategy: strategy.clone(),
            amount: recovered,
        }
        .publish(e);
    }
    (recovered, c.total_value(&me))
}

fn snapshot(e: &Env) {
    storage::record_snapshot(e, total_assets(e), total_supply(e));
}

// ---------------------------------------------------------------- SEP-56

#[contractimpl]
impl VaultContract {
    /// Creates the vault. All settings are fixed here except those the admin
    /// functions below can change. The admin starts as manager too.
    pub fn __constructor(
        e: &Env,
        admin: Address,
        asset: Address,
        name: String,
        symbol: String,
        offset: u32,
        deposit_cap: i128,
    ) {
        if offset > MAX_OFFSET {
            panic_with_error!(e, VaultError::MaxDecimalsOffsetExceeded);
        }
        if deposit_cap <= 0 {
            panic_with_error!(e, VaultError::InvalidCap);
        }
        let asset_decimals = token::Client::new(e, &asset).decimals();
        let decimals = asset_decimals
            .checked_add(offset)
            .unwrap_or_else(|| panic_with_error!(e, VaultError::MathOverflow));
        Base::set_metadata(e, decimals, name, symbol);
        storage::set_config(
            e,
            &VaultConfig {
                asset,
                offset,
                asset_decimals,
            },
        );
        storage::set_admin(e, &admin);
        storage::set_manager(e, &admin);
        storage::set_deposit_cap(e, deposit_cap);
        storage::set_strategy_delay(e, storage::DEFAULT_STRATEGY_DELAY);
        storage::set_min_idle_bps(e, storage::DEFAULT_MIN_IDLE_BPS);
        storage::record_snapshot(e, 0, 0);
        storage::extend_instance(e);
    }

    /// Address of the underlying asset.
    pub fn query_asset(e: &Env) -> Address {
        storage::config(e).asset
    }

    /// Idle balance plus the value held by the strategy.
    pub fn total_assets(e: &Env) -> i128 {
        total_assets(e)
    }

    /// Shares worth `assets`, rounded down.
    pub fn convert_to_shares(e: &Env, assets: i128) -> i128 {
        if assets < 0 {
            panic_with_error!(e, VaultError::InvalidAssetsAmount);
        }
        math(e, state(e).to_shares(assets, Rounding::Down))
    }

    /// Assets worth `shares`, rounded down.
    pub fn convert_to_assets(e: &Env, shares: i128) -> i128 {
        if shares < 0 {
            panic_with_error!(e, VaultError::InvalidSharesAmount);
        }
        math(e, state(e).to_assets(shares, Rounding::Down))
    }

    /// Largest deposit accepted now: zero while deposits are paused, and never
    /// above the room left under the deposit cap.
    pub fn max_deposit(e: &Env, _receiver: Address) -> i128 {
        compute_max_deposit(e)
    }

    /// Shares a deposit of `assets` mints now (rounded down).
    pub fn preview_deposit(e: &Env, assets: i128) -> i128 {
        if assets < 0 {
            panic_with_error!(e, VaultError::InvalidAssetsAmount);
        }
        math(e, state(e).preview_deposit(assets))
    }

    /// Deposits `assets` from `from` and mints shares to `receiver`.
    /// `operator` must authorize; when `operator != from`, `from` must have
    /// approved `operator` on the asset.
    pub fn deposit(
        e: &Env,
        assets: i128,
        receiver: Address,
        from: Address,
        operator: Address,
    ) -> i128 {
        operator.require_auth();
        storage::extend_instance(e);
        if assets < 0 {
            panic_with_error!(e, VaultError::InvalidAssetsAmount);
        }
        if assets > compute_max_deposit(e) {
            panic_with_error!(e, VaultError::ExceededMaxDeposit);
        }
        let shares = math(e, state(e).preview_deposit(assets));
        if shares == 0 && assets > 0 {
            panic_with_error!(e, VaultError::ZeroShares);
        }
        deposit_internal(e, &receiver, assets, shares, &from, &operator);
        emit_deposit(e, &operator, &from, &receiver, assets, shares);
        shares
    }

    /// Largest mint accepted now.
    pub fn max_mint(e: &Env, _receiver: Address) -> i128 {
        compute_max_mint(e)
    }

    /// Assets needed to mint `shares` now (rounded up).
    pub fn preview_mint(e: &Env, shares: i128) -> i128 {
        if shares < 0 {
            panic_with_error!(e, VaultError::InvalidSharesAmount);
        }
        math(e, state(e).preview_mint(shares))
    }

    /// Mints exactly `shares` to `receiver`, taking the required assets from
    /// `from`. Returns the assets taken.
    pub fn mint(
        e: &Env,
        shares: i128,
        receiver: Address,
        from: Address,
        operator: Address,
    ) -> i128 {
        operator.require_auth();
        storage::extend_instance(e);
        if shares < 0 {
            panic_with_error!(e, VaultError::InvalidSharesAmount);
        }
        if shares > compute_max_mint(e) {
            panic_with_error!(e, VaultError::ExceededMaxMint);
        }
        let assets = math(e, state(e).preview_mint(shares));
        deposit_internal(e, &receiver, assets, shares, &from, &operator);
        emit_deposit(e, &operator, &from, &receiver, assets, shares);
        assets
    }

    /// Largest amount `owner` can withdraw now: the value of their shares,
    /// limited by what the vault and its strategy can actually pay.
    pub fn max_withdraw(e: &Env, owner: Address) -> i128 {
        compute_max_withdraw(e, &owner)
    }

    /// Shares burned to withdraw `assets` now (rounded up).
    pub fn preview_withdraw(e: &Env, assets: i128) -> i128 {
        if assets < 0 {
            panic_with_error!(e, VaultError::InvalidAssetsAmount);
        }
        math(e, state(e).preview_withdraw(assets))
    }

    /// Withdraws exactly `assets` to `receiver`, burning `owner`'s shares.
    /// Pulls from the strategy when idle funds are short. Withdrawals are
    /// never paused.
    pub fn withdraw(
        e: &Env,
        assets: i128,
        receiver: Address,
        owner: Address,
        operator: Address,
    ) -> i128 {
        operator.require_auth();
        storage::extend_instance(e);
        if assets < 0 {
            panic_with_error!(e, VaultError::InvalidAssetsAmount);
        }
        if assets > compute_max_withdraw(e, &owner) {
            panic_with_error!(e, VaultError::ExceededMaxWithdraw);
        }
        let shares = math(e, state(e).preview_withdraw(assets));
        withdraw_internal(e, &receiver, &owner, assets, shares, &operator);
        emit_withdraw(e, &operator, &receiver, &owner, assets, shares);
        shares
    }

    /// Largest number of shares `owner` can redeem now.
    pub fn max_redeem(e: &Env, owner: Address) -> i128 {
        compute_max_redeem(e, &owner)
    }

    /// Assets paid for redeeming `shares` now (rounded down).
    pub fn preview_redeem(e: &Env, shares: i128) -> i128 {
        if shares < 0 {
            panic_with_error!(e, VaultError::InvalidSharesAmount);
        }
        math(e, state(e).preview_redeem(shares))
    }

    /// Burns exactly `shares` of `owner` and sends the assets to `receiver`.
    pub fn redeem(
        e: &Env,
        shares: i128,
        receiver: Address,
        owner: Address,
        operator: Address,
    ) -> i128 {
        operator.require_auth();
        storage::extend_instance(e);
        if shares < 0 {
            panic_with_error!(e, VaultError::InvalidSharesAmount);
        }
        if shares > compute_max_redeem(e, &owner) {
            panic_with_error!(e, VaultError::ExceededMaxRedeem);
        }
        let assets = math(e, state(e).preview_redeem(shares));
        if assets == 0 && shares > 0 {
            panic_with_error!(e, VaultError::ZeroAssets);
        }
        withdraw_internal(e, &receiver, &owner, assets, shares, &operator);
        emit_withdraw(e, &operator, &receiver, &owner, assets, shares);
        assets
    }
}

// ---------------------------------------------------------------- management

#[contractimpl]
impl VaultContract {
    /// Proposes a new strategy (or `None` to remove it). It can be accepted
    /// after `strategy_delay` seconds, giving depositors time to leave.
    pub fn propose_strategy(e: &Env, strategy: Option<Address>) -> u64 {
        require_admin(e);
        if let Some(s) = &strategy {
            if *s == e.current_contract_address() {
                panic_with_error!(e, VaultError::InvalidStrategy);
            }
            if StrategyClient::new(e, s).asset() != storage::config(e).asset {
                panic_with_error!(e, VaultError::StrategyAssetMismatch);
            }
        }
        let eta = e
            .ledger()
            .timestamp()
            .saturating_add(storage::strategy_delay(e));
        storage::set_pending_strategy(
            e,
            &Some(PendingStrategy {
                strategy: strategy.clone(),
                eta,
            }),
        );
        StrategyProposed { strategy, eta }.publish(e);
        eta
    }

    /// Activates the pending strategy once its delay has passed. While the
    /// vault has no shares outstanding there is nobody to protect, so the
    /// change can be accepted at once. Funds in the old strategy are pulled
    /// back first; if it cannot return everything, the change is refused.
    pub fn accept_strategy(e: &Env) {
        require_admin(e);
        let Some(pending) = storage::pending_strategy(e) else {
            panic_with_error!(e, VaultError::NoPendingStrategy)
        };
        if e.ledger().timestamp() < pending.eta && total_supply(e) != 0 {
            panic_with_error!(e, VaultError::StrategyDelayNotPassed);
        }
        let old = storage::strategy(e);
        if let Some(o) = &old {
            let (_, left) = pull_all(e, o);
            if left > 0 {
                panic_with_error!(e, VaultError::StrategyNotEmpty);
            }
        }
        storage::set_strategy(e, &pending.strategy);
        storage::set_pending_strategy(e, &None);
        StrategyChanged {
            old,
            new: pending.strategy,
        }
        .publish(e);
        snapshot(e);
    }

    /// Cancels the pending strategy change.
    pub fn cancel_strategy(e: &Env) {
        require_admin(e);
        let Some(pending) = storage::pending_strategy(e) else {
            panic_with_error!(e, VaultError::NoPendingStrategy)
        };
        storage::set_pending_strategy(e, &None);
        StrategyCancelled {
            strategy: pending.strategy,
        }
        .publish(e);
    }

    /// Moves `amount` of idle funds into the strategy, keeping at least
    /// `min_idle_bps` of total assets idle.
    pub fn invest(e: &Env, amount: i128) {
        require_manager(e);
        if amount <= 0 {
            panic_with_error!(e, VaultError::InvalidAmount);
        }
        if storage::emergency(e) {
            panic_with_error!(e, VaultError::EmergencyActive);
        }
        let Some(strategy) = storage::strategy(e) else {
            panic_with_error!(e, VaultError::NoStrategy)
        };
        let idle_now = idle(e);
        let total = total_assets(e);
        let min_idle = math(
            e,
            vault_math::mul_div(total, storage::min_idle_bps(e) as i128, BPS, Rounding::Up),
        );
        if amount > idle_now || idle_now - amount < min_idle {
            panic_with_error!(e, VaultError::IdleBelowMinimum);
        }
        let me = e.current_contract_address();
        asset_client(e).transfer(&me, &strategy, &amount);
        StrategyClient::new(e, &strategy).deposit(&me, &amount);
        Invested { strategy, amount }.publish(e);
    }

    /// Moves `amount` back from the strategy to idle.
    pub fn divest(e: &Env, amount: i128) {
        require_manager(e);
        if amount <= 0 {
            panic_with_error!(e, VaultError::InvalidAmount);
        }
        let Some(strategy) = storage::strategy(e) else {
            panic_with_error!(e, VaultError::NoStrategy)
        };
        let me = e.current_contract_address();
        let before = idle(e);
        StrategyClient::new(e, &strategy).withdraw(&me, &amount, &me);
        let received = idle(e) - before;
        if received < amount {
            panic_with_error!(e, VaultError::StrategyShortfall);
        }
        Divested {
            strategy,
            amount: received,
        }
        .publish(e);
    }

    /// Records the gain or loss since the last report, stores a share price
    /// snapshot and emits `Synced`. Anyone can call it. Losses already affect
    /// the share price before `sync`; this only makes them visible.
    pub fn sync(e: &Env) -> i128 {
        storage::extend_instance(e);
        let total = total_assets(e);
        let last = storage::last_reported_assets(e);
        let diff = total.saturating_sub(last);
        let (gain, loss) = if diff >= 0 { (diff, 0) } else { (0, -diff) };
        storage::set_last_reported_assets(e, total);
        let supply = total_supply(e);
        storage::record_snapshot(e, total, supply);
        Synced {
            gain,
            loss,
            total_assets: total,
            total_supply: supply,
        }
        .publish(e);
        total
    }

    /// Pulls everything the strategy can return and pauses deposits.
    /// Withdrawals stay open. Investing is blocked until `end_emergency`.
    pub fn emergency_exit(e: &Env) {
        require_admin(e);
        let (recovered, left) = match storage::strategy(e) {
            Some(s) => pull_all(e, &s),
            None => (0, 0),
        };
        storage::set_deposits_paused(e, true);
        storage::set_emergency(e, true);
        EmergencyExit {
            recovered,
            left_in_strategy: left,
        }
        .publish(e);
        DepositsPaused { paused: true }.publish(e);
        snapshot(e);
    }

    /// Leaves emergency mode. Deposits stay paused until `pause_deposits(false)`.
    pub fn end_emergency(e: &Env) {
        require_admin(e);
        if !storage::emergency(e) {
            panic_with_error!(e, VaultError::NotInEmergency);
        }
        storage::set_emergency(e, false);
        EmergencyEnded {}.publish(e);
    }

    /// Sets the deposit cap on total assets. Use `i128::MAX` for no cap.
    pub fn set_deposit_cap(e: &Env, cap: i128) {
        require_admin(e);
        if cap <= 0 {
            panic_with_error!(e, VaultError::InvalidCap);
        }
        storage::set_deposit_cap(e, cap);
        DepositCapSet { cap }.publish(e);
    }

    /// Pauses or resumes deposits and mints. Never affects withdrawals.
    pub fn pause_deposits(e: &Env, paused: bool) {
        require_admin(e);
        if !paused && storage::emergency(e) {
            panic_with_error!(e, VaultError::EmergencyActive);
        }
        storage::set_deposits_paused(e, paused);
        DepositsPaused { paused }.publish(e);
    }

    /// Sets the manager allowed to invest and divest.
    pub fn set_manager(e: &Env, manager: Address) {
        require_admin(e);
        storage::set_manager(e, &manager);
        ManagerSet { manager }.publish(e);
    }

    /// Sets the minimum share of total assets kept idle, in basis points.
    pub fn set_min_idle_bps(e: &Env, bps: u32) {
        require_admin(e);
        if bps as i128 > BPS {
            panic_with_error!(e, VaultError::InvalidBps);
        }
        storage::set_min_idle_bps(e, bps);
        MinIdleSet { bps }.publish(e);
    }

    /// Lengthens the strategy change delay. It can never be shortened, so the
    /// current value is the minimum depositors can rely on.
    pub fn set_strategy_delay(e: &Env, seconds: u64) {
        require_admin(e);
        if seconds < storage::strategy_delay(e) || seconds > MAX_STRATEGY_DELAY {
            panic_with_error!(e, VaultError::InvalidDelay);
        }
        storage::set_strategy_delay(e, seconds);
        StrategyDelaySet { seconds }.publish(e);
    }

    /// First step of an admin handover.
    pub fn propose_admin(e: &Env, new_admin: Address) {
        require_admin(e);
        storage::set_pending_admin(e, &Some(new_admin.clone()));
        AdminProposed { admin: new_admin }.publish(e);
    }

    /// Second step: the proposed admin accepts.
    pub fn accept_admin(e: &Env) {
        let Some(new_admin) = storage::pending_admin(e) else {
            panic_with_error!(e, VaultError::NoPendingAdmin)
        };
        new_admin.require_auth();
        storage::extend_instance(e);
        storage::set_admin(e, &new_admin);
        storage::set_pending_admin(e, &None);
        AdminChanged { admin: new_admin }.publish(e);
    }
}

// ---------------------------------------------------------------- views

#[contractimpl]
impl VaultContract {
    pub fn admin(e: &Env) -> Address {
        storage::admin(e)
    }
    pub fn pending_admin(e: &Env) -> Option<Address> {
        storage::pending_admin(e)
    }
    pub fn manager(e: &Env) -> Address {
        storage::manager(e)
    }
    pub fn strategy(e: &Env) -> Option<Address> {
        storage::strategy(e)
    }
    pub fn pending_strategy(e: &Env) -> Option<PendingStrategy> {
        storage::pending_strategy(e)
    }
    /// Seconds a proposed strategy must wait. It can only grow.
    pub fn strategy_delay(e: &Env) -> u64 {
        storage::strategy_delay(e)
    }
    pub fn min_idle_bps(e: &Env) -> u32 {
        storage::min_idle_bps(e)
    }
    pub fn deposit_cap(e: &Env) -> i128 {
        storage::deposit_cap(e)
    }
    pub fn deposits_paused(e: &Env) -> bool {
        storage::deposits_paused(e)
    }
    pub fn emergency(e: &Env) -> bool {
        storage::emergency(e)
    }
    pub fn decimals_offset(e: &Env) -> u32 {
        storage::config(e).offset
    }
    pub fn idle_assets(e: &Env) -> i128 {
        idle(e)
    }
    pub fn invested_assets(e: &Env) -> i128 {
        invested(e)
    }
    /// Idle funds plus what the strategy can return right now.
    pub fn available_liquidity(e: &Env) -> i128 {
        liquidity(e)
    }
    /// Total assets at the last `sync`, adjusted for deposits and withdrawals.
    pub fn last_reported_assets(e: &Env) -> i128 {
        storage::last_reported_assets(e)
    }
    /// Stored share price snapshots, oldest first.
    pub fn snapshots(e: &Env, start: u32, limit: u32) -> Vec<Snapshot> {
        storage::snapshots(e, start, limit)
    }
    pub fn snapshot_count(e: &Env) -> u32 {
        storage::snapshot_count(e)
    }
    /// All display data in one call.
    pub fn vault_info(e: &Env) -> VaultInfo {
        let cfg = storage::config(e);
        let idle = idle(e);
        let invested = invested(e);
        let pending = storage::pending_strategy(e);
        VaultInfo {
            asset: cfg.asset,
            name: Base::name(e),
            symbol: Base::symbol(e),
            decimals: Base::decimals(e),
            asset_decimals: cfg.asset_decimals,
            offset: cfg.offset,
            admin: storage::admin(e),
            pending_admin: storage::pending_admin(e),
            manager: storage::manager(e),
            strategy: storage::strategy(e),
            has_pending_strategy: pending.is_some(),
            pending_strategy: pending.as_ref().and_then(|p| p.strategy.clone()),
            pending_strategy_eta: pending.map(|p| p.eta).unwrap_or(0),
            strategy_delay: storage::strategy_delay(e),
            min_idle_bps: storage::min_idle_bps(e),
            deposit_cap: storage::deposit_cap(e),
            deposits_paused: storage::deposits_paused(e),
            emergency: storage::emergency(e),
            total_assets: idle.saturating_add(invested),
            total_supply: total_supply(e),
            idle,
            invested,
            liquidity: liquidity(e),
        }
    }
}

// ---------------------------------------------------------------- SEP-41 share token

#[contractimpl(contracttrait)]
impl FungibleToken for VaultContract {
    type ContractType = Compose<(TotalSupply, Burnable)>;
}

#[contractimpl(contracttrait)]
impl FungibleTotalSupply for VaultContract {}

#[contractimpl(contracttrait)]
impl FungibleBurnable for VaultContract {}
