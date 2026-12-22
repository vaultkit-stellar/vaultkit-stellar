#![allow(dead_code)]

use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    Address, Env, String,
};
use vaultkit_vault::{VaultContract, VaultContractClient};

pub struct Setup<'a> {
    pub env: Env,
    pub admin: Address,
    pub asset: Address,
    pub token: TokenClient<'a>,
    pub sac: StellarAssetClient<'a>,
    pub vault: VaultContractClient<'a>,
}

pub fn new_env() -> Env {
    let env = Env::default();
    env.mock_all_auths();
    env.cost_estimate().budget().reset_unlimited();
    env.ledger().set_timestamp(1_700_000_000);
    env
}

pub fn new_asset<'a>(env: &'a Env) -> (Address, TokenClient<'a>, StellarAssetClient<'a>) {
    let issuer = Address::generate(env);
    let sac = env.register_stellar_asset_contract_v2(issuer);
    let addr = sac.address();
    (
        addr.clone(),
        TokenClient::new(env, &addr),
        StellarAssetClient::new(env, &addr),
    )
}

pub fn deploy_vault<'a>(
    env: &Env,
    admin: &Address,
    asset: &Address,
    offset: u32,
    cap: i128,
) -> VaultContractClient<'a> {
    let id = env.register(
        VaultContract,
        (
            admin.clone(),
            asset.clone(),
            String::from_str(env, "VaultKit XLM"),
            String::from_str(env, "vkXLM"),
            offset,
            cap,
        ),
    );
    VaultContractClient::new(env, &id)
}

pub fn setup(offset: u32) -> Setup<'static> {
    // Clients borrow the Env; leaking one per test keeps the helper simple.
    let env: &'static Env = Box::leak(Box::new(new_env()));
    let admin = Address::generate(env);
    let (asset, token, sac) = new_asset(env);
    let vault = deploy_vault(env, &admin, &asset, offset, i128::MAX);
    Setup {
        env: env.clone(),
        admin,
        asset,
        token,
        sac,
        vault,
    }
}

impl Setup<'_> {
    pub fn user(&self, funds: i128) -> Address {
        let u = Address::generate(&self.env);
        if funds > 0 {
            self.sac.mint(&u, &funds);
        }
        u
    }

    pub fn deposit(&self, user: &Address, amount: i128) -> i128 {
        self.vault.deposit(&amount, user, user, user)
    }

    pub fn advance(&self, seconds: u64) {
        let now = self.env.ledger().timestamp();
        self.env.ledger().set_timestamp(now + seconds);
        let seq = self.env.ledger().sequence();
        self.env
            .ledger()
            .set_sequence_number(seq + (seconds / 5) as u32);
    }
}

/// Events emitted by `contract` during the last invocation, as (topics, data).
pub fn events_of(
    env: &Env,
    contract: &Address,
) -> std::vec::Vec<(std::vec::Vec<soroban_sdk::Val>, soroban_sdk::Val)> {
    use soroban_sdk::{testutils::Events, xdr, TryFromVal, Val};
    let all = env.events().all().filter_by_contract(contract);
    all.events()
        .iter()
        .map(|ev| {
            let xdr::ContractEventBody::V0(body) = &ev.body;
            let topics = body
                .topics
                .iter()
                .map(|t| Val::try_from_val(env, t).unwrap())
                .collect();
            (topics, Val::try_from_val(env, &body.data).unwrap())
        })
        .collect()
}

/// Name (first topic) of every event emitted by `contract` in the last call.
pub fn event_names(env: &Env, contract: &Address) -> std::vec::Vec<std::string::String> {
    use soroban_sdk::{Symbol, TryFromVal};
    events_of(env, contract)
        .into_iter()
        .map(|(t, _)| Symbol::try_from_val(env, &t[0]).unwrap().to_string())
        .collect()
}
