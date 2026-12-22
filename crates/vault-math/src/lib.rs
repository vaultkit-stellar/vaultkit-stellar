//! Share and asset conversion maths for tokenized vaults.
//!
//! This crate is `no_std`, has no dependencies and does not depend on the
//! Soroban SDK, so the same code runs inside a contract, in off-chain tools and
//! in property tests.
//!
//! The formulas follow SEP-56 (and ERC-4626 with a virtual offset):
//!
//! ```text
//! shares = assets * (supply + 10^offset) / (total_assets + 1)
//! assets = shares * (total_assets + 1)   / (supply + 10^offset)
//! ```
//!
//! Products are computed in 256 bits, so the only possible overflow is a
//! final result that does not fit in an `i128`.
//!
//! Rounding is chosen by the caller. A vault must always round in its own
//! favour: down for `deposit`, `redeem` and both conversions, up for `mint` and
//! `withdraw`.
#![no_std]
#![forbid(unsafe_code)]

/// Largest virtual decimals offset a vault may use.
pub const MAX_OFFSET: u32 = 10;

/// Direction of rounding for a division.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    /// Round toward zero (floor, all values here are non-negative).
    Down,
    /// Round away from zero (ceiling).
    Up,
}

/// Errors returned by the maths functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathError {
    /// A negative amount was passed where only non-negative amounts are valid.
    Negative,
    /// The divisor was zero.
    DivisionByZero,
    /// An intermediate sum or the final result does not fit in an `i128`.
    Overflow,
    /// The offset is larger than [`MAX_OFFSET`].
    InvalidOffset,
}

/// Unsigned 256-bit integer as `(high, low)` 128-bit halves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct U256 {
    hi: u128,
    lo: u128,
}

impl U256 {
    /// Full 128 x 128 -> 256 bit multiplication.
    fn mul(a: u128, b: u128) -> U256 {
        const MASK: u128 = u64::MAX as u128;
        let (a_hi, a_lo) = (a >> 64, a & MASK);
        let (b_hi, b_lo) = (b >> 64, b & MASK);

        let ll = a_lo * b_lo;
        let lh = a_lo * b_hi;
        let hl = a_hi * b_lo;
        let hh = a_hi * b_hi;

        // Sum the middle terms with carry tracking.
        let (mid, mid_carry) = lh.overflowing_add(hl);
        let mid_carry = if mid_carry { 1u128 << 64 } else { 0 };

        let (lo, lo_carry) = ll.overflowing_add(mid << 64);
        let hi = hh + (mid >> 64) + mid_carry + u128::from(lo_carry);
        U256 { hi, lo }
    }

    /// Divides by a 128-bit divisor. Returns `(quotient, remainder)` or `None`
    /// when the quotient does not fit in 128 bits.
    fn div_rem(self, d: u128) -> Option<(u128, u128)> {
        debug_assert!(d != 0);
        if self.hi == 0 {
            return Some((self.lo / d, self.lo % d));
        }
        // The quotient fits in 128 bits only if hi < d.
        if self.hi >= d {
            return None;
        }
        // Restoring long division, one bit at a time over the low half.
        let mut rem = self.hi;
        let mut quo: u128 = 0;
        for i in (0..128).rev() {
            let carry = rem >> 127;
            rem = (rem << 1) | ((self.lo >> i) & 1);
            quo <<= 1;
            if carry == 1 || rem >= d {
                rem = rem.wrapping_sub(d);
                quo |= 1;
            }
        }
        Some((quo, rem))
    }
}

/// Computes `x * y / d` with a 256-bit intermediate product and the requested
/// rounding. All inputs must be non-negative and `d` must be positive.
pub fn mul_div(x: i128, y: i128, d: i128, rounding: Rounding) -> Result<i128, MathError> {
    if x < 0 || y < 0 || d < 0 {
        return Err(MathError::Negative);
    }
    if d == 0 {
        return Err(MathError::DivisionByZero);
    }
    let product = U256::mul(x as u128, y as u128);
    let (mut q, r) = product.div_rem(d as u128).ok_or(MathError::Overflow)?;
    if rounding == Rounding::Up && r != 0 {
        q = q.checked_add(1).ok_or(MathError::Overflow)?;
    }
    if q > i128::MAX as u128 {
        return Err(MathError::Overflow);
    }
    Ok(q as i128)
}

/// `10^offset` as an `i128`, for `offset <= MAX_OFFSET`.
pub fn virtual_shares(offset: u32) -> Result<i128, MathError> {
    if offset > MAX_OFFSET {
        return Err(MathError::InvalidOffset);
    }
    Ok(10_i128.pow(offset))
}

/// Snapshot of the vault state that the conversions depend on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VaultState {
    /// Total supply of shares.
    pub total_supply: i128,
    /// Total assets under management (idle plus invested).
    pub total_assets: i128,
    /// Virtual decimals offset (0..=10).
    pub offset: u32,
}

impl VaultState {
    /// Creates a state snapshot.
    pub const fn new(total_supply: i128, total_assets: i128, offset: u32) -> Self {
        Self {
            total_supply,
            total_assets,
            offset,
        }
    }

    fn effective_supply(&self) -> Result<i128, MathError> {
        if self.total_supply < 0 {
            return Err(MathError::Negative);
        }
        self.total_supply
            .checked_add(virtual_shares(self.offset)?)
            .ok_or(MathError::Overflow)
    }

    fn effective_assets(&self) -> Result<i128, MathError> {
        if self.total_assets < 0 {
            return Err(MathError::Negative);
        }
        self.total_assets.checked_add(1).ok_or(MathError::Overflow)
    }

    /// Converts assets to shares with the given rounding.
    pub fn to_shares(&self, assets: i128, rounding: Rounding) -> Result<i128, MathError> {
        if assets < 0 {
            return Err(MathError::Negative);
        }
        if assets == 0 {
            return Ok(0);
        }
        let supply = self.effective_supply()?;
        let total = self.effective_assets()?;
        mul_div(assets, supply, total, rounding)
    }

    /// Converts shares to assets with the given rounding.
    pub fn to_assets(&self, shares: i128, rounding: Rounding) -> Result<i128, MathError> {
        if shares < 0 {
            return Err(MathError::Negative);
        }
        if shares == 0 {
            return Ok(0);
        }
        let supply = self.effective_supply()?;
        let total = self.effective_assets()?;
        mul_div(shares, total, supply, rounding)
    }

    /// Shares minted for a deposit of `assets` (rounds down).
    pub fn preview_deposit(&self, assets: i128) -> Result<i128, MathError> {
        self.to_shares(assets, Rounding::Down)
    }

    /// Assets required to mint `shares` (rounds up).
    pub fn preview_mint(&self, shares: i128) -> Result<i128, MathError> {
        self.to_assets(shares, Rounding::Up)
    }

    /// Shares burned to withdraw `assets` (rounds up).
    pub fn preview_withdraw(&self, assets: i128) -> Result<i128, MathError> {
        self.to_shares(assets, Rounding::Up)
    }

    /// Assets paid for redeeming `shares` (rounds down).
    pub fn preview_redeem(&self, shares: i128) -> Result<i128, MathError> {
        self.to_assets(shares, Rounding::Down)
    }

    /// Price of `10^decimals` shares in assets, rounded down. Useful for
    /// displaying a share price with a fixed number of decimals.
    pub fn price_per_share(&self, share_unit: i128) -> Result<i128, MathError> {
        self.to_assets(share_unit, Rounding::Down)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mul_div_basic() {
        assert_eq!(mul_div(10, 10, 3, Rounding::Down), Ok(33));
        assert_eq!(mul_div(10, 10, 3, Rounding::Up), Ok(34));
        assert_eq!(mul_div(9, 1, 3, Rounding::Up), Ok(3));
        assert_eq!(mul_div(0, 5, 3, Rounding::Up), Ok(0));
        assert_eq!(
            mul_div(1, 1, 0, Rounding::Up),
            Err(MathError::DivisionByZero)
        );
        assert_eq!(mul_div(-1, 1, 1, Rounding::Up), Err(MathError::Negative));
    }

    #[test]
    fn mul_div_large_intermediate() {
        // (i128::MAX * i128::MAX) / i128::MAX == i128::MAX
        assert_eq!(
            mul_div(i128::MAX, i128::MAX, i128::MAX, Rounding::Down),
            Ok(i128::MAX)
        );
        assert_eq!(
            mul_div(i128::MAX, i128::MAX, i128::MAX, Rounding::Up),
            Ok(i128::MAX)
        );
        // Result that does not fit.
        assert_eq!(
            mul_div(i128::MAX, 2, 1, Rounding::Down),
            Err(MathError::Overflow)
        );
        // 2^127 - 1 times 3, divided by 2.
        assert_eq!(
            mul_div(i128::MAX, 3, 2, Rounding::Down),
            Err(MathError::Overflow)
        );
        let big = 1i128 << 100;
        assert_eq!(mul_div(big, big, big, Rounding::Down), Ok(big));
        assert_eq!(mul_div(big, big + 1, big, Rounding::Down), Ok(big + 1));
    }

    #[test]
    fn u256_mul_matches_u128_when_small() {
        let p = U256::mul(u64::MAX as u128, u64::MAX as u128);
        assert_eq!(p.hi, 0);
        assert_eq!(p.lo, (u64::MAX as u128) * (u64::MAX as u128));
        let p = U256::mul(u128::MAX, u128::MAX);
        // (2^128-1)^2 = 2^256 - 2^129 + 1
        assert_eq!(p.hi, u128::MAX - 1);
        assert_eq!(p.lo, 1);
    }

    #[test]
    fn empty_vault_initial_rate() {
        let s = VaultState::new(0, 0, 0);
        assert_eq!(s.preview_deposit(1_000), Ok(1_000));
        let s = VaultState::new(0, 0, 3);
        assert_eq!(s.preview_deposit(1_000), Ok(1_000_000));
        assert_eq!(s.preview_mint(1_000_000), Ok(1_000));
    }

    #[test]
    fn offset_bounds() {
        assert_eq!(virtual_shares(10), Ok(10_000_000_000));
        assert_eq!(virtual_shares(11), Err(MathError::InvalidOffset));
        let s = VaultState::new(0, 0, 11);
        assert_eq!(s.preview_deposit(1), Err(MathError::InvalidOffset));
        // Zero amounts short-circuit, like the reference implementation.
        assert_eq!(s.preview_deposit(0), Ok(0));
    }

    #[test]
    fn rounding_favours_vault() {
        // supply 3, assets 10, offset 0 -> effective 4 / 11
        let s = VaultState::new(3, 10, 0);
        // deposit 5: 5*4/11 = 1.81 -> 1
        assert_eq!(s.preview_deposit(5), Ok(1));
        // mint 1: 1*11/4 = 2.75 -> 3
        assert_eq!(s.preview_mint(1), Ok(3));
        // withdraw 5: 5*4/11 -> 2
        assert_eq!(s.preview_withdraw(5), Ok(2));
        // redeem 2: 2*11/4 = 5.5 -> 5
        assert_eq!(s.preview_redeem(2), Ok(5));
    }

    #[test]
    fn negative_state_rejected() {
        assert_eq!(
            VaultState::new(-1, 0, 0).preview_deposit(1),
            Err(MathError::Negative)
        );
        assert_eq!(
            VaultState::new(0, -1, 0).preview_deposit(1),
            Err(MathError::Negative)
        );
        assert_eq!(
            VaultState::new(0, 0, 0).preview_deposit(-1),
            Err(MathError::Negative)
        );
    }

    #[test]
    fn overflow_on_huge_supply() {
        let s = VaultState::new(i128::MAX, 0, 1);
        assert_eq!(s.preview_deposit(1), Err(MathError::Overflow));
        let s = VaultState::new(0, i128::MAX, 0);
        assert_eq!(s.preview_redeem(1), Err(MathError::Overflow));
    }
}
