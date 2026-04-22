#!/usr/bin/env node
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { installLaunchAgent, uninstallLaunchAgent } from "./launch-agent.mjs";
import { syncOnce } from "./sync.mjs";

const __dirname = dirname(fileURLToPath(import.meta.url));
const projectDir = resolve(__dirname, "..");

async function main(argv) {
  const [command = "sync", ...rest] = argv;
  const options = parseOptions(rest);

  if (command === "--help" || command === "-h" || options.help === true) {
    printUsage();
    return 0;
  }

  if (command === "sync") {
    const result = await syncOnce({
      apply: options.apply === true,
      allowWhileCodexRunning: options.allowWhileCodexRunning === true,
      usageFile: options.usageFile,
      accountsPath: options.accountsPath,
      targetAuthPath: options.targetAuthPath,
      minTokenMs: options.minTokenMinutes ? Number(options.minTokenMinutes) * 60 * 1000 : undefined,
    });
    printResult(result, options.json === true);
    return result.switched || result.skipped ? 0 : 1;
  }

  if (command === "install-agent") {
    const plistPath = await installLaunchAgent({
      projectDir,
      intervalSeconds: options.interval ? Number(options.interval) : 300,
    });
    console.log(`Installed LaunchAgent: ${plistPath}`);
    return 0;
  }

  if (command === "uninstall-agent") {
    const plistPath = await uninstallLaunchAgent();
    console.log(`Removed LaunchAgent: ${plistPath}`);
    return 0;
  }

  printUsage();
  return 2;
}

function parseOptions(args) {
  const options = {};
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === "--apply") options.apply = true;
    else if (arg === "--dry-run") options.apply = false;
    else if (arg === "--json") options.json = true;
    else if (arg === "--allow-while-codex-running") options.allowWhileCodexRunning = true;
    else if (arg === "--usage-file") options.usageFile = args[++i];
    else if (arg === "--accounts") options.accountsPath = args[++i];
    else if (arg === "--target") options.targetAuthPath = args[++i];
    else if (arg === "--interval") options.interval = args[++i];
    else if (arg === "--min-token-minutes") options.minTokenMinutes = args[++i];
    else if (arg === "--help" || arg === "-h") options.help = true;
    else throw new Error(`Unknown option: ${arg}`);
  }
  return options;
}

function printResult(result, asJson) {
  if (asJson) {
    console.log(JSON.stringify(result, null, 2));
    return;
  }

  const selected = result.selected
    ? `${result.selected.email ?? "unknown"} (${String(result.selected.accountId ?? "").slice(-6)})`
    : "none";
  console.log(`selected: ${selected}`);
  console.log(`reason: ${result.reason}`);
  console.log(`switched: ${result.switched}`);
  console.log(`dryRun: ${result.dryRun}`);
  console.log(`usageSource: ${result.usageSource}`);
}

function printUsage() {
  console.log(`Usage:
  codex-auth-syncd sync [--dry-run|--apply] [--usage-file file] [--json]
  codex-auth-syncd install-agent [--interval seconds]
  codex-auth-syncd uninstall-agent`);
}

main(process.argv.slice(2))
  .then((code) => {
    process.exitCode = code;
  })
  .catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  });
