//! Property tests: round trips never create value, previews are consistent,
//! and large values never overflow silently.

use proptest::prelude::*;
use vault_math::{mul_div, MathError, Rounding, VaultState, MAX_OFFSET};

/// Realistic upper bound for balances: 10^30 stroops (10^23 whole tokens).
const BIG: i128 = 1_000_000_000_000_000_000_000_000_000_000;

fn state() -> impl Strategy<Value = VaultState> {
    (0..=MAX_OFFSET).prop_flat_map(|offset| {
        (0..BIG, 0..BIG).prop_map(move |(supply, assets)| VaultState::new(supply, assets, offset))
    })
}

/// Reference 256-bit check using u128 split when both fit in 64 bits.
fn naive(x: i128, y: i128, d: i128, up: bool) -> Option<i128> {
    let p = x.checked_mul(y)?;
    let q = p / d;
    Some(if up && p % d != 0 { q + 1 } else { q })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5000))]

    #[test]
    fn mul_div_matches_naive_when_product_fits(
        x in 0i128..(1i128 << 62),
        y in 0i128..(1i128 << 62),
        d in 1i128..(1i128 << 62),
    ) {
        prop_assert_eq!(mul_div(x, y, d, Rounding::Down).ok(), naive(x, y, d, false));
        prop_assert_eq!(mul_div(x, y, d, Rounding::Up).ok(), naive(x, y, d, true));
    }

    #[test]
    fn mul_div_inverse(x in 0i128..i128::MAX, d in 1i128..i128::MAX) {
        // (x * d) / d == x exactly, even when x * d needs 255 bits.
        prop_assert_eq!(mul_div(x, d, d, Rounding::Down), Ok(x));
        prop_assert_eq!(mul_div(x, d, d, Rounding::Up), Ok(x));
    }

    #[test]
    fn up_is_down_or_down_plus_one(x in 0i128..BIG, y in 0i128..BIG, d in 1i128..BIG) {
        match (mul_div(x, y, d, Rounding::Down), mul_div(x, y, d, Rounding::Up)) {
            (Ok(a), Ok(b)) => prop_assert!(b == a || b == a + 1),
            (Err(MathError::Overflow), Err(MathError::Overflow)) => {}
            (Ok(_), Err(MathError::Overflow)) => {}
            other => prop_assert!(false, "unexpected {:?}", other),
        }
    }

    /// deposit then redeem returns at most what was deposited.
    #[test]
    fn deposit_then_redeem_never_profits(s in state(), assets in 0i128..BIG) {
        let Ok(shares) = s.preview_deposit(assets) else { return Ok(()); };
        let after = VaultState::new(s.total_supply + shares, s.total_assets + assets, s.offset);
        let back = after.preview_redeem(shares).unwrap();
        prop_assert!(back <= assets, "deposit {} -> {} shares -> {} assets", assets, shares, back);
    }

    /// mint then redeem returns at most what was paid.
    #[test]
    fn mint_then_redeem_never_profits(s in state(), shares in 0i128..BIG) {
        let Ok(cost) = s.preview_mint(shares) else { return Ok(()); };
        let Some(ta) = s.total_assets.checked_add(cost) else { return Ok(()); };
        let after = VaultState::new(s.total_supply + shares, ta, s.offset);
        let back = after.preview_redeem(shares).unwrap();
        prop_assert!(back <= cost);
    }

    /// withdraw burns at least as many shares as a deposit of the same assets mints.
    #[test]
    fn withdraw_costs_at_least_deposit_gives(s in state(), assets in 0i128..BIG) {
        let (Ok(minted), Ok(burned)) = (s.preview_deposit(assets), s.preview_withdraw(assets)) else {
            return Ok(());
        };
        prop_assert!(burned >= minted);
    }

    /// redeem pays no more than mint charges for the same shares.
    #[test]
    fn redeem_pays_at_most_mint_cost(s in state(), shares in 0i128..BIG) {
        let (Ok(paid), Ok(cost)) = (s.preview_redeem(shares), s.preview_mint(shares)) else {
            return Ok(());
        };
        prop_assert!(paid <= cost);
    }

    /// Converting assets to shares and back (both rounding down) never grows.
    #[test]
    fn conversion_round_trip_never_grows(s in state(), assets in 0i128..BIG) {
        let Ok(shares) = s.to_shares(assets, Rounding::Down) else { return Ok(()); };
        let back = s.to_assets(shares, Rounding::Down).unwrap();
        prop_assert!(back <= assets);
    }

    /// Converting shares to assets and back never grows either.
    #[test]
    fn share_round_trip_never_grows(s in state(), shares in 0i128..BIG) {
        let Ok(assets) = s.to_assets(shares, Rounding::Down) else { return Ok(()); };
        let back = s.to_shares(assets, Rounding::Down).unwrap();
        prop_assert!(back <= shares);
    }

    /// A sequence of deposit/redeem cycles cannot drain the vault.
    #[test]
    fn repeated_cycles_never_profit(
        offset in 0..=MAX_OFFSET,
        supply in 0i128..BIG,
        assets in 0i128..BIG,
        amounts in proptest::collection::vec(1i128..1_000_000_000_000, 1..20),
    ) {
        let mut s = VaultState::new(supply, assets, offset);
        let mut spent: i128 = 0;
        let mut received: i128 = 0;
        for a in amounts {
            let shares = s.preview_deposit(a).unwrap();
            s = VaultState::new(s.total_supply + shares, s.total_assets + a, offset);
            spent += a;
            let back = s.preview_redeem(shares).unwrap();
            s = VaultState::new(s.total_supply - shares, s.total_assets - back, offset);
            received += back;
        }
        prop_assert!(received <= spent);
    }

    /// Any input up to i128::MAX either succeeds or reports Overflow; never panics.
    #[test]
    fn no_panic_at_extremes(
        supply in 0i128..=i128::MAX,
        assets in 0i128..=i128::MAX,
        amount in 0i128..=i128::MAX,
        offset in 0..=MAX_OFFSET,
    ) {
        let s = VaultState::new(supply, assets, offset);
        for r in [
            s.preview_deposit(amount),
            s.preview_mint(amount),
            s.preview_withdraw(amount),
            s.preview_redeem(amount),
        ] {
            prop_assert!(matches!(r, Ok(v) if v >= 0) || r == Err(MathError::Overflow));
        }
    }
}

#[test]
fn large_values_exact() {
    // 10^30 assets with 10^30 supply and offset 10: one-to-one minus rounding.
    let s = VaultState::new(BIG, BIG, 10);
    let shares = s.preview_deposit(BIG).unwrap();
    assert!(shares > 0);
    let back = VaultState::new(BIG + shares, BIG + BIG, 10)
        .preview_redeem(shares)
        .unwrap();
    assert!(back <= BIG);
    assert!(BIG - back < 10, "loss {} too large", BIG - back);
}
