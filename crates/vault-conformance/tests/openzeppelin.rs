//! Worked example: running the kit against OpenZeppelin's reference vault
//! (stellar-tokens 0.8.0). This is all a team needs to add to its own tests.

use oz_reference_vault::OzVault;
use soroban_sdk::String;
use vault_conformance::Kit;

#[test]
fn openzeppelin_vault_conforms() {
    let report = Kit::new(|env, asset, _admin| {
        env.register(
            OzVault,
            (
                String::from_str(env, "OZ Vault"),
                String::from_str(env, "ozv"),
                asset.clone(),
                0u32,
            ),
        )
    })
    .run();
    println!("{report}");
    report.assert_passed();
}

#[test]
fn openzeppelin_vault_with_offset_conforms() {
    Kit::new(|env, asset, _admin| {
        env.register(
            OzVault,
            (
                String::from_str(env, "OZ Vault"),
                String::from_str(env, "ozv"),
                asset.clone(),
                6u32,
            ),
        )
    })
    .run()
    .assert_passed();
}
