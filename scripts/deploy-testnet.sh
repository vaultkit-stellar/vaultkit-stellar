#!/usr/bin/env bash
# Deploys VaultKit to Stellar testnet in one command:
#   1. builds and uploads the vault, stream strategy and factory contracts
#   2. deploys the factory
#   3. creates an XLM demo vault (with a stream strategy) and a USDC demo vault
#   4. runs the main flow as a smoke test: deposit, invest, earn, withdraw more
#      than deposited
#   5. leaves the XLM vault with a live deposit and a 90-day reward stream
#   6. writes every address and transaction hash to deployments/testnet.json
#
# Testnet is reset from time to time; rerun this script afterwards.
# Requirements: stellar CLI 30.1.0, jq. Keys are created and funded with
# Friendbot if missing, and live in the Stellar CLI's config directory (never
# in this repository).
#
# Options (environment variables):
#   VAULTKIT_DEPLOYER   CLI identity that deploys and administers (default vaultkit-deployer)
#   VAULTKIT_DEMO_USER  CLI identity used for the smoke test (default vaultkit-demo-user)
#   STREAM_WAIT         seconds the short smoke-test stream runs (default 120)
set -euo pipefail

cd "$(dirname "$0")/.."

NETWORK=testnet
RPC_URL=https://soroban-testnet.stellar.org
PASSPHRASE="Test SDF Network ; September 2015"
DEPLOYER=${VAULTKIT_DEPLOYER:-vaultkit-deployer}
USER_ID=${VAULTKIT_DEMO_USER:-vaultkit-demo-user}
STREAM_WAIT=${STREAM_WAIT:-120}
USDC_ISSUER=GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5
OUT=deployments/testnet.json
WASM=target/wasm32v1-none/release

command -v stellar >/dev/null || { echo "stellar CLI not found" >&2; exit 1; }
command -v jq >/dev/null || { echo "jq not found" >&2; exit 1; }

TX_LOG=$(mktemp)
echo '{}' >"$TX_LOG"
trap 'rm -f "$TX_LOG"' EXIT

log() { printf '\n==> %s\n' "$*" >&2; }

# Runs a stellar command, prints its stdout, and records the transaction hash
# under the label given as the first argument (if a transaction was sent).
run_tx() {
  local label=$1
  shift
  local err out hash
  err=$(mktemp)
  if ! out=$("$@" 2>"$err"); then
    cat "$err" >&2
    rm -f "$err"
    echo "command failed: $*" >&2
    exit 1
  fi
  hash=$(grep -oE 'Signing transaction: [0-9a-f]{64}' "$err" | tail -1 | awk '{print $3}' || true)
  rm -f "$err"
  if [ -n "$hash" ]; then
    jq --arg k "$label" --arg v "$hash" '. + {($k): $v}' "$TX_LOG" >"$TX_LOG.tmp" && mv "$TX_LOG.tmp" "$TX_LOG"
    echo "    tx $label: $hash" >&2
  fi
  printf '%s' "$out"
}

invoke() {
  local label=$1 id=$2 source=$3
  shift 3
  run_tx "$label" stellar contract invoke --id "$id" --source "$source" --network "$NETWORK" -- "$@"
}

view() {
  local id=$1
  shift
  stellar contract invoke --id "$id" --source "$DEPLOYER" --network "$NETWORK" --send=no -- "$@" 2>/dev/null
}

ensure_key() {
  if ! stellar keys address "$1" >/dev/null 2>&1; then
    log "Creating and funding identity $1"
    stellar keys generate "$1" --network "$NETWORK" --fund >/dev/null 2>&1
  else
    # Fund again in case testnet was reset (Friendbot refuses funded accounts).
    stellar keys fund "$1" --network "$NETWORK" >/dev/null 2>&1 || true
  fi
}

unquote() { tr -d '"\n'; }

log "Checking RPC health"
curl -sf "$RPC_URL" -X POST -H 'content-type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"getHealth"}' | jq -e '.result.status == "healthy"' >/dev/null

ensure_key "$DEPLOYER"
ensure_key "$USER_ID"
DEPLOYER_ADDR=$(stellar keys address "$DEPLOYER")
USER_ADDR=$(stellar keys address "$USER_ID")
XLM=$(stellar contract id asset --asset native --network "$NETWORK")
USDC=$(stellar contract id asset --asset "USDC:$USDC_ISSUER" --network "$NETWORK")
echo "deployer $DEPLOYER_ADDR, demo user $USER_ADDR" >&2
echo "XLM $XLM, USDC $USDC" >&2

log "Building contracts"
stellar contract build >/dev/null

log "Uploading contract code"
VAULT_HASH=$(run_tx upload_vault stellar contract upload --wasm "$WASM/vaultkit_vault.wasm" --source "$DEPLOYER" --network "$NETWORK")
STREAM_HASH=$(run_tx upload_stream stellar contract upload --wasm "$WASM/vaultkit_strategy_stream.wasm" --source "$DEPLOYER" --network "$NETWORK")
FACTORY_HASH=$(run_tx upload_factory stellar contract upload --wasm "$WASM/vaultkit_factory.wasm" --source "$DEPLOYER" --network "$NETWORK")

log "Deploying factory"
FACTORY=$(run_tx deploy_factory stellar contract deploy --wasm-hash "$FACTORY_HASH" --source "$DEPLOYER" --network "$NETWORK" \
  -- --vault_wasm_hash "$VAULT_HASH" --stream_wasm_hash "$STREAM_HASH")
echo "factory $FACTORY" >&2

log "Creating XLM demo vault with a stream strategy"
XLM_RECORD=$(invoke create_xlm_vault "$FACTORY" "$DEPLOYER" create_vault \
  --admin "$DEPLOYER_ADDR" --asset "$XLM" --name "VaultKit Demo XLM" --symbol vkXLM \
  --offset 3 --deposit_cap 10000000000000 --stream_sponsor "\"$DEPLOYER_ADDR\"")
XLM_VAULT=$(echo "$XLM_RECORD" | jq -r .address)
XLM_STREAM=$(echo "$XLM_RECORD" | jq -r .strategy)
echo "XLM vault $XLM_VAULT, stream $XLM_STREAM" >&2

log "Creating USDC demo vault"
USDC_RECORD=$(invoke create_usdc_vault "$FACTORY" "$DEPLOYER" create_vault \
  --admin "$DEPLOYER_ADDR" --asset "$USDC" --name "VaultKit Demo USDC" --symbol vkUSDC \
  --offset 2 --deposit_cap 1000000000000)
USDC_VAULT=$(echo "$USDC_RECORD" | jq -r .address)
echo "USDC vault $USDC_VAULT" >&2

# ---------------------------------------------------------------- smoke test
log "Smoke test: deposit 100 XLM"
XLM_BEFORE=$(view "$XLM" balance --id "$USER_ADDR" | unquote)
invoke smoke_deposit "$XLM_VAULT" "$USER_ID" deposit \
  --assets 1000000000 --receiver "$USER_ADDR" --from "$USER_ADDR" --operator "$USER_ADDR" >/dev/null

log "Smoke test: manager invests 80 XLM"
invoke smoke_invest "$XLM_VAULT" "$DEPLOYER" invest --amount 800000000 >/dev/null

NOW=$(date +%s)
log "Smoke test: sponsor funds 5 XLM released over ${STREAM_WAIT}s"
invoke smoke_fund_stream "$XLM_STREAM" "$DEPLOYER" fund --amount 50000000 --end $((NOW + STREAM_WAIT)) >/dev/null

log "Waiting for the stream to release rewards"
sleep $((STREAM_WAIT + 15))

invoke smoke_sync "$XLM_VAULT" "$DEPLOYER" sync >/dev/null
SHARES=$(view "$XLM_VAULT" balance --account "$USER_ADDR" | unquote)
PREVIEW=$(view "$XLM_VAULT" preview_redeem --shares "$SHARES" | unquote)
log "Smoke test: redeem $SHARES shares (preview $PREVIEW)"
REDEEMED=$(invoke smoke_redeem "$XLM_VAULT" "$USER_ID" redeem \
  --shares "$SHARES" --receiver "$USER_ADDR" --owner "$USER_ADDR" --operator "$USER_ADDR" | unquote)
XLM_AFTER=$(view "$XLM" balance --id "$USER_ADDR" | unquote)
echo "deposited 1000000000, redeemed $REDEEMED (preview $PREVIEW)" >&2
if [ "$REDEEMED" -le 1000000000 ]; then
  echo "SMOKE TEST FAILED: redeemed $REDEEMED is not more than the 1000000000 deposited" >&2
  exit 1
fi
if [ "$REDEEMED" != "$PREVIEW" ]; then
  echo "SMOKE TEST FAILED: redeem returned $REDEEMED but preview said $PREVIEW" >&2
  exit 1
fi

# ---------------------------------------------------------------- live demo state
log "Leaving a live position and a 90-day reward stream on the XLM vault"
invoke demo_deposit "$XLM_VAULT" "$USER_ID" deposit \
  --assets 2500000000 --receiver "$USER_ADDR" --from "$USER_ADDR" --operator "$USER_ADDR" >/dev/null
invoke demo_invest "$XLM_VAULT" "$DEPLOYER" invest --amount 2000000000 >/dev/null
NOW=$(date +%s)
invoke demo_fund_stream "$XLM_STREAM" "$DEPLOYER" fund --amount 2000000000 --end $((NOW + 90 * 86400)) >/dev/null
invoke demo_sync "$XLM_VAULT" "$DEPLOYER" sync >/dev/null

TOTAL=$(view "$XLM_VAULT" total_assets | unquote)
COUNT=$(view "$FACTORY" vault_count | unquote)
[ "$COUNT" -ge 2 ] || { echo "factory lists $COUNT vaults, expected 2" >&2; exit 1; }

log "Writing $OUT"
mkdir -p deployments
jq -n \
  --arg network "$NETWORK" --arg rpc "$RPC_URL" --arg passphrase "$PASSPHRASE" \
  --arg deployed_at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  --arg deployer "$DEPLOYER_ADDR" --arg demo_user "$USER_ADDR" \
  --arg xlm "$XLM" --arg usdc "$USDC" --arg usdc_issuer "$USDC_ISSUER" \
  --arg vault_hash "$VAULT_HASH" --arg stream_hash "$STREAM_HASH" --arg factory_hash "$FACTORY_HASH" \
  --arg factory "$FACTORY" \
  --arg xlm_vault "$XLM_VAULT" --arg xlm_stream "$XLM_STREAM" --arg usdc_vault "$USDC_VAULT" \
  --arg deposited "1000000000" --arg redeemed "$REDEEMED" --arg before "$XLM_BEFORE" --arg after "$XLM_AFTER" \
  --arg total "$TOTAL" \
  --slurpfile txs "$TX_LOG" \
  '{
    network: $network,
    rpcUrl: $rpc,
    networkPassphrase: $passphrase,
    deployedAt: $deployed_at,
    status: "testnet, unaudited",
    accounts: { deployer: $deployer, demoUser: $demo_user },
    assets: { XLM: $xlm, USDC: $usdc, usdcIssuer: $usdc_issuer },
    wasmHashes: { vault: $vault_hash, strategyStream: $stream_hash, factory: $factory_hash },
    contracts: {
      factory: $factory,
      vaults: [
        { name: "VaultKit Demo XLM", symbol: "vkXLM", address: $xlm_vault, asset: "XLM", strategy: $xlm_stream },
        { name: "VaultKit Demo USDC", symbol: "vkUSDC", address: $usdc_vault, asset: "USDC", strategy: null }
      ]
    },
    smokeTest: {
      flow: "create vault, deposit, invest, earn from stream, redeem more than deposited",
      depositedStroops: $deposited,
      redeemedStroops: $redeemed,
      xlmVaultTotalAssetsAfterDemoSetup: $total
    },
    transactions: $txs[0]
  }' >"$OUT"

cat "$OUT"
log "Done. Testnet, unaudited."
