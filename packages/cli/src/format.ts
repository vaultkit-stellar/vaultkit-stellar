import type { CheckItem, CheckReport } from "@vaultkit-stellar/sdk";

const LABEL: Record<CheckItem["status"], string> = { pass: "PASS", fail: "FAIL", warn: "WARN", info: "INFO" };
const GROUPS: [CheckItem["group"], string][] = [
  ["interface", "Interface"],
  ["events", "Events"],
  ["consistency", "Consistency"],
  ["rounding", "Rounding"],
  ["vaultkit", "VaultKit extensions"],
];

/** Plain-text report for a terminal. */
export function formatReport(r: CheckReport, explorer?: string): string {
  const lines: string[] = [];
  lines.push(`VaultKit checker: ${r.vault}`);
  lines.push(`Network ${r.network}, ledger ${r.latestLedger}, ${r.checkedAt}`);
  if (explorer) lines.push(explorer);
  for (const [group, title] of GROUPS) {
    const items = r.items.filter((i) => i.group === group);
    if (!items.length) continue;
    lines.push("", title);
    for (const i of items) {
      lines.push(`  ${LABEL[i.status]}  ${i.title}${i.detail ? ` - ${i.detail}` : ""}`);
    }
  }
  lines.push("", `${r.summary.pass} passed, ${r.summary.fail} failed, ${r.summary.warn} warnings, ${r.summary.info} notes`);
  lines.push(r.disclaimer);
  return lines.join("\n");
}

/** JSON with bigint values written as strings. */
export function toJson(r: CheckReport): string {
  return JSON.stringify(r, (_k, v: unknown) => (typeof v === "bigint" ? v.toString() : v), 2);
}

/** 1 when any check failed, else 0. */
export function exitCode(r: CheckReport): number {
  return r.summary.fail > 0 ? 1 : 0;
}
