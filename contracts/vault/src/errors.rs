use soroban_sdk::contracterror;

/// Errors returned by the vault.
///
/// Codes 403 to 412 have the same meaning and number as the OpenZeppelin
/// reference vault, so integrators can handle both the same way. VaultKit's own
/// errors start at 1000.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum VaultError {
    /// A negative asset amount was given.
    InvalidAssetsAmount = 403,
    /// A negative share amount was given.
    InvalidSharesAmount = 404,
    /// The deposit is larger than `max_deposit`.
    ExceededMaxDeposit = 405,
    /// The mint is larger than `max_mint`.
    ExceededMaxMint = 406,
    /// The withdrawal is larger than `max_withdraw`.
    ExceededMaxWithdraw = 407,
    /// The redemption is larger than `max_redeem`.
    ExceededMaxRedeem = 408,
    /// The decimals offset is larger than 10.
    MaxDecimalsOffsetExceeded = 409,
    /// An arithmetic result does not fit in an `i128`.
    MathOverflow = 410,
    /// A positive deposit would mint zero shares.
    ZeroShares = 411,
    /// A positive redemption would pay zero assets.
    ZeroAssets = 412,

    /// The deposit cap must be positive.
    InvalidCap = 1000,
    /// There is no pending strategy change to accept or cancel.
    NoPendingStrategy = 1001,
    /// The strategy change delay has not passed yet.
    StrategyDelayNotPassed = 1002,
    /// The strategy manages a different asset than the vault.
    StrategyAssetMismatch = 1003,
    /// The operation needs an active strategy.
    NoStrategy = 1004,
    /// Investing this amount would leave less idle than the minimum.
    IdleBelowMinimum = 1005,
    /// The vault and its strategy cannot pay this amount right now.
    InsufficientLiquidity = 1006,
    /// The current strategy still holds funds and cannot be replaced.
    StrategyNotEmpty = 1007,
    /// Basis points must be between 0 and 10 000.
    InvalidBps = 1008,
    /// The new delay is shorter than the current one.
    InvalidDelay = 1009,
    /// The vault is in emergency mode.
    EmergencyActive = 1010,
    /// There is no pending admin to accept.
    NoPendingAdmin = 1011,
    /// The strategy returned less than it was asked for.
    StrategyShortfall = 1012,
    /// The strategy address is not valid for this vault.
    InvalidStrategy = 1013,
    /// The amount must be positive.
    InvalidAmount = 1014,
    /// The vault is not in emergency mode.
    NotInEmergency = 1015,
}
