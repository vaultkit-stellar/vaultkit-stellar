//! The individual checks. Each pushes a message for every property that does
//! not hold; an empty list means the check passed.

use std::format;
use std::string::String;
use std::vec::Vec;

use soroban_sdk::{
    testutils::{AuthorizedFunction, Events, MockAuth, MockAuthInvoke},
    xdr, Address, Env, IntoVal, Map, Symbol, TryFromVal, Val,
};

use crate::{Harness, Kit};

type Failures = Vec<String>;

macro_rules! ensure {
    ($f:expr, $cond:expr, $($arg:tt)*) => {
        if !$cond {
            $f.push(format!($($arg)*));
        }
    };
}

/// Value of a successful `try_` call.
fn val<T, A, B>(r: Result<Result<T, A>, B>) -> Option<T> {
    match r {
        Ok(Ok(v)) => Some(v),
        _ => None,
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    /// Amount with magnitudes from 1 unit to 100,000 tokens.
    fn amount(&mut self) -> i128 {
        let max = match self.below(5) {
            0 => 10,
            1 => 10_000,
            2 => 10_000_000,
            3 => 10_000_000_000,
            _ => 1_000_000_000_000,
        };
        1 + self.below(max) as i128
    }
}

const FUNDS: i128 = 1_000_000_000_000_000; // 100M tokens of 7 decimals

/// Harness with a deposit and a donation so the share price is not 1:1 and
/// rounding matters.
fn priced<F>(k: &Kit<F>) -> Harness
where
    F: Fn(&Env, &Address, &Address) -> Address,
{
    let h = k.harness();
    let seeder = h.user(FUNDS);
    let v = h.vault();
    if val(v.try_deposit(&1_000_0000007, &seeder, &seeder, &seeder)).is_none() {
        panic!("setup: depositing 1,000 tokens into a fresh vault failed");
    }
    h.token().transfer(&seeder, &h.vault_id, &333_3333331);
    h
}

// ---------------------------------------------------------------- interface

pub fn interface<F>(k: &Kit<F>, f: &mut Failures)
where
    F: Fn(&Env, &Address, &Address) -> Address,
{
    let h = k.harness();
    let v = h.vault();
    let u = h.user(FUNDS);

    match val(v.try_query_asset()) {
        Some(a) => ensure!(f, a == h.asset, "query_asset returned a different address"),
        None => f.push("query_asset failed".into()),
    }
    ensure!(
        f,
        val(v.try_total_supply()) == Some(0),
        "a fresh vault must have total_supply 0"
    );
    ensure!(
        f,
        val(v.try_total_assets()) == Some(0),
        "a fresh vault must have total_assets 0"
    );
    match val(v.try_decimals()) {
        Some(d) => ensure!(f, d >= 7, "decimals {d} is below the asset's 7 decimals"),
        None => f.push("decimals failed".into()),
    }
    ensure!(f, val(v.try_name()).is_some(), "name failed");
    ensure!(f, val(v.try_symbol()).is_some(), "symbol failed");
    for (name, ok) in [
        (
            "convert_to_shares",
            val(v.try_convert_to_shares(&1_0000000)).is_some(),
        ),
        (
            "convert_to_assets",
            val(v.try_convert_to_assets(&1_0000000)).is_some(),
        ),
        (
            "preview_deposit",
            val(v.try_preview_deposit(&1_0000000)).is_some(),
        ),
        (
            "preview_mint",
            val(v.try_preview_mint(&1_0000000)).is_some(),
        ),
        (
            "preview_withdraw",
            val(v.try_preview_withdraw(&1_0000000)).is_some(),
        ),
        (
            "preview_redeem",
            val(v.try_preview_redeem(&1_0000000)).is_some(),
        ),
        ("max_deposit", val(v.try_max_deposit(&u)).is_some()),
        ("max_mint", val(v.try_max_mint(&u)).is_some()),
    ] {
        ensure!(f, ok, "{name} failed on a fresh vault");
    }
    ensure!(
        f,
        val(v.try_max_withdraw(&u)) == Some(0),
        "max_withdraw must be 0 for an account without shares"
    );
    ensure!(
        f,
        val(v.try_max_redeem(&u)) == Some(0),
        "max_redeem must be 0 for an account without shares"
    );

    // Each state-changing function works once and moves the right amounts.
    let Some(shares) = val(v.try_deposit(&10_0000000, &u, &u, &u)) else {
        f.push("deposit of 10 tokens into a fresh vault failed".into());
        return;
    };
    ensure!(f, shares > 0, "deposit of 10 tokens minted no shares");
    ensure!(
        f,
        v.balance(&u) == shares,
        "deposit returned {shares} but the share balance is {}",
        v.balance(&u)
    );
    ensure!(
        f,
        v.total_supply() == shares,
        "total_supply does not equal the shares minted"
    );
    ensure!(
        f,
        v.total_assets() == 10_0000000,
        "total_assets did not increase by the deposit"
    );
    ensure!(
        f,
        val(v.try_mint(&1_000, &u, &u, &u)).is_some(),
        "mint failed"
    );
    ensure!(
        f,
        val(v.try_withdraw(&1_0000000, &u, &u, &u)).is_some(),
        "withdraw failed"
    );
    let rs = v.max_redeem(&u) / 4;
    ensure!(
        f,
        val(v.try_redeem(&rs, &u, &u, &u)).is_some(),
        "redeem of {rs} shares failed"
    );
}

// ---------------------------------------------------------------- rounding

pub fn rounding<F>(k: &Kit<F>, f: &mut Failures)
where
    F: Fn(&Env, &Address, &Address) -> Address,
{
    let h = priced(k);
    let v = h.vault();
    let mut rng = Rng(k.config().seed ^ 0x0001);
    for _ in 0..k.config().cases {
        let a = rng.amount();
        let s = rng.amount();
        let (Some(pd), Some(pw), Some(cs)) = (
            val(v.try_preview_deposit(&a)),
            val(v.try_preview_withdraw(&a)),
            val(v.try_convert_to_shares(&a)),
        ) else {
            f.push(format!("previews for {a} assets failed"));
            continue;
        };
        let (Some(pr), Some(pm), Some(ca)) = (
            val(v.try_preview_redeem(&s)),
            val(v.try_preview_mint(&s)),
            val(v.try_convert_to_assets(&s)),
        ) else {
            f.push(format!("previews for {s} shares failed"));
            continue;
        };
        ensure!(f, pd <= cs, "preview_deposit({a}) = {pd} is above convert_to_shares = {cs}: deposit must round down");
        ensure!(f, pw >= cs, "preview_withdraw({a}) = {pw} is below convert_to_shares = {cs}: withdraw must round up");
        ensure!(
            f,
            pr <= ca,
            "preview_redeem({s}) = {pr} is above convert_to_assets = {ca}: redeem must round down"
        );
        ensure!(
            f,
            pm >= ca,
            "preview_mint({s}) = {pm} is below convert_to_assets = {ca}: mint must round up"
        );
        ensure!(
            f,
            pd <= pw,
            "preview_deposit({a}) = {pd} exceeds preview_withdraw = {pw}"
        );
        ensure!(
            f,
            pr <= pm,
            "preview_redeem({s}) = {pr} exceeds preview_mint = {pm}"
        );
        if let Some(back) = val(v.try_preview_redeem(&pd)) {
            ensure!(
                f,
                back <= a,
                "depositing {a} then redeeming would return {back}: value created"
            );
        }
        if let Some(cost) = val(v.try_preview_mint(&pd)) {
            ensure!(
                f,
                cost <= a,
                "minting the {pd} shares that {a} deposits would cost {cost} > {a}"
            );
        }
        if let Some(burn) = val(v.try_preview_withdraw(&pr)) {
            ensure!(
                f,
                burn <= s,
                "withdrawing the {pr} assets that {s} shares redeem would burn {burn} > {s}"
            );
        }
        if let Some(back) = val(v.try_convert_to_assets(&cs)) {
            ensure!(
                f,
                back <= a,
                "convert_to_assets(convert_to_shares({a})) = {back} > {a}"
            );
        }
        if let Some(back) = val(v.try_convert_to_shares(&ca)) {
            ensure!(
                f,
                back <= s,
                "convert_to_shares(convert_to_assets({s})) = {back} > {s}"
            );
        }
    }
    // Real round trips.
    let u = h.user(FUNDS);
    for _ in 0..(k.config().cases / 4).max(4) {
        let a = rng.amount();
        if let Some(shares) = val(v.try_deposit(&a, &u, &u, &u)) {
            if shares > 0 {
                if let Some(out) = val(v.try_redeem(&shares, &u, &u, &u)) {
                    ensure!(
                        f,
                        out <= a,
                        "deposited {a}, redeemed {shares} shares for {out}"
                    );
                }
            }
        }
        let s = rng.amount();
        if let Some(cost) = val(v.try_mint(&s, &u, &u, &u)) {
            if let Some(out) = val(v.try_redeem(&s, &u, &u, &u)) {
                ensure!(
                    f,
                    out <= cost,
                    "minted {s} shares for {cost}, redeemed for {out}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------- previews

pub fn previews<F>(k: &Kit<F>, f: &mut Failures)
where
    F: Fn(&Env, &Address, &Address) -> Address,
{
    let h = priced(k);
    let v = h.vault();
    let t = h.token();
    let u = h.user(FUNDS);
    let mut rng = Rng(k.config().seed ^ 0x0002);
    // Start with a position so withdrawals have something to work with.
    let _ = v.try_deposit(&10_000_0000000, &u, &u, &u);
    for _ in 0..k.config().cases {
        let assets_before = t.balance(&u);
        let shares_before = v.balance(&u);
        match rng.below(4) {
            0 => {
                let a = rng.amount();
                let p = v.preview_deposit(&a);
                if let Some(r) = val(v.try_deposit(&a, &u, &u, &u)) {
                    ensure!(f, r == p, "deposit({a}) returned {r}, preview said {p}");
                    ensure!(
                        f,
                        t.balance(&u) == assets_before - a,
                        "deposit({a}) took {} assets",
                        assets_before - t.balance(&u)
                    );
                    ensure!(
                        f,
                        v.balance(&u) == shares_before + r,
                        "deposit({a}) minted {} shares but returned {r}",
                        v.balance(&u) - shares_before
                    );
                }
            }
            1 => {
                let s = rng.amount();
                let p = v.preview_mint(&s);
                if let Some(r) = val(v.try_mint(&s, &u, &u, &u)) {
                    ensure!(f, r == p, "mint({s}) cost {r}, preview said {p}");
                    ensure!(
                        f,
                        t.balance(&u) == assets_before - r,
                        "mint({s}) returned {r} but took {}",
                        assets_before - t.balance(&u)
                    );
                    ensure!(
                        f,
                        v.balance(&u) == shares_before + s,
                        "mint({s}) minted {}",
                        v.balance(&u) - shares_before
                    );
                }
            }
            2 => {
                let a = rng.amount().min(v.max_withdraw(&u));
                let p = v.preview_withdraw(&a);
                match val(v.try_withdraw(&a, &u, &u, &u)) {
                    Some(r) => {
                        ensure!(f, r == p, "withdraw({a}) burned {r}, preview said {p}");
                        ensure!(
                            f,
                            t.balance(&u) == assets_before + a,
                            "withdraw({a}) paid {}",
                            t.balance(&u) - assets_before
                        );
                        ensure!(
                            f,
                            v.balance(&u) == shares_before - r,
                            "withdraw({a}) returned {r} but burned {}",
                            shares_before - v.balance(&u)
                        );
                    }
                    None => f.push(format!(
                        "withdraw({a}) failed although max_withdraw allows it"
                    )),
                }
            }
            _ => {
                let s = rng.amount().min(v.max_redeem(&u));
                let p = v.preview_redeem(&s);
                if p == 0 && s > 0 {
                    continue;
                }
                match val(v.try_redeem(&s, &u, &u, &u)) {
                    Some(r) => {
                        ensure!(f, r == p, "redeem({s}) paid {r}, preview said {p}");
                        ensure!(
                            f,
                            t.balance(&u) == assets_before + r,
                            "redeem({s}) returned {r} but paid {}",
                            t.balance(&u) - assets_before
                        );
                        ensure!(
                            f,
                            v.balance(&u) == shares_before - s,
                            "redeem({s}) burned {}",
                            shares_before - v.balance(&u)
                        );
                    }
                    None => f.push(format!("redeem({s}) failed although max_redeem allows it")),
                }
            }
        }
    }
}

// ---------------------------------------------------------------- zero and max

pub fn zero_and_max<F>(k: &Kit<F>, f: &mut Failures)
where
    F: Fn(&Env, &Address, &Address) -> Address,
{
    let h = priced(k);
    let v = h.vault();
    let t = h.token();
    let u = h.user(FUNDS);

    for (name, r) in [
        ("convert_to_shares(0)", val(v.try_convert_to_shares(&0))),
        ("convert_to_assets(0)", val(v.try_convert_to_assets(&0))),
        ("preview_deposit(0)", val(v.try_preview_deposit(&0))),
        ("preview_mint(0)", val(v.try_preview_mint(&0))),
        ("preview_withdraw(0)", val(v.try_preview_withdraw(&0))),
        ("preview_redeem(0)", val(v.try_preview_redeem(&0))),
    ] {
        ensure!(f, r == Some(0), "{name} must be 0, got {r:?}");
    }

    let supply = v.total_supply();
    if let Some(r) = val(v.try_deposit(&0, &u, &u, &u)) {
        ensure!(
            f,
            r == 0 && v.total_supply() == supply,
            "deposit(0) minted shares"
        );
    }
    if let Some(r) = val(v.try_mint(&0, &u, &u, &u)) {
        ensure!(f, r == 0, "mint(0) took {r} assets");
    }

    // Negative amounts must be rejected everywhere.
    for (name, failed) in [
        ("deposit(-1)", val(v.try_deposit(&-1, &u, &u, &u)).is_none()),
        ("mint(-1)", val(v.try_mint(&-1, &u, &u, &u)).is_none()),
        (
            "withdraw(-1)",
            val(v.try_withdraw(&-1, &u, &u, &u)).is_none(),
        ),
        ("redeem(-1)", val(v.try_redeem(&-1, &u, &u, &u)).is_none()),
        (
            "preview_deposit(-1)",
            val(v.try_preview_deposit(&-1)).is_none(),
        ),
        ("preview_mint(-1)", val(v.try_preview_mint(&-1)).is_none()),
        (
            "preview_withdraw(-1)",
            val(v.try_preview_withdraw(&-1)).is_none(),
        ),
        (
            "preview_redeem(-1)",
            val(v.try_preview_redeem(&-1)).is_none(),
        ),
        (
            "convert_to_shares(-1)",
            val(v.try_convert_to_shares(&-1)).is_none(),
        ),
        (
            "convert_to_assets(-1)",
            val(v.try_convert_to_assets(&-1)).is_none(),
        ),
    ] {
        ensure!(f, failed, "{name} must be rejected");
    }

    // Maximum inputs never produce negative results.
    for (name, r) in [
        (
            "preview_deposit(i128::MAX)",
            val(v.try_preview_deposit(&i128::MAX)),
        ),
        (
            "preview_mint(i128::MAX)",
            val(v.try_preview_mint(&i128::MAX)),
        ),
        (
            "preview_withdraw(i128::MAX)",
            val(v.try_preview_withdraw(&i128::MAX)),
        ),
        (
            "preview_redeem(i128::MAX)",
            val(v.try_preview_redeem(&i128::MAX)),
        ),
        (
            "convert_to_shares(i128::MAX)",
            val(v.try_convert_to_shares(&i128::MAX)),
        ),
        (
            "convert_to_assets(i128::MAX)",
            val(v.try_convert_to_assets(&i128::MAX)),
        ),
    ] {
        if let Some(x) = r {
            ensure!(f, x >= 0, "{name} returned a negative value {x}");
        }
    }
    ensure!(
        f,
        val(v.try_deposit(&i128::MAX, &u, &u, &u)).is_none(),
        "deposit(i128::MAX) succeeded"
    );

    // Limits on deposits.
    let md = v.max_deposit(&u);
    ensure!(f, md >= 0, "max_deposit is negative");
    if md < FUNDS {
        ensure!(
            f,
            val(v.try_deposit(&(md + 1), &u, &u, &u)).is_none(),
            "deposit of max_deposit + 1 succeeded"
        );
    }
    let mm = v.max_mint(&u);
    ensure!(f, mm >= 0, "max_mint is negative");
    if mm < i128::MAX && val(v.try_preview_mint(&(mm + 1))).is_some_and(|c| c < FUNDS) {
        ensure!(
            f,
            val(v.try_mint(&(mm + 1), &u, &u, &u)).is_none(),
            "mint of max_mint + 1 succeeded"
        );
    }

    // Limits on exits, for a holder.
    let _ = v.try_deposit(&5_000_0000000, &u, &u, &u);
    let bal = v.balance(&u);
    let mw = v.max_withdraw(&u);
    let mr = v.max_redeem(&u);
    ensure!(
        f,
        mr <= bal,
        "max_redeem {mr} exceeds the share balance {bal}"
    );
    if let Some(worth) = val(v.try_convert_to_assets(&bal)) {
        ensure!(
            f,
            mw <= worth,
            "max_withdraw {mw} exceeds the value of the shares {worth}"
        );
    }
    ensure!(
        f,
        val(v.try_withdraw(&(mw + 1), &u, &u, &u)).is_none(),
        "withdraw of max_withdraw + 1 succeeded"
    );
    ensure!(
        f,
        val(v.try_redeem(&(mr + 1), &u, &u, &u)).is_none(),
        "redeem of max_redeem + 1 succeeded"
    );
    let before = t.balance(&u);
    match val(v.try_withdraw(&mw, &u, &u, &u)) {
        Some(_) => ensure!(
            f,
            t.balance(&u) == before + mw,
            "withdraw(max_withdraw) paid the wrong amount"
        ),
        None => f.push(format!("withdraw(max_withdraw = {mw}) failed")),
    }
    let mr = v.max_redeem(&u);
    if mr > 0 {
        ensure!(
            f,
            val(v.try_redeem(&mr, &u, &u, &u)).is_some(),
            "redeem(max_redeem = {mr}) failed"
        );
    }
}

// ---------------------------------------------------------------- authorization

fn has_root_auth(env: &Env, who: &Address, contract: &Address, func: &str) -> bool {
    let want = Symbol::new(env, func);
    env.auths().iter().any(|(addr, inv)| {
        addr == who
            && matches!(&inv.function,
                AuthorizedFunction::Contract((c, name, _)) if c == contract && *name == want)
    })
}

pub fn authorization<F>(k: &Kit<F>, f: &mut Failures)
where
    F: Fn(&Env, &Address, &Address) -> Address,
{
    let h = k.harness();
    let env = &h.env;
    let v = h.vault();
    let t = h.token();
    let victim = h.user(FUNDS);
    let attacker = h.user(FUNDS);

    // The operator must authorize deposits and withdrawals.
    if val(v.try_deposit(&1_000_0000000, &victim, &victim, &victim)).is_none() {
        f.push("setup deposit failed".into());
        return;
    }
    ensure!(
        f,
        has_root_auth(env, &victim, &h.vault_id, "deposit"),
        "deposit does not require the operator's authorization"
    );
    let _ = v.try_withdraw(&1_0000000, &victim, &victim, &victim);
    ensure!(
        f,
        has_root_auth(env, &victim, &h.vault_id, "withdraw"),
        "withdraw does not require the operator's authorization"
    );
    let rs = v.max_redeem(&victim) / 10;
    let _ = v.try_redeem(&rs, &victim, &victim, &victim);
    ensure!(
        f,
        has_root_auth(env, &victim, &h.vault_id, "redeem"),
        "redeem does not require the operator's authorization"
    );
    let _ = v.try_mint(&1_000, &victim, &victim, &victim);
    ensure!(
        f,
        has_root_auth(env, &victim, &h.vault_id, "mint"),
        "mint does not require the operator's authorization"
    );

    let victim_shares = v.balance(&victim);
    let victim_assets = t.balance(&victim);

    // Nobody signs: no state-changing call may succeed.
    env.set_auths(&[]);
    ensure!(
        f,
        val(v.try_withdraw(&1_0000000, &attacker, &victim, &victim)).is_none(),
        "withdraw succeeded with no authorization"
    );
    ensure!(
        f,
        val(v.try_redeem(&rs, &attacker, &victim, &victim)).is_none(),
        "redeem succeeded with no authorization"
    );
    ensure!(
        f,
        val(v.try_deposit(&1_0000000, &attacker, &victim, &victim)).is_none(),
        "deposit succeeded with no authorization"
    );
    ensure!(
        f,
        val(v.try_mint(&1_000, &attacker, &victim, &victim)).is_none(),
        "mint succeeded with no authorization"
    );

    // The attacker signs only their own call, naming the victim as owner/from.
    let only_attacker = |func: &'static str, args: soroban_sdk::Vec<Val>| {
        env.set_auths(&[]);
        env.mock_auths(&[MockAuth {
            address: &attacker,
            invoke: &MockAuthInvoke {
                contract: &h.vault_id,
                fn_name: func,
                args,
                sub_invokes: &[],
            },
        }]);
    };
    let a = 1_0000000i128;
    only_attacker(
        "withdraw",
        (a, attacker.clone(), victim.clone(), attacker.clone()).into_val(env),
    );
    ensure!(
        f,
        val(v.try_withdraw(&a, &attacker, &victim, &attacker)).is_none(),
        "an operator withdrew another owner's assets without a share allowance"
    );
    only_attacker(
        "redeem",
        (rs, attacker.clone(), victim.clone(), attacker.clone()).into_val(env),
    );
    ensure!(
        f,
        val(v.try_redeem(&rs, &attacker, &victim, &attacker)).is_none(),
        "an operator redeemed another owner's shares without a share allowance"
    );
    only_attacker(
        "deposit",
        (a, attacker.clone(), victim.clone(), attacker.clone()).into_val(env),
    );
    ensure!(
        f,
        val(v.try_deposit(&a, &attacker, &victim, &attacker)).is_none(),
        "an operator deposited another account's assets without its approval"
    );
    only_attacker(
        "mint",
        (
            1_000i128,
            attacker.clone(),
            victim.clone(),
            attacker.clone(),
        )
            .into_val(env),
    );
    ensure!(
        f,
        val(v.try_mint(&1_000, &attacker, &victim, &attacker)).is_none(),
        "an operator minted with another account's assets without its approval"
    );

    env.mock_all_auths();
    ensure!(
        f,
        v.balance(&victim) == victim_shares,
        "the victim's shares changed"
    );
    ensure!(
        f,
        t.balance(&victim) == victim_assets,
        "the victim's assets changed"
    );
}

// ---------------------------------------------------------------- events

/// (topics, data) of events `contract` emitted in the last invocation.
fn events_of(env: &Env, contract: &Address) -> Vec<(Vec<Val>, Val)> {
    env.events()
        .all()
        .filter_by_contract(contract)
        .events()
        .iter()
        .map(|ev| {
            let xdr::ContractEventBody::V0(body) = &ev.body;
            (
                body.topics
                    .iter()
                    .map(|t| Val::try_from_val(env, t).unwrap())
                    .collect(),
                Val::try_from_val(env, &body.data).unwrap(),
            )
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn check_event(
    env: &Env,
    vault: &Address,
    f: &mut Failures,
    call: &str,
    name: &str,
    addrs: [&Address; 3],
    assets: i128,
    shares: i128,
) {
    let want = Symbol::new(env, name);
    let found: Vec<_> = events_of(env, vault)
        .into_iter()
        .filter(|(t, _)| {
            t.first()
                .and_then(|x| Symbol::try_from_val(env, x).ok())
                .is_some_and(|s| s == want)
        })
        .collect();
    let Some((topics, data)) = found.last() else {
        f.push(format!("{call} emitted no `{name}` event"));
        return;
    };
    ensure!(
        f,
        found.len() == 1,
        "{call} emitted {} `{name}` events",
        found.len()
    );
    if topics.len() != 4 {
        f.push(format!(
            "`{name}` event from {call} has {} topics, SEP-56 requires 4",
            topics.len()
        ));
        return;
    }
    let labels = match name {
        "deposit" => ["operator", "from", "receiver"],
        _ => ["operator", "receiver", "owner"],
    };
    for i in 0..3 {
        let got = Address::try_from_val(env, &topics[i + 1]).ok();
        ensure!(
            f,
            got.as_ref() == Some(addrs[i]),
            "`{name}` event from {call}: topic {} should be the {}",
            i + 1,
            labels[i]
        );
    }
    match Map::<Symbol, Val>::try_from_val(env, data) {
        Ok(m) => {
            let get = |k: &str| {
                m.get(Symbol::new(env, k))
                    .and_then(|x| i128::try_from_val(env, &x).ok())
            };
            ensure!(
                f,
                get("assets") == Some(assets),
                "`{name}` event from {call}: assets {:?}, expected {assets}",
                get("assets")
            );
            ensure!(
                f,
                get("shares") == Some(shares),
                "`{name}` event from {call}: shares {:?}, expected {shares}",
                get("shares")
            );
        }
        Err(_) => f.push(format!(
            "`{name}` event from {call}: data is not a map of assets and shares"
        )),
    }
}

pub fn events<F>(k: &Kit<F>, f: &mut Failures)
where
    F: Fn(&Env, &Address, &Address) -> Address,
{
    let h = priced(k);
    let env = &h.env;
    let v = h.vault();
    let op = h.user(FUNDS);
    let receiver = h.user(0);
    let other = h.user(0);

    let a = 123_4567891i128;
    let Some(s) = val(v.try_deposit(&a, &receiver, &op, &op)) else {
        f.push("deposit failed".into());
        return;
    };
    check_event(
        env,
        &h.vault_id,
        f,
        "deposit",
        "deposit",
        [&op, &op, &receiver],
        a,
        s,
    );

    let ms = 77_777i128;
    if let Some(cost) = val(v.try_mint(&ms, &receiver, &op, &op)) {
        check_event(
            env,
            &h.vault_id,
            f,
            "mint",
            "deposit",
            [&op, &op, &receiver],
            cost,
            ms,
        );
    }

    let wa = 10_0000003i128;
    if let Some(burned) = val(v.try_withdraw(&wa, &other, &receiver, &receiver)) {
        check_event(
            env,
            &h.vault_id,
            f,
            "withdraw",
            "withdraw",
            [&receiver, &other, &receiver],
            wa,
            burned,
        );
    } else {
        f.push("withdraw failed".into());
    }
    let rs = 1_000_003i128.min(v.max_redeem(&receiver));
    if let Some(paid) = val(v.try_redeem(&rs, &other, &receiver, &receiver)) {
        check_event(
            env,
            &h.vault_id,
            f,
            "redeem",
            "withdraw",
            [&receiver, &other, &receiver],
            paid,
            rs,
        );
    } else {
        f.push("redeem failed".into());
    }
}

// ---------------------------------------------------------------- donation attack

pub fn donation_attack<F>(k: &Kit<F>, f: &mut Failures)
where
    F: Fn(&Env, &Address, &Address) -> Address,
{
    let victim_amount = 1_000_0000000i128;
    for donation in [
        1_000i128,
        1_0000000,
        100_0000000,
        999_9999999,
        1_000_0000000,
        10_000_0000000,
    ] {
        let h = k.harness();
        let v = h.vault();
        let t = h.token();
        let attacker = h.user(FUNDS);
        let victim = h.user(victim_amount);
        let start = t.balance(&attacker);

        let seeded = val(v.try_deposit(&1, &attacker, &attacker, &attacker)).is_some()
            || val(v.try_mint(&1, &attacker, &attacker, &attacker)).is_some();
        if !seeded {
            continue; // the vault refuses dust deposits: the attack cannot start
        }
        t.transfer(&attacker, &h.vault_id, &donation);
        if val(v.try_deposit(&victim_amount, &victim, &victim, &victim)).is_none() {
            ensure!(
                f,
                t.balance(&victim) == victim_amount,
                "victim's failed deposit still took funds"
            );
            continue; // rejected deposit: the victim keeps their funds
        }
        let victim_shares = v.balance(&victim);
        ensure!(
            f,
            victim_shares > 0,
            "donation {donation}: victim deposit succeeded but minted 0 shares"
        );
        let shares = v.max_redeem(&attacker);
        if shares > 0 {
            let _ = v.try_redeem(&shares, &attacker, &attacker, &attacker);
        }
        let profit = t.balance(&attacker) - start;
        ensure!(f, profit <= 0, "donation {donation}: attacker profited {profit} from the victim's {victim_amount} deposit");
    }
}
