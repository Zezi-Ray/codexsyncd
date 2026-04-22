import { existsSync } from "node:fs";
import { mkdir, rm, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { execFile } from "node:child_process";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);

export const LABEL = "com.ray.codex-auth-syncd";

export function defaultPlistPath() {
  return join(homedir(), "Library/LaunchAgents", `${LABEL}.plist`);
}

export function buildLaunchAgentPlist({ projectDir, intervalSeconds = 300, nodePath = process.execPath }) {
  const cliPath = join(projectDir, "src/cli.mjs");
  const logDir = join(homedir(), "Library/Logs", LABEL);

  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>${LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>${nodePath}</string>
    <string>${cliPath}</string>
    <string>sync</string>
    <string>--apply</string>
  </array>
  <key>StartInterval</key>
  <integer>${intervalSeconds}</integer>
  <key>RunAtLoad</key>
  <true/>
  <key>StandardOutPath</key>
  <string>${logDir}/stdout.log</string>
  <key>StandardErrorPath</key>
  <string>${logDir}/stderr.log</string>
</dict>
</plist>
`;
}

export async function installLaunchAgent(options = {}) {
  const plistPath = options.plistPath ?? defaultPlistPath();
  const projectDir = options.projectDir;
  if (!projectDir) {
    throw new Error("projectDir is required");
  }

  await mkdir(dirname(plistPath), { recursive: true });
  await mkdir(join(homedir(), "Library/Logs", LABEL), { recursive: true });
  await writeFile(
    plistPath,
    buildLaunchAgentPlist({
      projectDir,
      intervalSeconds: options.intervalSeconds,
      nodePath: options.nodePath,
    }),
    "utf8",
  );

  await execFileAsync("launchctl", ["bootout", `gui/${process.getuid()}`, plistPath]).catch(() => {});
  await execFileAsync("launchctl", ["bootstrap", `gui/${process.getuid()}`, plistPath]);
  await execFileAsync("launchctl", ["kickstart", "-k", `gui/${process.getuid()}/${LABEL}`]);
  return plistPath;
}

export async function uninstallLaunchAgent(options = {}) {
  const plistPath = options.plistPath ?? defaultPlistPath();
  if (existsSync(plistPath)) {
    await execFileAsync("launchctl", ["bootout", `gui/${process.getuid()}`, plistPath]).catch(() => {});
    await rm(plistPath, { force: true });
  }
  return plistPath;
}
