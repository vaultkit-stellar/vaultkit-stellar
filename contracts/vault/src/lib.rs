//! # VaultKit vault
//!
//! A SEP-56 tokenized vault whose funds can be invested in one strategy at a
//! time. The vault writes its own share accounting so that funds held by the
//! strategy count toward the share price:
//!
//! ```text
//! total_assets = idle balance + strategy.total_value(vault)
//! shares       = floor(assets * (supply + 10^offset) / (total_assets + 1))
//! assets       = floor(shares * (total_assets + 1)   / (supply + 10^offset))
//! ```
//!
//! The share token itself (balances, allowances, transfers, burns, total
//! supply) comes from OpenZeppelin's `stellar-tokens` library.
//!
//! Testnet, unaudited.
#![no_std]

mod contract;
mod errors;
mod events;
mod storage;

pub use contract::{VaultContract, VaultContractClient, VaultInfo, MAX_STRATEGY_DELAY};
pub use errors::VaultError;
pub use events::*;
pub use storage::{PendingStrategy, Snapshot, VaultConfig};
pub use vaultkit_strategy_interface::{StrategyClient, StrategyInterface};
