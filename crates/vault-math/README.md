# vault-math

Share and asset conversion maths for SEP-56 / ERC-4626 style vaults, with a
virtual decimals offset and 256-bit intermediate products. `no_std`, no
dependencies.

```rust
use vault_math::{Rounding, VaultState};

let state = VaultState::new(/* total_supply */ 1_000, /* total_assets */ 1_100, /* offset */ 3);
let shares = state.preview_deposit(500).unwrap();   // rounds down
let cost = state.preview_mint(shares).unwrap();     // rounds up
assert!(cost <= 500);
```

```text
shares = floor(assets * (supply + 10^offset) / (total_assets + 1))
assets = floor(shares * (total_assets + 1) / (supply + 10^offset))
```

Property tests check that round trips never create value for every offset
from 0 to 10, and that no input up to `i128::MAX` panics.

License: MIT
