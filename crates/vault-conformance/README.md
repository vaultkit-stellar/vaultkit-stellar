# vault-conformance

A SEP-56 conformance kit for Soroban vaults. Add it as a dev-dependency and run
it inside `cargo test`, before you deploy. The crate is not on crates.io yet, so
depend on it from the repository:

```toml
[dev-dependencies]
vault-conformance = { git = "https://github.com/vaultkit-stellar/vaultkit-stellar" }
soroban-sdk = { version = "28", features = ["testutils"] }
```

```rust
use soroban_sdk::String;
use vault_conformance::Kit;

#[test]
fn my_vault_conforms() {
    Kit::new(|env, asset, admin| {
        // Deploy a fresh, empty vault for `asset` and return its address.
        env.register(MyVault, (admin.clone(), asset.clone(), String::from_str(env, "My Vault")))
    })
    .run()
    .assert_passed();
}
```

The kit creates a Stellar Asset Contract (7 decimals), calls your closure for a
fresh vault whenever a check needs one, and runs:

| Check | What it verifies |
|---|---|
| `interface` | every SEP-56 function exists; a fresh vault is empty; deposit, mint, withdraw and redeem work and move the right amounts |
| `rounding` | previews and conversions round in the vault's favour; deposit-then-redeem and mint-then-redeem never create value |
| `previews` | every state-changing call returns exactly its preview, and balances move by those amounts |
| `zero_and_max` | zero amounts, rejection of negative amounts, `i128::MAX` inputs, and that `max_*` limits are exact |
| `authorization` | operators must authorize; nobody can withdraw, redeem, deposit or mint with another account's shares or assets without an allowance |
| `events` | `deposit` and `withdraw` events carry the SEP-56 topics and the returned amounts |
| `donation_attack` | an attacker cannot profit by donating to an empty vault in front of a victim |

`Kit::run` returns a `Report` you can print, inspect (`report.failed(Check::Events)`)
or assert on. Use `Kit::run_checks(&[...])` to run a subset and
`Kit::with_config` to change the seed or the number of random cases.

Worked example: [`tests/openzeppelin.rs`](tests/openzeppelin.rs) runs the kit
against OpenZeppelin's `stellar-tokens` 0.8.0 vault. [`tests/broken.rs`](tests/broken.rs)
shows that vaults with deliberate bugs are caught.

Passing these checks is evidence that a vault follows the standard. It is not
a security audit.

License: MIT
