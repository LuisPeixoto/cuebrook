// The built app and other programs: a plugin that is installed and used by its buttons, the command of the terminal, the local API and the watched folder.
// Usage: CUEBROOK_TEST_MODEL=<ggml-tiny.bin> node scripts/extend-check.mjs <path to the program> <final-cut.cueplugin>
import { spawn, spawnSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { request } from "node:http";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const [program, plugin] = process.argv.slice(2).map((path) => resolve(path));
const model = process.env.CUEBROOK_TEST_MODEL;
if (!plugin || !existsSync(program) || !existsSync(plugin) || !model) {
  console.error("It needs the paths of the program and of a plugin, and a model in CUEBROOK_TEST_MODEL");
  process.exit(2);
}
const base = mkdtempSync(join(tmpdir(), "cuebrook-extend-"));
const [home, files, commands] = ["home", "Entrada de vídeos", "commands"].map((name) => join(base, name));
for (const folder of [join(home, "models"), files, commands]) mkdirSync(folder, { recursive: true });
copyFileSync(model, join(home, "models", "ggml-tiny.bin"));
writeFileSync(join(home, "settings.json"), JSON.stringify({ model: "whisper-tiny", language: "pt-BR" }));
const video = resolve(dirname(fileURLToPath(import.meta.url)), "fixtures/address.mp4");
copyFileSync(video, join(files, "Discurso.mp4"));
const chosen = join(files, basename(plugin));

/** A piece of what is said in the video. */
const SAID = /country can do/i;
const report = join(base, "report.txt");
let failed = 0;
const say = (good, text) => {
  if (!good) failed += 1;
  console.log(`${good ? "ok  " : "FAIL"} ${text}`);
};
const env = (task, chosenFile) => ({
  ...process.env,
  CUEBROOK_HOME: home,
  CUEBROOK_COMMAND_FOLDER: commands,
  CUEBROOK_SELF_CHECK: report,
  CUEBROOK_SELF_CHECK_TASK: task,
  CUEBROOK_SELF_CHECK_FILES: chosenFile,
});
const read = () => (existsSync(report) ? readFileSync(report, "utf8").trim() : "no report");
const open = (task, chosenFile) => {
  rmSync(report, { force: true });
  const { status } = spawnSync(program, { stdio: "inherit", timeout: 200_000, env: env(task, chosenFile) });
  return { good: status === 0, text: read() };
};
const word = (text, name) => new RegExp(`${name}=(\\S+)`).exec(text)?.[1];
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

const imported = open("import", join(files, "Discurso.mp4"));
say(imported.good, `imported: ${imported.text}`);
copyFileSync(plugin, chosen);
const used = open("extend", chosen);
const password = word(used.text, "password") ?? "";
say(used.good, `by the buttons: ${used.text.replace(password, "…")}`);
const made = readdirSync(files).find((name) => name.endsWith(".fcpxml"));
say(
  made &&
    readFileSync(join(files, made), "utf8").includes("<caption") &&
    SAID.test(readFileSync(join(files, made), "utf8")),
  `the plugin made ${made}`,
);

const command = readdirSync(commands)[0];
const said = spawnSync(join(commands, command ?? ""), ["--version"], {
  encoding: "utf8",
  shell: process.platform === "win32",
});
say(/^cuebrook \d/.test(said.stdout), `the command answers: ${said.stdout?.trim()}`);
const listed = spawnSync(join(commands, command ?? ""), ["models"], {
  encoding: "utf8",
  shell: process.platform === "win32",
  env: { ...process.env, CUEBROOK_HOME: home },
});
say(/whisper-tiny.*(installed|instalado|here|aqui)/.test(listed.stdout), "the command sees the models of the app");

const kept = open("vault", chosen);
say(kept.good, `a project with a password: ${kept.text}`);
// It was open when the app closed, so nothing of it can be read now.
const readable = readdirSync(home, { recursive: true, withFileTypes: true })
  .filter((one) => one.isFile() && !one.parentPath.includes("models"))
  .filter((one) => SAID.test(readFileSync(join(one.parentPath, one.name), "latin1")));
say(readable.length === 0, `no file of the app has the text: ${readable.map((one) => one.name).join(", ") || "none"}`);

// The second time, everything that was chosen is still on.
rmSync(report, { force: true });
const app = spawn(program, { stdio: "inherit", env: env("wait", chosen) });
const ended = new Promise((done) => app.on("exit", done));
const ask = (method, path, { body, headers } = {}) =>
  new Promise((done) => {
    const text = body ? JSON.stringify(body) : "";
    const how = { authorization: `Bearer ${password}`, "content-length": Buffer.byteLength(text), ...headers };
    const call = request(
      { host: "127.0.0.1", port: Number(word(used.text, "port")), method, path, headers: how },
      (answer) => {
        let all = "";
        answer.on("data", (part) => (all += part));
        answer.on("end", () => done({ status: answer.statusCode, body: JSON.parse(all || "null") }));
      },
    );
    call.on("error", () => done({ status: 0 }));
    call.end(text);
  });
let hello = { status: 0 };
for (let tries = 0; tries < 100 && hello.status !== 200; tries += 1) {
  await pause(200);
  hello = await ask("GET", "/v1");
}
say(hello.body?.name === "Cuebrook", `the local API answers: ${JSON.stringify(hello)}`);
for (const [what, headers, status] of [
  ["no password", { authorization: "" }, 401],
  ["another password", { authorization: `Bearer ${"a".repeat(43)}` }, 401],
  ["a page of the internet", { origin: "https://example.com" }, 403],
  ["another name of this computer", { host: "example.com" }, 403],
])
  say((await ask("GET", "/v1/projects", { headers })).status === status, `${what} gets ${status}`);
const started = await ask("POST", "/v1/transcriptions", { body: { file: video } });
say(started.body?.tasks?.length === 1 && started.status === 202, `it starts a transcription: ${started.status}`);
started.body ??= {};
// The folder was looked at when the app opened, so what comes now is new.
await pause(4000);
copyFileSync(video, join(files, "Chegou agora.mp4"));
let task = {};
for (let tries = 0; tries < 200 && !["done", "failed"].includes(task.state); tries += 1) {
  await pause(150);
  task = (await ask("GET", `/v1/tasks/${started.body.tasks?.[0]}`)).body ?? {};
}
const subtitles = await ask("GET", `/v1/projects/${started.body.project}/subtitles`);
say(
  task.state === "done" && /country/i.test(subtitles.body?.files?.[0]?.text),
  `it gives the subtitles: ${task.state}`,
);
const status = await ended;
say(status === 0 && word(read(), "brought") === "2" && word(read(), "texts") === "2", `the watched folder: ${read()}`);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
process.exit(failed ? 1 : 0);
