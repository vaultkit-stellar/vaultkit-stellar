//! With no strategy, VaultKit must behave exactly like OpenZeppelin's
//! reference vault: same results, same errors, same views, for thousands of
//! random operations across all offsets.

mod common;

use common::*;
use oz_reference_vault::{OzVault, OzVaultClient};
use soroban_sdk::{testutils::Address as _, Address, Env, String};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    /// Amount with a spread of magnitudes so rounding edges are common.
    fn amount(&mut self) -> i128 {
        match self.below(5) {
            0 => self.below(10) as i128,
            1 => self.below(1_000) as i128,
            2 => self.below(10_000_000) as i128,
            3 => self.below(10_000_000_000_000) as i128,
            _ => self.below(1_000_000_000_000_000) as i128,
        }
    }
}

fn deploy_oz<'a>(env: &Env, asset: &Address, offset: u32) -> OzVaultClient<'a> {
    let id = env.register(
        OzVault,
        (
            String::from_str(env, "OZ"),
            String::from_str(env, "oz"),
            asset.clone(),
            offset,
        ),
    );
    OzVaultClient::new(env, &id)
}

/// Compares two `try_` results: both succeed with equal values, or both fail
/// with the same error.
macro_rules! same {
    ($ctx:expr, $a:expr, $b:expr) => {{
        let a = $a;
        let b = $b;
        match (&a, &b) {
            (Ok(Ok(x)), Ok(Ok(y))) => assert_eq!(x, y, "{}: values differ", $ctx),
            (Err(Ok(x)), Err(Ok(y))) => {
                assert_eq!(x, y, "{}: errors differ", $ctx)
            }
            (Err(_), Err(_)) => {}
            _ => panic!("{}: vaultkit {:?} vs reference {:?}", $ctx, a, b),
        }
        #[allow(unused)]
        let ok: bool = a.is_ok();
        ok
    }};
}

fn run(seed: u64, offset: u32, steps: usize) {
    let env = new_env();
    let admin = Address::generate(&env);
    // Each vault gets its own (identical) asset so the users' balances of
    // one cannot affect the other.
    let (asset, token, sac) = new_asset(&env);
    let (asset2, token2, sac2) = new_asset(&env);
    let vk = deploy_vault(&env, &admin, &asset, offset, i128::MAX);
    let oz = deploy_oz(&env, &asset2, offset);

    let users: [Address; 4] = core::array::from_fn(|_| Address::generate(&env));
    let donor = Address::generate(&env);
    for u in users.iter().chain(core::iter::once(&donor)) {
        sac.mint(u, &4_000_000_000_000_000_000);
        sac2.mint(u, &4_000_000_000_000_000_000);
    }

    assert_eq!(vk.decimals(), oz.decimals());
    let mut rng = Rng(seed);
    let mut ok = 0usize;

    for step in 0..steps {
        let u = &users[rng.below(4) as usize];
        let r = &users[rng.below(4) as usize];
        let ctx = std::format!("seed {seed} offset {offset} step {step}");
        let amount = rng.amount();
        let succeeded = match rng.below(9) {
            0 | 1 => same!(
                &ctx,
                vk.try_deposit(&amount, r, u, u),
                oz.try_deposit(&amount, r, u, u)
            ),
            2 => same!(
                &ctx,
                vk.try_mint(&amount, r, u, u),
                oz.try_mint(&amount, r, u, u)
            ),
            3 => {
                let a = vk.max_withdraw(u).min(amount);
                same!(
                    &ctx,
                    vk.try_withdraw(&a, r, u, u),
                    oz.try_withdraw(&a, r, u, u)
                )
            }
            4 => {
                let s = vk.max_redeem(u).min(amount);
                same!(&ctx, vk.try_redeem(&s, r, u, u), oz.try_redeem(&s, r, u, u))
            }
            5 => same!(
                &ctx,
                vk.try_withdraw(&amount, r, u, u),
                oz.try_withdraw(&amount, r, u, u)
            ),
            6 => same!(
                &ctx,
                vk.try_redeem(&amount, r, u, u),
                oz.try_redeem(&amount, r, u, u)
            ),
            7 => {
                // Donation straight to both vaults: changes the share price.
                let d = rng.amount() / 1000;
                token.transfer(&donor, &vk.address, &d);
                token2.transfer(&donor, &oz.address, &d);
                true
            }
            _ => {
                // Share transfer between users.
                let s = vk.balance(u).min(amount);
                vk.transfer(u, r, &s);
                oz.transfer(u, r, &s);
                true
            }
        };
        if succeeded {
            ok += 1;
        }

        // Views must agree after every step.
        assert_eq!(vk.total_assets(), oz.total_assets(), "{ctx}: total_assets");
        assert_eq!(vk.total_supply(), oz.total_supply(), "{ctx}: total_supply");
        let probe = rng.amount();
        same!(
            &ctx,
            vk.try_convert_to_shares(&probe),
            oz.try_convert_to_shares(&probe)
        );
        same!(
            &ctx,
            vk.try_convert_to_assets(&probe),
            oz.try_convert_to_assets(&probe)
        );
        same!(
            &ctx,
            vk.try_preview_deposit(&probe),
            oz.try_preview_deposit(&probe)
        );
        same!(
            &ctx,
            vk.try_preview_mint(&probe),
            oz.try_preview_mint(&probe)
        );
        same!(
            &ctx,
            vk.try_preview_withdraw(&probe),
            oz.try_preview_withdraw(&probe)
        );
        same!(
            &ctx,
            vk.try_preview_redeem(&probe),
            oz.try_preview_redeem(&probe)
        );
        for x in &users {
            assert_eq!(vk.balance(x), oz.balance(x), "{ctx}: balance");
            assert_eq!(token.balance(x), token2.balance(x), "{ctx}: asset balance");
            assert_eq!(
                vk.max_withdraw(x),
                oz.max_withdraw(x),
                "{ctx}: max_withdraw"
            );
            assert_eq!(vk.max_redeem(x), oz.max_redeem(x), "{ctx}: max_redeem");
        }
        assert_eq!(vk.max_deposit(u), oz.max_deposit(u), "{ctx}: max_deposit");
        assert_eq!(vk.max_mint(u), oz.max_mint(u), "{ctx}: max_mint");
    }
    // The run must exercise successful paths, not only errors.
    assert!(ok > steps / 3, "only {ok} of {steps} operations succeeded");
}

#[test]
fn matches_reference_offset_0() {
    for seed in 1..=3 {
        run(seed * 7919, 0, 1000);
    }
}

#[test]
fn matches_reference_offset_3() {
    for seed in 1..=3 {
        run(seed * 104_729, 3, 1000);
    }
}

#[test]
fn matches_reference_all_offsets() {
    for offset in 0..=10 {
        run(0xDEAD_BEEF ^ offset as u64, offset, 200);
    }
}

#[test]
fn negative_amounts_rejected_like_reference() {
    let env = new_env();
    let admin = Address::generate(&env);
    let (asset, _token, sac) = new_asset(&env);
    let vk = deploy_vault(&env, &admin, &asset, 0, i128::MAX);
    let oz = deploy_oz(&env, &asset, 0);
    // Only failures are exercised here, so a shared asset is fine.
    let u = Address::generate(&env);
    sac.mint(&u, &1_000);
    same!(
        "deposit",
        vk.try_deposit(&-1, &u, &u, &u),
        oz.try_deposit(&-1, &u, &u, &u)
    );
    same!(
        "mint",
        vk.try_mint(&-1, &u, &u, &u),
        oz.try_mint(&-1, &u, &u, &u)
    );
    same!(
        "withdraw",
        vk.try_withdraw(&-1, &u, &u, &u),
        oz.try_withdraw(&-1, &u, &u, &u)
    );
    same!(
        "redeem",
        vk.try_redeem(&-1, &u, &u, &u),
        oz.try_redeem(&-1, &u, &u, &u)
    );
    same!(
        "c2s",
        vk.try_convert_to_shares(&-1),
        oz.try_convert_to_shares(&-1)
    );
    same!(
        "c2a",
        vk.try_convert_to_assets(&-1),
        oz.try_convert_to_assets(&-1)
    );
}
