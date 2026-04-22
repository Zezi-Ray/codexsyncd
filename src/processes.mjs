import { execFile } from "node:child_process";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);

export async function hasRunningCodexProcess() {
  const { stdout } = await execFileAsync("ps", ["-axo", "pid=,comm=,command="], {
    maxBuffer: 1024 * 1024,
  });

  const selfPid = String(process.pid);
  return stdout
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
    .some((line) => {
      const [pid, comm, ...rest] = line.split(/\s+/);
      if (pid === selfPid) {
        return false;
      }
      const command = rest.join(" ");
      if (command.includes("codex-auth-syncd")) {
        return false;
      }
      return comm === "codex" || /\/codex(?:\s|$)/.test(command);
    });
}
