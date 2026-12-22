//! VaultKit's own vault passes the kit, at several offsets and with a cap.

use soroban_sdk::String;
use vault_conformance::Kit;
use vaultkit_vault::VaultContract;

fn kit(
    offset: u32,
    cap: i128,
) -> impl Fn(&soroban_sdk::Env, &soroban_sdk::Address, &soroban_sdk::Address) -> soroban_sdk::Address
{
    move |env, asset, admin| {
        env.register(
            VaultContract,
            (
                admin.clone(),
                asset.clone(),
                String::from_str(env, "VaultKit"),
                String::from_str(env, "vk"),
                offset,
                cap,
            ),
        )
    }
}

#[test]
fn vaultkit_conforms_offset_0() {
    let report = Kit::new(kit(0, i128::MAX)).run();
    println!("{report}");
    report.assert_passed();
}

#[test]
fn vaultkit_conforms_offset_3() {
    Kit::new(kit(3, i128::MAX)).run().assert_passed();
}

#[test]
fn vaultkit_conforms_with_cap() {
    Kit::new(kit(2, 1_000_000_0000000)).run().assert_passed();
}
