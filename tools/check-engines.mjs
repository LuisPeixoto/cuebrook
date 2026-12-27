// Opens every program that ships with the app, right after it was built: one that does not run on this system says so here, with its own words.
// Usage: node tools/check-engines.mjs <target triple>
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const target = process.argv[2];
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const folder = join(root, "apps/desktop/src-tauri/binaries");
const end = target?.includes("windows") ? ".exe" : "";
// The ones for video cards need a library that not every computer has, and the app only uses them after they prove themselves there.
const programs = readdirSync(folder)
  .filter((name) => !/-(vulkan|vaapi|metal)-/.test(name))
  .filter((name) => name.startsWith("cuebrook-") && name.endsWith(`${target}${end}`));
if (!target || !programs.length) {
  console.error("It needs the target triple of programs that were built");
  process.exit(2);
}

const work = mkdtempSync(join(tmpdir(), "cuebrook-engines-"));
const speech = join(root, "crates/cuebrook-engine/tests/fixtures/address.raw");
// The same speech as decimals and three times as fast, that is what the model that takes the noise out reads.
const quick = readFileSync(speech).subarray(0, 32_000 * 3);
const wide = new Float32Array((quick.length / 2) * 3).map(
  (_, at) => quick.readInt16LE(Math.floor(at / 3) * 2) / 32_768,
);
const loud = join(work, "loud.f32");
writeFileSync(loud, wide);
const clean = join(work, "clean.f32");
const model = (name) => join(folder, name);

let failed = 0;
/** Without what it needs, one of ours says that it was called in a wrong way, and leaves with 1. */
const alone = /"code":\s*"(arguments|options)"/;
const run = (what, name, list, expected, good = () => true) => {
  const start = Date.now();
  const { status, signal, error, stdout, stderr } = spawnSync(join(folder, name), list, {
    encoding: "utf8",
    timeout: 60_000,
    stdio: ["ignore", "pipe", "pipe"],
  });
  const right = !error && expected.test(stdout) && good();
  console.log(`${right ? "ok  " : "FAIL"} ${name}: ${what}, in ${Date.now() - start} ms`);
  if (right) return;
  failed += 1;
  console.log(`     status ${status}, signal ${signal}${error ? `, ${error.message}` : ""}`);
  for (const text of [stdout, stderr]) if (text) console.log(text.trim().split("\n").slice(-12).join("\n"));
};

for (const name of programs) {
  if (/ffmpeg|ffprobe/.test(name)) run("its version", name, ["-hide_banner", "-version"], /^ff\w+ version/);
  else if (name.includes("-cli-")) run("its version", name, ["--version"], /^cuebrook \d/);
  else run("it opens", name, [], alone);
}
const voice = `cuebrook-voice-${target}${end}`;
const listen = [
  "listen",
  "--model",
  model("voice-sounds.onnx"),
  "--labels",
  model("voice-sounds.csv"),
  "--audio",
  speech,
];
run("it hears speech", voice, [...listen, "--threads", "2"], /"name":"Speech"[^]*"kind":"end"/);
const take = ["clean", "--model", model("voice-clean.onnx"), "--audio", loud, "--out", clean, "--limit", "12"];
run("it takes noise out of three seconds", voice, [...take, "--threads", "2"], /"kind":"end"/, () => {
  return statSync(clean, { throwIfNoEntry: false })?.size === wide.byteLength;
});
rmSync(work, { recursive: true, force: true });
process.exit(failed ? 1 : 0);
