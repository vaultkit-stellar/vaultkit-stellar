# vaultkit-strategy-interface

The interface between a VaultKit vault and its strategy: `asset`,
`total_value`, `max_withdraw`, `deposit` and `withdraw`, plus the generated
`StrategyClient`. A strategy serves one vault, and only that vault may move its
funds.

License: MIT
