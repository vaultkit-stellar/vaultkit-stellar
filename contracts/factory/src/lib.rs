//! # VaultKit factory
//!
//! Deploys vaults from a stored contract hash and keeps a paginated list of
//! them. When asked, it also deploys a stream strategy for the new vault and
//! attaches it, with the vault admin's authorization.
//!
//! The factory is never an admin or manager of anything it creates: once a
//! vault exists, only its own admin controls it. The stored record is a
//! creation-time snapshot; read the vault itself for its current state.
//!
//! Testnet, unaudited.
#![no_std]

use soroban_sdk::{
    contract, contractclient, contracterror, contractevent, contractimpl, contracttype,
    panic_with_error, Address, BytesN, ContractExecutable, Env, String, Vec,
};

const DAY_IN_LEDGERS: u32 = 17_280;
const INSTANCE_EXTEND_AMOUNT: u32 = 30 * DAY_IN_LEDGERS;
const INSTANCE_TTL_THRESHOLD: u32 = INSTANCE_EXTEND_AMOUNT - DAY_IN_LEDGERS;
const RECORD_EXTEND_AMOUNT: u32 = 120 * DAY_IN_LEDGERS;
const RECORD_TTL_THRESHOLD: u32 = RECORD_EXTEND_AMOUNT - 7 * DAY_IN_LEDGERS;
/// Largest page `list_vaults` returns.
pub const MAX_PAGE: u32 = 50;

/// The two vault functions the factory calls when attaching a strategy.
#[contractclient(name = "VaultAdminClient")]
pub trait VaultAdmin {
    fn propose_strategy(e: Env, strategy: Option<Address>) -> u64;
    fn accept_strategy(e: Env);
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum FactoryError {
    /// The name or symbol is empty or too long.
    InvalidMetadata = 1,
}

#[contracttype]
#[derive(Clone)]
enum Key {
    VaultWasm,
    StreamWasm,
    Count,
    Vault(u32),
}

/// Creation-time record of a vault.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VaultRecord {
    pub index: u32,
    pub address: Address,
    pub asset: Address,
    pub admin: Address,
    /// Stream strategy deployed with the vault, if any.
    pub strategy: Option<Address>,
    pub name: String,
    pub symbol: String,
    pub offset: u32,
    pub created_at: u64,
    pub created_ledger: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VaultCreated {
    #[topic]
    pub vault: Address,
    #[topic]
    pub asset: Address,
    pub index: u32,
    pub admin: Address,
    pub strategy: Option<Address>,
}

#[contract]
pub struct Factory;

fn extend(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_EXTEND_AMOUNT);
}

fn count(e: &Env) -> u32 {
    e.storage().instance().get(&Key::Count).unwrap_or(0)
}

fn salt(e: &Env, index: u32, kind: u8) -> BytesN<32> {
    let mut b = [0u8; 32];
    b[0] = kind;
    b[28..].copy_from_slice(&index.to_be_bytes());
    BytesN::from_array(e, &b)
}

#[contractimpl]
impl Factory {
    /// `vault_wasm_hash` and `stream_wasm_hash` are uploaded contract hashes.
    /// They are fixed: a new vault version means a new factory.
    pub fn __constructor(e: &Env, vault_wasm_hash: BytesN<32>, stream_wasm_hash: BytesN<32>) {
        e.storage()
            .instance()
            .set(&Key::VaultWasm, &vault_wasm_hash);
        e.storage()
            .instance()
            .set(&Key::StreamWasm, &stream_wasm_hash);
        extend(e);
    }

    /// Deploys a vault with `admin` as admin and manager. If `stream_sponsor`
    /// is given, also deploys a stream strategy for the vault (that sponsor
    /// may fund rewards) and attaches it immediately, which is allowed because
    /// the new vault has no depositors yet. `admin` must authorize.
    #[allow(clippy::too_many_arguments)]
    pub fn create_vault(
        e: &Env,
        admin: Address,
        asset: Address,
        name: String,
        symbol: String,
        offset: u32,
        deposit_cap: i128,
        stream_sponsor: Option<Address>,
    ) -> VaultRecord {
        admin.require_auth();
        extend(e);
        if name.is_empty() || name.len() > 64 || symbol.is_empty() || symbol.len() > 16 {
            panic_with_error!(e, FactoryError::InvalidMetadata);
        }
        let index = count(e);
        let vault_hash: BytesN<32> = e.storage().instance().get(&Key::VaultWasm).unwrap();
        let vault = e
            .deployer()
            .with_current_contract(salt(e, index, 0))
            .deploy_contract(
                ContractExecutable::Wasm(vault_hash),
                (
                    admin.clone(),
                    asset.clone(),
                    name.clone(),
                    symbol.clone(),
                    offset,
                    deposit_cap,
                ),
            );

        let strategy = stream_sponsor.map(|sponsor| {
            let stream_hash: BytesN<32> = e.storage().instance().get(&Key::StreamWasm).unwrap();
            let s = e
                .deployer()
                .with_current_contract(salt(e, index, 1))
                .deploy_contract(
                    ContractExecutable::Wasm(stream_hash),
                    (vault.clone(), asset.clone(), sponsor),
                );
            let v = VaultAdminClient::new(e, &vault);
            v.propose_strategy(&Some(s.clone()));
            v.accept_strategy();
            s
        });

        let record = VaultRecord {
            index,
            address: vault.clone(),
            asset: asset.clone(),
            admin: admin.clone(),
            strategy: strategy.clone(),
            name,
            symbol,
            offset,
            created_at: e.ledger().timestamp(),
            created_ledger: e.ledger().sequence(),
        };
        let key = Key::Vault(index);
        e.storage().persistent().set(&key, &record);
        e.storage()
            .persistent()
            .extend_ttl(&key, RECORD_TTL_THRESHOLD, RECORD_EXTEND_AMOUNT);
        e.storage().instance().set(&Key::Count, &(index + 1));
        VaultCreated {
            vault,
            asset,
            index,
            admin,
            strategy,
        }
        .publish(e);
        record
    }

    /// Number of vaults created.
    pub fn vault_count(e: &Env) -> u32 {
        count(e)
    }

    /// Up to `limit` (max 50) records starting at index `start`.
    pub fn list_vaults(e: &Env, start: u32, limit: u32) -> Vec<VaultRecord> {
        let total = count(e);
        let end = total.min(start.saturating_add(limit.min(MAX_PAGE)));
        let mut out = Vec::new(e);
        let mut i = start;
        while i < end {
            if let Some(r) = e
                .storage()
                .persistent()
                .get::<_, VaultRecord>(&Key::Vault(i))
            {
                out.push_back(r);
            }
            i += 1;
        }
        out
    }

    /// Record of vault number `index`, if it exists.
    pub fn get_vault(e: &Env, index: u32) -> Option<VaultRecord> {
        e.storage().persistent().get(&Key::Vault(index))
    }

    /// Extends the storage lifetime of the records in `[start, start+limit)`.
    /// Anyone may call it.
    pub fn extend_records(e: &Env, start: u32, limit: u32) {
        extend(e);
        let end = count(e).min(start.saturating_add(limit.min(MAX_PAGE)));
        let mut i = start;
        while i < end {
            let key = Key::Vault(i);
            if e.storage().persistent().has(&key) {
                e.storage().persistent().extend_ttl(
                    &key,
                    RECORD_TTL_THRESHOLD,
                    RECORD_EXTEND_AMOUNT,
                );
            }
            i += 1;
        }
    }

    pub fn vault_wasm_hash(e: &Env) -> BytesN<32> {
        e.storage().instance().get(&Key::VaultWasm).unwrap()
    }

    pub fn stream_wasm_hash(e: &Env) -> BytesN<32> {
        e.storage().instance().get(&Key::StreamWasm).unwrap()
    }
}
