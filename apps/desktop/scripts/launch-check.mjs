// Opens the built app, lets it measure itself inside the system's real webview, and prints its report.
// Usage: node scripts/launch-check.mjs <path to the program>
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const program = resolve(process.argv[2] ?? "");
if (!process.argv[2] || !existsSync(program)) {
  console.error(`There is no program at ${program}`);
  process.exit(2);
}
const home = mkdtempSync(join(tmpdir(), "cuebrook-"));
const report = join(home, "report.txt");
const child = spawn(program, {
  env: { ...process.env, CUEBROOK_HOME: home, CUEBROOK_SELF_CHECK: report },
  stdio: "inherit",
});
const limit = setTimeout(() => child.kill("SIGKILL"), 150_000);
child.on("error", (error) => {
  console.error(error.message);
  process.exit(2);
});
child.on("exit", (code, signal) => {
  clearTimeout(limit);
  console.log(
    existsSync(report) ? readFileSync(report, "utf8") : `No report. The program ended with ${signal ?? code}.`,
  );
  const passed = code === 0 && existsSync(report);
  rmSync(home, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  process.exit(passed ? 0 : 1);
});
