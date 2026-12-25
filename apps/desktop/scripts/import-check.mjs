// Imports a folder with every format into the built app, by its own buttons, kills it in the middle and opens it again.
// Usage: node scripts/import-check.mjs <path to the program>
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const program = resolve(process.argv[2] ?? "");
if (!process.argv[2] || !existsSync(program)) {
  console.error(`There is no program at ${program}`);
  process.exit(2);
}
const base = mkdtempSync(join(tmpdir(), "cuebrook-"));
const home = join(base, "home");
// A folder as people have them: accents, spaces, signs and a long way.
const files = join(
  base,
  "Produção 2026",
  "Entrevistas & sobras (100%)",
  "a very long name of a folder".repeat(4),
  "Dia 3",
);
mkdirSync(files, { recursive: true });
mkdirSync(home);
const fixtures = resolve(dirname(fileURLToPath(import.meta.url)), "../../../crates/cuebrook-media/tests/fixtures");
// One by one: on Windows, the copy of whole folders of Node does not find a folder with accents.
for (const name of readdirSync(fixtures)) copyFileSync(join(fixtures, name), join(files, name));
if (readdirSync(files).length !== 23)
  throw new Error(`There are ${readdirSync(files).length} files to import, and not 23`);
const sums = () =>
  readdirSync(files)
    .sort()
    .map(
      (name) =>
        `${name} ${createHash("sha256")
          .update(readFileSync(join(files, name)))
          .digest("hex")}`,
    )
    .join("\n");
const before = sums();
const report = join(base, "report.txt");
const log = join(home, "logs", "cuebrook.jsonl");
let failed = 0;
const say = (good, text) => {
  if (!good) failed += 1;
  console.log(`${good ? "ok  " : "FAIL"} ${text}`);
};

/** Runs a task. With `until`, the app is killed as soon as the log has that word. */
function open(task, until) {
  rmSync(report, { force: true });
  return new Promise((done) => {
    const app = spawn(program, {
      stdio: "inherit",
      // A group of its own, because an AppImage is a launcher with the app inside: killing only the first leaves the second alive.
      detached: process.platform !== "win32",
      env: {
        ...process.env,
        CUEBROOK_HOME: home,
        CUEBROOK_SELF_CHECK: report,
        CUEBROOK_SELF_CHECK_TASK: task,
        CUEBROOK_SELF_CHECK_FILES: files,
      },
    });
    const kill = () => (process.platform === "win32" ? app.kill("SIGKILL") : process.kill(-app.pid, "SIGKILL"));
    let killed = false;
    const watch = setInterval(() => {
      if (until && existsSync(log) && readFileSync(log, "utf8").includes(until)) {
        killed = kill();
        clearInterval(watch);
      }
    }, 5);
    const late = setTimeout(kill, 100_000);
    app.on("exit", (status, signal) => {
      clearInterval(watch);
      clearTimeout(late);
      const text = existsSync(report)
        ? readFileSync(report, "utf8").trim()
        : `no report, ended with ${signal ?? status}`;
      done({ status, killed, text });
    });
  });
}

const whole = "media=19 ready=18 picture-only=1 failed=0";
const cut = await open("import", '"note":"imported"');
say(cut.killed, "killed right after the files entered the project");
const again = await open("library");
say(again.status === 0 && again.text === whole, `opened again, and it finished by itself: ${again.text}`);
const notes = readFileSync(log, "utf8");
say(notes.includes('"note":"closed-by-force"'), "the log says that it was closed by force");
say(!/Produ|Entrevistas|Dia 3|clip|tone/.test(notes), "the log has no name of a folder or of a file");

rmSync(home, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
mkdirSync(home);
const straight = await open("import");
say(straight.status === 0 && straight.text === `listed=23 ${whole}`, `imported without a stop: ${straight.text}`);
say(sums() === before, "no original changed");
if (failed) console.log(existsSync(log) ? readFileSync(log, "utf8").slice(-1500) : "no log");
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
process.exit(failed ? 1 : 0);
