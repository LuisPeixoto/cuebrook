// Opens the built app three times: it chooses, it remembers, and it says so when its file is damaged.
// Usage: node scripts/restart-check.mjs <path to the program>
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const program = resolve(process.argv[2] ?? "");
if (!process.argv[2] || !existsSync(program)) {
  console.error(`There is no program at ${program}`);
  process.exit(2);
}
const home = mkdtempSync(join(tmpdir(), "cuebrook-"));
const file = join(home, "settings.json");
const report = join(home, "report.txt");
let failed = 0;

function open(name, task, expected) {
  rmSync(report, { force: true });
  const { status, signal } = spawnSync(program, {
    env: { ...process.env, CUEBROOK_HOME: home, CUEBROOK_SELF_CHECK: report, CUEBROOK_SELF_CHECK_TASK: task },
    stdio: "inherit",
    timeout: 60_000,
  });
  const text = existsSync(report) ? readFileSync(report, "utf8").trim() : `no report, ended with ${signal ?? status}`;
  const missing = expected.filter((part) => !text.split(" ").includes(part));
  if (status !== 0 || missing.length) failed += 1;
  console.log(
    `${status !== 0 || missing.length ? "FAIL" : "ok  "} ${name}: ${text}${missing.length ? `, expected ${missing.join(" ")}` : ""}`,
  );
}

open("choose the dark theme and English", "choose", ["theme=dark", "language=en", "notice=no"]);
open("open again and remember", "read", ["theme=dark", "language=en", "notice=no"]);
const damaged = '{"theme":"da';
writeFileSync(file, damaged);
open("open with a damaged file and say so", "read", ["language=pt-BR", "notice=yes"]);
if (readFileSync(file, "utf8") !== damaged) {
  failed += 1;
  console.log("FAIL the damaged file was changed before the person chose anything");
}
rmSync(home, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
process.exit(failed ? 1 : 0);
