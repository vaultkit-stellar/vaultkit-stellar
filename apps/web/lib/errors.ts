import { AmountError, RestoreRequiredError, SimulationError, SlippageError, TransactionFailedError } from "@vaultkit-stellar/sdk";

const VAULT_ERRORS: Record<number, string> = {
  403: "The amount of assets is not valid.",
  404: "The number of shares is not valid.",
  405: "This deposit is more than the vault accepts now (cap reached or deposits paused).",
  406: "This mint is more than the vault accepts now (cap reached or deposits paused).",
  407: "You cannot withdraw that much now. The vault may not have enough liquid assets.",
  408: "You cannot redeem that many shares now.",
  409: "The decimals offset is too large (maximum 10).",
  410: "The numbers are too large for the vault's maths.",
  411: "This amount is too small to receive any shares.",
  412: "This amount is too small to receive any assets.",
  1000: "The deposit cap is not valid.",
  1001: "There is no pending strategy change.",
  1002: "The strategy delay has not passed yet.",
  1003: "The strategy uses a different asset from the vault.",
  1004: "The vault has no strategy.",
  1005: "This would leave less idle cash than the vault's minimum.",
  1006: "The vault does not have enough liquid assets for this.",
  1007: "The current strategy still holds assets. Divest first.",
  1008: "The percentage is not valid.",
  1009: "The delay is not valid. It can only grow, up to 30 days.",
  1010: "The vault is in emergency mode.",
  1011: "There is no pending admin.",
  1012: "The strategy returned less than requested.",
  1013: "That strategy cannot be used.",
  1014: "The amount must be greater than zero.",
  1015: "The vault is not in emergency mode.",
};

/** Turns any error into one sentence for the user. */
export function describeError(e: unknown): string {
  if (e instanceof SimulationError) {
    const code = e.contractErrorCode;
    if (code !== undefined && VAULT_ERRORS[code]) return VAULT_ERRORS[code];
    if (/trustline|TrustlineMissing|#13\b/i.test(e.detail)) return "Your account has no trustline for this asset.";
    if (/balance|#10\b|insufficient/i.test(e.detail)) return "Your balance is too low for this.";
    return `The network rejected the call: ${e.detail.split("\n")[0]}`;
  }
  if (e instanceof SlippageError) return "The price moved since your quote. Check the new numbers and try again.";
  if (e instanceof RestoreRequiredError) return e.message;
  if (e instanceof TransactionFailedError) return e.message;
  if (e instanceof AmountError) return e.message;
  if (e instanceof Error) {
    if (/not found/i.test(e.message) && /account/i.test(e.message)) {
      return "This account does not exist on testnet yet. Fund it with Friendbot first.";
    }
    if (/reject|denied|cancel/i.test(e.message)) return "You cancelled the request in your wallet.";
    return e.message;
  }
  if (typeof e === "object" && e && "message" in e) return String((e as { message: unknown }).message);
  return "Something went wrong.";
}
