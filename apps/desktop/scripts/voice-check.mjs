// Voices in the built app, by its own buttons: who speaks, a treated sound, a live session with a file in the place of the microphone, and a dubbing.
// CUEBROOK_TEST_PARTS=voices,live,dub,understand chooses some of them.
// Usage: CUEBROOK_TEST_MODELS=<folder with the models> node scripts/voice-check.mjs <path to the program>
import { spawnSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  linkSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const program = resolve(process.argv[2] ?? "");
const models = process.env.CUEBROOK_TEST_MODELS;
if (!process.argv[2] || !existsSync(program) || !models) {
  console.error("It needs the path of the program, and the folder of the models in CUEBROOK_TEST_MODELS");
  process.exit(2);
}
const base = mkdtempSync(join(tmpdir(), "cuebrook-voice-"));
const [home, files] = [join(base, "home"), join(base, "Reunião")];
mkdirSync(join(home, "models"), { recursive: true });
mkdirSync(files);
const bring = (name) => {
  const from = join(models, name);
  if (!existsSync(from)) return false;
  const to = join(home, "models", name);
  // A link takes no room, and does not work between two disks.
  try {
    linkSync(from, to);
  } catch {
    copyFileSync(from, to);
  }
  return true;
};
for (const name of ["ggml-base.bin", "nemo_en_titanet_small.onnx", "vocals.fp16.onnx", "accompaniment.fp16.onnx"])
  if (!bring(name)) throw new Error(`${name} is not in the folder of the models`);
const parts = (process.env.CUEBROOK_TEST_PARTS ?? "voices,live,dub,understand").split(",");
const thinks = bring("gemma-4-e4b-it-q4_0.gguf") && bring("embeddinggemma-2-q8_0.gguf");
const translates = bring("hy-mt3-1.8b-q4_k_m.gguf");
const speaks = readdirSync(models).filter((name) => name.startsWith("supertonic3-") && bring(name)).length === 16;

const here = dirname(fileURLToPath(import.meta.url));
const speech = readFileSync(resolve(here, "../../../crates/cuebrook-engine/tests/fixtures/address.raw"));
// The speech, four seconds of an empty room, and the speech again.
const samples = Buffer.concat([speech, Buffer.alloc(4 * 32_000), speech]);
const head = Buffer.alloc(44);
head.write("RIFF", 0);
head.writeUInt32LE(36 + samples.length, 4);
head.write("WAVEfmt ", 8);
head.writeUInt32LE(16, 16);
head.writeUInt16LE(1, 20);
head.writeUInt16LE(1, 22);
head.writeUInt32LE(16000, 24);
head.writeUInt32LE(32000, 28);
head.writeUInt16LE(2, 32);
head.writeUInt16LE(16, 34);
head.write("data", 36);
head.writeUInt32LE(samples.length, 40);
writeFileSync(join(files, "Discurso.wav"), Buffer.concat([head, samples]));
const microphone = join(base, "microphone.raw");
writeFileSync(microphone, samples);
writeFileSync(join(home, "settings.json"), JSON.stringify({ model: "whisper-base", language: "pt-BR" }));
const cores = Number(process.env.CUEBROOK_TEST_CORES);
if (cores) writeFileSync(join(home, "acceleration.json"), JSON.stringify({ allowed: false, cores }));

const report = join(base, "report.txt");
let failed = 0;
const say = (good, text) => {
  if (!good) failed += 1;
  console.log(`${good ? "ok  " : "FAIL"} ${text}`);
};
function open(task) {
  rmSync(report, { force: true });
  const { status, signal } = spawnSync(program, {
    stdio: "inherit",
    timeout: 280_000,
    env: {
      ...process.env,
      CUEBROOK_HOME: home,
      CUEBROOK_FAKE_INPUT: microphone,
      CUEBROOK_SELF_CHECK: report,
      CUEBROOK_SELF_CHECK_TASK: task,
      CUEBROOK_SELF_CHECK_FILES: files,
    },
  });
  const text = existsSync(report) ? readFileSync(report, "utf8").trim() : `no report, ended with ${signal ?? status}`;
  return { good: status === 0, text };
}
const number = (text, name) => Number(new RegExp(`${name}=(-?[\\d.]+)`).exec(text)?.[1]);

const imported = open("import");
say(imported.good, `imported: ${imported.text}`);
if (parts.includes("voices")) {
  const voices = open("voices");
  const treated = Math.abs(number(voices.text, "loudness") + 16) < 1 && number(voices.text, "removed") === 1;
  // The second speech ends 26 seconds after the start of the original.
  const placed = number(voices.text, "last") > 23_500;
  say(
    voices.good && number(voices.text, "people") === 1 && treated && placed,
    `people, treatment and times: ${voices.text}`,
  );
}
if (parts.includes("live")) {
  const live = open("live");
  const kinds = translates ? "transcript+transcript+translation" : "transcript+transcript";
  say(
    live.good && live.text.includes(`layers=${kinds}`) && number(live.text, "tracks") === 3,
    `a live session: ${live.text}`,
  );
}
if (translates && speaks && parts.includes("dub")) {
  const dub = open("dub");
  const saved = existsSync(join(base, "exported.mp3")) ? readFileSync(join(base, "exported.mp3")) : Buffer.alloc(0);
  say(dub.good && dub.text.includes("mixed=true"), `a dubbing: ${dub.text}`);
  say(saved.includes("trainedAlgorithmicMedia"), "the file says that a machine made its voice");
} else console.log("skip the dubbing");
if (thinks && parts.includes("understand")) {
  const understood = open("understand");
  const { text } = understood;
  say(
    understood.good && number(text, "facts") > 0 && number(text, "titles") === 3 && /country/i.test(text),
    `what was understood: ${text}`,
  );
} else console.log("skip what is understood");
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
process.exit(failed ? 1 : 0);
