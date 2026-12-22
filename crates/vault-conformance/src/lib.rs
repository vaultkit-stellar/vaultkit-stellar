//! # vault-conformance
//!
//! A SEP-56 conformance kit you run against your own vault contract inside
//! `cargo test`, before deploying.
//!
//! ```ignore
//! use vault_conformance::Kit;
//!
//! #[test]
//! fn my_vault_conforms() {
//!     Kit::new(|env, asset, admin| {
//!         env.register(MyVault, (admin.clone(), asset.clone(), /* ... */))
//!     })
//!     .run()
//!     .assert_passed();
//! }
//! ```
//!
//! The closure deploys a fresh, empty vault for the given asset (a Stellar
//! Asset Contract with 7 decimals created by the kit) and returns its address.
//! The kit calls it many times, so each check starts from a clean vault.
//!
//! Checks: [`Check::Interface`], [`Check::Rounding`], [`Check::Previews`],
//! [`Check::ZeroAndMax`], [`Check::Authorization`], [`Check::Events`] and
//! [`Check::DonationAttack`]. Passing them is evidence of conformance, not a
//! security audit.

mod checks;
mod client;

use core::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::string::String;
use std::vec::Vec;

use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    Address, Env,
};

pub use client::{Sep56, Sep56Client};

/// One conformance check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Check {
    /// Every SEP-56 function exists and a fresh vault reports a sane state.
    Interface,
    /// Every preview and conversion rounds in the vault's favour.
    Rounding,
    /// Deposit, mint, withdraw and redeem return exactly what the previews
    /// said, and balances move by those amounts.
    Previews,
    /// Zero amounts, negative amounts, `max_*` limits and `i128::MAX` inputs.
    ZeroAndMax,
    /// Operators must authorize; nobody can move another account's assets or
    /// shares without an allowance.
    Authorization,
    /// `Deposit` and `Withdraw` events carry the SEP-56 topics and amounts.
    Events,
    /// An attacker cannot profit from donating to an empty vault.
    DonationAttack,
}

impl Check {
    /// All checks, in the order [`Kit::run`] runs them.
    pub const ALL: [Check; 7] = [
        Check::Interface,
        Check::Rounding,
        Check::Previews,
        Check::ZeroAndMax,
        Check::Authorization,
        Check::Events,
        Check::DonationAttack,
    ];

    /// Short machine-friendly name.
    pub fn name(&self) -> &'static str {
        match self {
            Check::Interface => "interface",
            Check::Rounding => "rounding",
            Check::Previews => "previews",
            Check::ZeroAndMax => "zero_and_max",
            Check::Authorization => "authorization",
            Check::Events => "events",
            Check::DonationAttack => "donation_attack",
        }
    }
}

/// Outcome of one check.
#[derive(Clone, Debug)]
pub struct CheckResult {
    pub check: Check,
    /// Human-readable descriptions of every property that did not hold.
    pub failures: Vec<String>,
}

impl CheckResult {
    pub fn passed(&self) -> bool {
        self.failures.is_empty()
    }
}

/// Outcome of a full run.
#[derive(Clone, Debug)]
pub struct Report {
    pub results: Vec<CheckResult>,
}

impl Report {
    /// True when every check passed.
    pub fn passed(&self) -> bool {
        self.results.iter().all(CheckResult::passed)
    }

    /// The result of `check`, if it ran.
    pub fn result(&self, check: Check) -> Option<&CheckResult> {
        self.results.iter().find(|r| r.check == check)
    }

    /// True when `check` ran and failed.
    pub fn failed(&self, check: Check) -> bool {
        self.result(check).is_some_and(|r| !r.passed())
    }

    /// Panics with the full report unless every check passed.
    pub fn assert_passed(&self) {
        if !self.passed() {
            panic!("SEP-56 conformance failed:\n{self}");
        }
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for r in &self.results {
            let mark = if r.passed() { "PASS" } else { "FAIL" };
            writeln!(f, "{mark} {}", r.check.name())?;
            for msg in &r.failures {
                writeln!(f, "     - {msg}")?;
            }
        }
        Ok(())
    }
}

/// Tuning for a run.
#[derive(Clone, Debug)]
pub struct Config {
    /// Seed for the pseudo-random amounts.
    pub seed: u64,
    /// Random cases per check where applicable.
    pub cases: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            seed: 0x5EED_CAFE,
            cases: 48,
        }
    }
}

/// A fresh environment with an asset, an admin and one vault.
pub struct Harness {
    pub env: Env,
    pub asset: Address,
    pub admin: Address,
    pub vault_id: Address,
}

impl Harness {
    /// Client for the vault under test.
    pub fn vault(&self) -> Sep56Client<'_> {
        Sep56Client::new(&self.env, &self.vault_id)
    }

    /// SEP-41 client for the underlying asset.
    pub fn token(&self) -> TokenClient<'_> {
        TokenClient::new(&self.env, &self.asset)
    }

    /// A new account holding `funds` of the asset.
    pub fn user(&self, funds: i128) -> Address {
        let u = Address::generate(&self.env);
        if funds > 0 {
            StellarAssetClient::new(&self.env, &self.asset).mint(&u, &funds);
        }
        u
    }
}

/// The conformance kit. See the crate documentation.
pub struct Kit<F>
where
    F: Fn(&Env, &Address, &Address) -> Address,
{
    deploy: F,
    config: Config,
}

impl<F> Kit<F>
where
    F: Fn(&Env, &Address, &Address) -> Address,
{
    /// `deploy(env, asset, admin)` must register a fresh, empty vault for
    /// `asset` and return its address.
    pub fn new(deploy: F) -> Self {
        Self {
            deploy,
            config: Config::default(),
        }
    }

    pub fn with_config(mut self, config: Config) -> Self {
        self.config = config;
        self
    }

    /// Creates a new environment and deploys a vault in it.
    pub fn harness(&self) -> Harness {
        let env = Env::default();
        env.mock_all_auths();
        env.cost_estimate().budget().reset_unlimited();
        env.ledger().set_timestamp(1_750_000_000);
        env.ledger().set_sequence_number(1_000);
        let issuer = Address::generate(&env);
        let asset = env.register_stellar_asset_contract_v2(issuer).address();
        let admin = Address::generate(&env);
        let vault_id = (self.deploy)(&env, &asset, &admin);
        Harness {
            env,
            asset,
            admin,
            vault_id,
        }
    }

    /// Runs every check.
    pub fn run(&self) -> Report {
        self.run_checks(&Check::ALL)
    }

    /// Runs the given checks.
    pub fn run_checks(&self, checks: &[Check]) -> Report {
        Report {
            results: checks.iter().map(|c| self.run_check(*c)).collect(),
        }
    }

    /// Runs one check. A panic inside the vault or the check counts as a
    /// failure with the panic message.
    pub fn run_check(&self, check: Check) -> CheckResult {
        let mut failures = Vec::new();
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            let mut f = Vec::new();
            match check {
                Check::Interface => checks::interface(self, &mut f),
                Check::Rounding => checks::rounding(self, &mut f),
                Check::Previews => checks::previews(self, &mut f),
                Check::ZeroAndMax => checks::zero_and_max(self, &mut f),
                Check::Authorization => checks::authorization(self, &mut f),
                Check::Events => checks::events(self, &mut f),
                Check::DonationAttack => checks::donation_attack(self, &mut f),
            }
            f
        }));
        match outcome {
            Ok(f) => failures.extend(f),
            Err(e) => {
                let msg = e
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "unknown panic".to_string());
                failures.push(format!("panicked: {msg}"));
            }
        }
        CheckResult { check, failures }
    }

    pub(crate) fn config(&self) -> &Config {
        &self.config
    }
}
