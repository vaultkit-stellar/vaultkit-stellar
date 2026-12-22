#!/usr/bin/env node
import { parseArgs } from "node:util";
import { explorerLink, Invoker, runChecks, TESTNET } from "@vaultkit-stellar/sdk";
import { exitCode, formatReport, toJson } from "./format.js";

const USAGE = `Usage: vaultkit-check <vault-contract-id> [--json] [--rpc-url <url>]

Runs read-only checks of a deployed SEP-56 vault on Stellar testnet. Every
check is a simulation: nothing is signed or submitted. This is not an audit.

Options:
  --json           Print the report as JSON
  --rpc-url <url>  Testnet RPC endpoint (default ${TESTNET.rpcUrl})
  -h, --help       Show this help

Exit codes: 0 no failures, 1 at least one check failed, 2 usage or network error.`;

async function main(argv: string[]): Promise<number> {
  let parsed;
  try {
    parsed = parseArgs({
      args: argv,
      allowPositionals: true,
      options: {
        json: { type: "boolean", default: false },
        "rpc-url": { type: "string" },
        help: { type: "boolean", short: "h", default: false },
      },
    });
  } catch (e) {
    console.error(`${(e as Error).message}\n\n${USAGE}`);
    return 2;
  }
  const { values, positionals } = parsed;
  if (values.help) {
    console.log(USAGE);
    return 0;
  }
  if (positionals.length !== 1) {
    console.error(USAGE);
    return 2;
  }
  const vault = positionals[0]!.trim();
  const network = values["rpc-url"] ? { ...TESTNET, rpcUrl: values["rpc-url"] } : TESTNET;
  try {
    const report = await runChecks(new Invoker(network), vault);
    console.log(values.json ? toJson(report) : formatReport(report, explorerLink(network, "contract", vault)));
    return exitCode(report);
  } catch (e) {
    console.error(`Could not run the checks: ${(e as Error).message}`);
    return 2;
  }
}

process.exitCode = await main(process.argv.slice(2));
