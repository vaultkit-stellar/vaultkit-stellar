use soroban_sdk::{contracttype, Address, Env, Vec};

const DAY_IN_LEDGERS: u32 = 17_280;
pub const INSTANCE_EXTEND_AMOUNT: u32 = 30 * DAY_IN_LEDGERS;
pub const INSTANCE_TTL_THRESHOLD: u32 = INSTANCE_EXTEND_AMOUNT - DAY_IN_LEDGERS;
pub const SNAPSHOT_EXTEND_AMOUNT: u32 = 120 * DAY_IN_LEDGERS;
pub const SNAPSHOT_TTL_THRESHOLD: u32 = SNAPSHOT_EXTEND_AMOUNT - 7 * DAY_IN_LEDGERS;

/// Default delay before a proposed strategy can be accepted: 24 hours.
pub const DEFAULT_STRATEGY_DELAY: u64 = 24 * 60 * 60;
/// Default minimum share of total assets kept idle: 10%.
pub const DEFAULT_MIN_IDLE_BPS: u32 = 1_000;
/// Number of share price snapshots kept on-chain.
pub const SNAPSHOT_CAPACITY: u32 = 256;
/// Snapshots closer together than this replace the latest one.
pub const SNAPSHOT_MIN_INTERVAL: u64 = 60 * 60;

#[contracttype]
#[derive(Clone)]
enum Key {
    Config,
    Admin,
    PendingAdmin,
    Manager,
    DepositCap,
    DepositsPaused,
    Emergency,
    Strategy,
    PendingStrategy,
    StrategyDelay,
    MinIdleBps,
    LastReportedAssets,
    SnapshotNext,
    SnapshotCount,
    Snapshot(u32),
}

/// Settings fixed at construction.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VaultConfig {
    pub asset: Address,
    pub offset: u32,
    pub asset_decimals: u32,
}

/// A strategy change waiting for its delay to pass.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingStrategy {
    /// `None` proposes removing the strategy.
    pub strategy: Option<Address>,
    /// Earliest time (unix seconds) the change can be accepted.
    pub eta: u64,
}

/// Point-in-time vault state, used to draw share price history without a
/// server or long event retention.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    pub ledger: u32,
    pub timestamp: u64,
    pub total_assets: i128,
    pub total_supply: i128,
}

pub fn extend_instance(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_EXTEND_AMOUNT);
}

fn get<V: soroban_sdk::TryFromVal<Env, soroban_sdk::Val>>(e: &Env, k: &Key) -> Option<V> {
    e.storage().instance().get(k)
}

fn set<V: soroban_sdk::IntoVal<Env, soroban_sdk::Val>>(e: &Env, k: &Key, v: &V) {
    e.storage().instance().set(k, v);
}

pub fn config(e: &Env) -> VaultConfig {
    get(e, &Key::Config).expect("config set in constructor")
}
pub fn set_config(e: &Env, c: &VaultConfig) {
    set(e, &Key::Config, c)
}

pub fn admin(e: &Env) -> Address {
    get(e, &Key::Admin).expect("admin set in constructor")
}
pub fn set_admin(e: &Env, a: &Address) {
    set(e, &Key::Admin, a)
}
pub fn pending_admin(e: &Env) -> Option<Address> {
    get(e, &Key::PendingAdmin)
}
pub fn set_pending_admin(e: &Env, a: &Option<Address>) {
    match a {
        Some(a) => set(e, &Key::PendingAdmin, a),
        None => e.storage().instance().remove(&Key::PendingAdmin),
    }
}

pub fn manager(e: &Env) -> Address {
    get(e, &Key::Manager).expect("manager set in constructor")
}
pub fn set_manager(e: &Env, a: &Address) {
    set(e, &Key::Manager, a)
}

pub fn deposit_cap(e: &Env) -> i128 {
    get(e, &Key::DepositCap).unwrap_or(i128::MAX)
}
pub fn set_deposit_cap(e: &Env, cap: i128) {
    set(e, &Key::DepositCap, &cap)
}

pub fn deposits_paused(e: &Env) -> bool {
    get(e, &Key::DepositsPaused).unwrap_or(false)
}
pub fn set_deposits_paused(e: &Env, p: bool) {
    set(e, &Key::DepositsPaused, &p)
}

pub fn emergency(e: &Env) -> bool {
    get(e, &Key::Emergency).unwrap_or(false)
}
pub fn set_emergency(e: &Env, v: bool) {
    set(e, &Key::Emergency, &v)
}

pub fn strategy(e: &Env) -> Option<Address> {
    get(e, &Key::Strategy)
}
pub fn set_strategy(e: &Env, s: &Option<Address>) {
    match s {
        Some(s) => set(e, &Key::Strategy, s),
        None => e.storage().instance().remove(&Key::Strategy),
    }
}

pub fn pending_strategy(e: &Env) -> Option<PendingStrategy> {
    get(e, &Key::PendingStrategy)
}
pub fn set_pending_strategy(e: &Env, p: &Option<PendingStrategy>) {
    match p {
        Some(p) => set(e, &Key::PendingStrategy, p),
        None => e.storage().instance().remove(&Key::PendingStrategy),
    }
}

pub fn strategy_delay(e: &Env) -> u64 {
    get(e, &Key::StrategyDelay).unwrap_or(DEFAULT_STRATEGY_DELAY)
}
pub fn set_strategy_delay(e: &Env, d: u64) {
    set(e, &Key::StrategyDelay, &d)
}

pub fn min_idle_bps(e: &Env) -> u32 {
    get(e, &Key::MinIdleBps).unwrap_or(DEFAULT_MIN_IDLE_BPS)
}
pub fn set_min_idle_bps(e: &Env, bps: u32) {
    set(e, &Key::MinIdleBps, &bps)
}

pub fn last_reported_assets(e: &Env) -> i128 {
    get(e, &Key::LastReportedAssets).unwrap_or(0)
}
pub fn set_last_reported_assets(e: &Env, v: i128) {
    set(e, &Key::LastReportedAssets, &v)
}

/// Records a snapshot. Snapshots taken within [`SNAPSHOT_MIN_INTERVAL`] of the
/// latest one replace it, so frequent calls cannot push history out of the
/// ring buffer quickly.
pub fn record_snapshot(e: &Env, total_assets: i128, total_supply: i128) {
    let next: u32 = get(e, &Key::SnapshotNext).unwrap_or(0);
    let count: u32 = get(e, &Key::SnapshotCount).unwrap_or(0);
    let now = e.ledger().timestamp();
    let snap = Snapshot {
        ledger: e.ledger().sequence(),
        timestamp: now,
        total_assets,
        total_supply,
    };

    let storage = e.storage().persistent();
    if count > 0 {
        let last_idx = (next + SNAPSHOT_CAPACITY - 1) % SNAPSHOT_CAPACITY;
        if let Some(last) = storage.get::<_, Snapshot>(&Key::Snapshot(last_idx)) {
            if now < last.timestamp.saturating_add(SNAPSHOT_MIN_INTERVAL) {
                storage.set(&Key::Snapshot(last_idx), &snap);
                storage.extend_ttl(
                    &Key::Snapshot(last_idx),
                    SNAPSHOT_TTL_THRESHOLD,
                    SNAPSHOT_EXTEND_AMOUNT,
                );
                return;
            }
        }
    }
    storage.set(&Key::Snapshot(next), &snap);
    storage.extend_ttl(
        &Key::Snapshot(next),
        SNAPSHOT_TTL_THRESHOLD,
        SNAPSHOT_EXTEND_AMOUNT,
    );
    set(e, &Key::SnapshotNext, &((next + 1) % SNAPSHOT_CAPACITY));
    set(e, &Key::SnapshotCount, &(count + 1).min(SNAPSHOT_CAPACITY));
}

/// Returns up to `limit` snapshots, oldest first, skipping the first `start`.
/// Entries whose storage has expired are skipped.
pub fn snapshots(e: &Env, start: u32, limit: u32) -> Vec<Snapshot> {
    let next: u32 = get(e, &Key::SnapshotNext).unwrap_or(0);
    let count: u32 = get(e, &Key::SnapshotCount).unwrap_or(0);
    let mut out = Vec::new(e);
    let first = (next + SNAPSHOT_CAPACITY - count) % SNAPSHOT_CAPACITY;
    let end = count.min(start.saturating_add(limit.min(SNAPSHOT_CAPACITY)));
    let mut i = start;
    while i < end {
        let idx = (first + i) % SNAPSHOT_CAPACITY;
        if let Some(s) = e
            .storage()
            .persistent()
            .get::<_, Snapshot>(&Key::Snapshot(idx))
        {
            out.push_back(s);
        }
        i += 1;
    }
    out
}

pub fn snapshot_count(e: &Env) -> u32 {
    get(e, &Key::SnapshotCount).unwrap_or(0)
}
