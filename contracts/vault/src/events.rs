//! Vault events. `Deposit` and `Withdraw` are the SEP-56 events emitted by
//! `stellar_tokens::vault::{emit_deposit, emit_withdraw}`; the events below are
//! VaultKit additions for strategy management.

use soroban_sdk::{contractevent, Address};

/// A new strategy was proposed. It can be accepted from `eta` (unix seconds).
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StrategyProposed {
    pub strategy: Option<Address>,
    pub eta: u64,
}

/// The pending strategy change was cancelled.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StrategyCancelled {
    pub strategy: Option<Address>,
}

/// The pending strategy became active.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StrategyChanged {
    pub old: Option<Address>,
    pub new: Option<Address>,
}

/// Funds moved from idle into the strategy.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Invested {
    #[topic]
    pub strategy: Address,
    pub amount: i128,
}

/// Funds moved from the strategy back to idle.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Divested {
    #[topic]
    pub strategy: Address,
    pub amount: i128,
}

/// Result of `sync`: change in total assets since the previous report.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Synced {
    pub gain: i128,
    pub loss: i128,
    pub total_assets: i128,
    pub total_supply: i128,
}

/// Emergency exit: funds recovered from the strategy, deposits paused.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmergencyExit {
    pub recovered: i128,
    pub left_in_strategy: i128,
}

/// Emergency mode ended.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmergencyEnded {}

/// Deposit cap changed.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DepositCapSet {
    pub cap: i128,
}

/// Deposits paused or resumed.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DepositsPaused {
    pub paused: bool,
}

/// Manager changed.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManagerSet {
    pub manager: Address,
}

/// Minimum idle share changed.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MinIdleSet {
    pub bps: u32,
}

/// Strategy change delay changed.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StrategyDelaySet {
    pub seconds: u64,
}

/// A new admin was proposed.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminProposed {
    pub admin: Address,
}

/// The proposed admin accepted.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminChanged {
    pub admin: Address,
}
