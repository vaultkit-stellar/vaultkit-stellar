//! Factory tests run the real compiled wasm of the vault and stream strategy.
//! Build them first with `stellar contract build`.

use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    Address, BytesN, Env, String,
};
use vaultkit_factory::{Factory, FactoryClient};
use vaultkit_strategy_stream::StreamStrategyClient;
use vaultkit_vault::VaultContractClient;

const VAULT_WASM: &[u8] =
    include_bytes!("../../../target/wasm32v1-none/release/vaultkit_vault.wasm");
const STREAM_WASM: &[u8] =
    include_bytes!("../../../target/wasm32v1-none/release/vaultkit_strategy_stream.wasm");

struct T<'a> {
    env: Env,
    factory: FactoryClient<'a>,
    asset: Address,
    sac: StellarAssetClient<'a>,
    token: TokenClient<'a>,
}

fn setup() -> T<'static> {
    let env: &'static Env = Box::leak(Box::new(Env::default()));
    env.mock_all_auths();
    env.cost_estimate().budget().reset_unlimited();
    env.ledger().set_timestamp(1_700_000_000);
    let vault_hash: BytesN<32> = env.deployer().upload_contract_wasm(VAULT_WASM);
    let stream_hash: BytesN<32> = env.deployer().upload_contract_wasm(STREAM_WASM);
    let id = env.register(Factory, (vault_hash, stream_hash));
    let issuer = Address::generate(env);
    let sac = env.register_stellar_asset_contract_v2(issuer);
    let asset = sac.address();
    T {
        env: env.clone(),
        factory: FactoryClient::new(env, &id),
        sac: StellarAssetClient::new(env, &asset),
        token: TokenClient::new(env, &asset),
        asset,
    }
}

fn s(env: &Env, v: &str) -> String {
    String::from_str(env, v)
}

#[test]
fn creates_vault_without_strategy() {
    let t = setup();
    let admin = Address::generate(&t.env);
    let r = t.factory.create_vault(
        &admin,
        &t.asset,
        &s(&t.env, "Demo USDC"),
        &s(&t.env, "vkUSDC"),
        &2,
        &1_000_000_0000000,
        &None,
    );
    assert_eq!(t.env.auths()[0].0, admin);
    assert_eq!(r.index, 0);
    assert_eq!(r.strategy, None);
    let v = VaultContractClient::new(&t.env, &r.address);
    assert_eq!(v.admin(), admin);
    assert_eq!(v.manager(), admin);
    assert_eq!(v.query_asset(), t.asset);
    assert_eq!(v.decimals(), 9);
    assert_eq!(v.deposit_cap(), 1_000_000_0000000);
    assert_eq!(t.factory.vault_count(), 1);
}

#[test]
fn creates_vault_with_stream_and_runs_full_flow() {
    let t = setup();
    let admin = Address::generate(&t.env);
    let r = t.factory.create_vault(
        &admin,
        &t.asset,
        &s(&t.env, "Demo XLM"),
        &s(&t.env, "vkXLM"),
        &0,
        &i128::MAX,
        &Some(admin.clone()),
    );
    let strategy = r.strategy.clone().expect("strategy");
    let v = VaultContractClient::new(&t.env, &r.address);
    let st = StreamStrategyClient::new(&t.env, &strategy);
    assert_eq!(v.strategy(), Some(strategy.clone()));
    assert_eq!(st.vault(), r.address);
    assert_eq!(st.sponsor(), admin);

    // The factory holds no role in the vault.
    assert_ne!(v.admin(), t.factory.address);
    assert_ne!(v.manager(), t.factory.address);

    // create -> deposit -> earn -> withdraw more than deposited
    let alice = Address::generate(&t.env);
    t.sac.mint(&alice, &100_0000000);
    t.sac.mint(&admin, &10_0000000);
    v.deposit(&100_0000000, &alice, &alice, &alice);
    v.invest(&90_0000000);
    let now = t.env.ledger().timestamp();
    st.fund(&10_0000000, &(now + 600));
    t.env.ledger().set_timestamp(now + 600);
    v.sync();
    let shares = v.balance(&alice);
    let out = v.redeem(&shares, &alice, &alice, &alice);
    assert!(out > 100_0000000, "redeemed {out}");
    assert_eq!(t.token.balance(&alice), out);
}

#[test]
fn lists_vaults_with_pagination() {
    let t = setup();
    let admin = Address::generate(&t.env);
    for i in 0..7 {
        let name = std::format!("Vault {i}");
        t.factory.create_vault(
            &admin,
            &t.asset,
            &s(&t.env, &name),
            &s(&t.env, "vk"),
            &0,
            &i128::MAX,
            &None,
        );
    }
    assert_eq!(t.factory.vault_count(), 7);
    let p1 = t.factory.list_vaults(&0, &3);
    let p2 = t.factory.list_vaults(&3, &3);
    let p3 = t.factory.list_vaults(&6, &3);
    assert_eq!((p1.len(), p2.len(), p3.len()), (3, 3, 1));
    assert_eq!(p2.get(0).unwrap().index, 3);
    assert_eq!(p3.get(0).unwrap().name, s(&t.env, "Vault 6"));
    assert_eq!(t.factory.list_vaults(&10, &5).len(), 0);
    // Page size is capped.
    assert_eq!(t.factory.list_vaults(&0, &1000).len(), 7);
    let all: std::vec::Vec<Address> = t
        .factory
        .list_vaults(&0, &10)
        .iter()
        .map(|r| r.address)
        .collect();
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a, b);
        }
    }
    assert_eq!(t.factory.get_vault(&2).unwrap().index, 2);
    assert_eq!(t.factory.get_vault(&99), None);
    t.factory.extend_records(&0, &50);
}

#[test]
fn requires_admin_auth_and_valid_metadata() {
    let t = setup();
    let admin = Address::generate(&t.env);
    assert!(t
        .factory
        .try_create_vault(
            &admin,
            &t.asset,
            &s(&t.env, ""),
            &s(&t.env, "x"),
            &0,
            &1,
            &None
        )
        .is_err());
    t.env.set_auths(&[]);
    assert!(t
        .factory
        .try_create_vault(
            &admin,
            &t.asset,
            &s(&t.env, "a"),
            &s(&t.env, "b"),
            &0,
            &1,
            &None
        )
        .is_err());
}

#[test]
fn invalid_vault_settings_fail() {
    let t = setup();
    let admin = Address::generate(&t.env);
    assert!(t
        .factory
        .try_create_vault(
            &admin,
            &t.asset,
            &s(&t.env, "a"),
            &s(&t.env, "b"),
            &11,
            &1,
            &None
        )
        .is_err());
    assert!(t
        .factory
        .try_create_vault(
            &admin,
            &t.asset,
            &s(&t.env, "a"),
            &s(&t.env, "b"),
            &0,
            &0,
            &None
        )
        .is_err());
    assert_eq!(t.factory.vault_count(), 0);
}
