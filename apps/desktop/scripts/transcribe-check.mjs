// Turns speech into text in the built app, by its own buttons, and reads the files it exported.
// Usage: CUEBROOK_TEST_MODEL=<ggml-tiny.bin> node scripts/transcribe-check.mjs <path to the program>
import { spawn, spawnSync } from "node:child_process";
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
const model = process.env.CUEBROOK_TEST_MODEL;
if (!process.argv[2] || !existsSync(program) || !model) {
  console.error("It needs the path of the program, and of ggml-tiny.bin in CUEBROOK_TEST_MODEL");
  process.exit(2);
}
const base = mkdtempSync(join(tmpdir(), "cuebrook-"));
const files = join(base, "Gravação de março");
let home = join(base, "home");
mkdirSync(join(home, "models"), { recursive: true });
mkdirSync(files);
copyFileSync(model, join(home, "models", "ggml-tiny.bin"));

// The same address three times, as a WAV file.
const here = dirname(fileURLToPath(import.meta.url));
const speech = readFileSync(resolve(here, "../../../crates/cuebrook-engine/tests/fixtures/address.raw"));
const samples = Buffer.concat([speech, speech, speech]);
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

const report = join(base, "report.txt");
let failed = 0;
const say = (good, text) => {
  if (!good) failed += 1;
  console.log(`${good ? "ok  " : "FAIL"} ${text}`);
};
function open(task, chosen = files) {
  rmSync(report, { force: true });
  const { status, signal } = spawnSync(program, {
    stdio: "inherit",
    timeout: 240_000,
    env: {
      ...process.env,
      CUEBROOK_HOME: home,
      CUEBROOK_SELF_CHECK: report,
      CUEBROOK_SELF_CHECK_TASK: task,
      CUEBROOK_SELF_CHECK_FILES: chosen,
    },
  });
  const text = existsSync(report) ? readFileSync(report, "utf8").trim() : `no report, ended with ${signal ?? status}`;
  return { good: status === 0, text };
}
const plain = (text) =>
  text
    .toLowerCase()
    .replace(/[^a-z ]/g, " ")
    .replace(/\s+/g, " ");
const said = "ask not what your country can do for you";
const times = (text) => plain(text).split(said).length - 1;

// The first run of someone new, that chose the model that is already here.
writeFileSync(join(home, "settings.json"), JSON.stringify({ model: "whisper-tiny" }));
// A computer that is shared with someone may give only some of its cores.
const cores = Number(process.env.CUEBROOK_TEST_CORES);
if (cores) writeFileSync(join(home, "acceleration.json"), JSON.stringify({ allowed: false, cores }));
const welcome = open("welcome");
say(welcome.good && times(welcome.text) === 1, `the first run ends with a text: ${welcome.text.slice(-190)}`);
const imported = open("import");
say(imported.good, `imported: ${imported.text}`);
const { good, text } = open("transcribe");
say(good && times(text) === 3, `speech became text on screen: ${text.slice(0, 160)}`);
const read = (name) => (existsSync(join(base, name)) ? readFileSync(join(base, name), "utf8") : "");
say(times(read("exported.txt")) === 3, "the TXT file has the whole text");
const srt = read("exported.srt");
say(times(srt.replace(/^\d+$|^.*-->.*$/gm, "")) === 3, "the SRT file has the whole text");
say(/^1\n00:00:0\d,\d{3} --> 00:00:\d\d,\d{3}\n/.test(srt), "the SRT file has the times in their form");

// The editor, with the sound of the computer at no volume.
const edited = open("edit");
say(edited.good, `the editor hears, cuts, names, replaces, exports and keeps a copy: ${edited.text}`);
const out = existsSync(join(base, "chosen")) ? readdirSync(join(base, "chosen")) : [];
const kinds = new Set(out.map((name) => name.split(".").at(-1)));
say(
  ["srt", "vtt", "ass", "ssa", "sbv", "txt", "docx", "pdf", "csv", "xlsx", "json", "cuebackup"].every((kind) =>
    kinds.has(kind),
  ),
  `every format is in the folder: ${[...kinds].join(", ")}`,
);
const document = out.find((name) => name.endsWith(".txt"));
say(
  /Kennedy: .*nation/s.test(document ? readFileSync(join(base, "chosen", document), "utf8") : ""),
  "the text has the name and the new word",
);
const brought = open("bring", join(base, "exported.cuebrook"));
say(
  brought.good && brought.text === "came=true left=false",
  `a project came, and a backup brought the library back: ${brought.text}`,
);

// And the text in another language, when there is a model for it.
const translator = process.env.CUEBROOK_TEST_TRANSLATOR;
if (translator) {
  linkSync(translator, join(home, "models", "hy-mt3-1.8b-q4_k_m.gguf"));
  const translated = open("translate");
  say(
    translated.good && /pergunt/i.test(translated.text) && /país/i.test(translated.text),
    `the text is in Portuguese: ${translated.text.slice(0, 200)}`,
  );
}

// Subtitles over a video that the window plays, and over one that it does not. An AppImage plays none, and has the light preview for all.
const plays = !process.env.APPIMAGE_EXTRACT_AND_RUN;
const films = join(base, "Filmes");
mkdirSync(films);
for (const name of ["address.mp4", "address.avi"]) copyFileSync(join(here, "fixtures", name), join(films, name));
const second = join(base, "second");
mkdirSync(join(second, "models"), { recursive: true });
copyFileSync(model, join(second, "models", "ggml-tiny.bin"));
for (const name of ["settings.json", "acceleration.json"])
  if (existsSync(join(home, name))) copyFileSync(join(home, name), join(second, name));
const first = home;
home = second;
const came = open("import", films);
say(came.good, `two videos came in: ${came.text}`);
const heard = open("transcribe", films);
say(heard.good, `they were transcribed: ${heard.text.slice(0, 80)}`);
const captioned = open("captions", films);
say(
  captioned.good && (plays ? /drift=\d{1,3}ms/ : /light light/).test(captioned.text),
  `subtitles over the video, in step with the sound: ${captioned.text}`,
);
const rendered = open("render", films);
const video = existsSync(join(base, "chosen"))
  ? readdirSync(join(base, "chosen")).filter((name) => name.endsWith(".mp4"))
  : [];
say(
  rendered.good && video.length === 1 && (plays ? /piece=\d/ : /piece=not-played/).test(rendered.text),
  `a finished video, and a piece of it watched before: ${rendered.text} ${video.join(", ")}`,
);
home = first;

// The same recording by an outside service, that here is a server of this computer.
const server = spawn(process.execPath, [
  "-e",
  `require("node:http").createServer((ask, answer) => {
    let size = 0;
    ask.on("data", (piece) => (size += piece.length));
    ask.on("end", () => {
      process.stdout.write(ask.url + " " + size + "\\n");
      answer.end(JSON.stringify({ text: "", segments: [{ start: 1, end: 3, text: " Palavras de fora." }] }));
    });
  }).listen(0, "127.0.0.1", function () { process.stdout.write("port " + this.address().port + "\\n"); });`,
]);
const lines = [];
server.stdout.on("data", (text) => lines.push(...String(text).split("\n").filter(Boolean)));
while (!lines.length) await new Promise((done) => setTimeout(done, 50));
const address = `http://127.0.0.1:${lines[0].split(" ")[1]}/v1`;
writeFileSync(join(home, "providers.json"), JSON.stringify({ compatible: { address } }));
const outside = await new Promise((done) => setTimeout(() => done(open("service")), 0));
await new Promise((done) => setTimeout(done, 200));
const sent = Number(lines[1]?.split(" ")[1]);
say(
  outside.good && outside.text.includes("Palavras de fora"),
  `a service gave the text: ${outside.text.slice(0, 160)}`,
);
say(lines[1]?.startsWith("/v1/audio/transcriptions") && sent > samples.length, `it got the sound: ${lines[1]}`);
say(lines.length === 2, `one request, and nothing else: ${lines.slice(1).join(", ")}`);
server.kill();
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
process.exit(failed ? 1 : 0);
