// An installed app finds a newer one, brings it, and puts it in its own place, by its buttons. The publisher is this script, in this same computer.
// Usage: node scripts/update-check.mjs <Cuebrook.app, or the program on Linux>
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { generateKeyPairSync } from "node:crypto";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { makeList, seal } from "../../../tools/release-list.mjs";

const given = resolve(process.argv[2] ?? "");
const mac = process.platform === "darwin";
if (!process.argv[2] || !existsSync(given) || !(mac || process.platform === "linux")) {
  console.error("It needs the path of Cuebrook.app on macOS, or of the program on Linux");
  process.exit(2);
}
const base = mkdtempSync(join(tmpdir(), "cuebrook-update-"));
const [home, place, published, making] = ["home", "Applications", "published", "making"].map((name) =>
  join(base, name),
);
for (const folder of [home, place, published, making]) mkdirSync(folder);
writeFileSync(join(home, "settings.json"), JSON.stringify({ language: "pt-BR", welcomed: "yes" }));
const run = (program, ...args) => execFileSync(program, args, { stdio: ["ignore", "ignore", "inherit"] });

const NEW = "99.0.0";
let app, program, version;
if (mac) {
  app = join(place, "Cuebrook.app");
  // The links and the signature have to stay as they are.
  run("/usr/bin/ditto", given, app);
  run("/usr/bin/ditto", given, join(making, "Cuebrook.app"));
  const plist = join(making, "Cuebrook.app/Contents/Info.plist");
  run("/usr/bin/plutil", "-replace", "CFBundleShortVersionString", "-string", NEW, plist);
  run("/usr/bin/codesign", "--force", "--deep", "--sign", "-", join(making, "Cuebrook.app"));
  const name = `Cuebrook_${NEW}_${process.arch === "arm64" ? "aarch64" : "x64"}.app.tar.gz`;
  run("/usr/bin/tar", "-czf", join(published, name), "-C", making, "Cuebrook.app");
  program = join(app, "Contents/MacOS/cuebrook");
  version = () =>
    execFileSync(
      "/usr/bin/plutil",
      ["-extract", "CFBundleShortVersionString", "raw", join(app, "Contents/Info.plist")],
      { encoding: "utf8" },
    ).trim();
} else {
  // The app only knows that it is in this file. The one that runs is the program that was built.
  app = join(place, "Cuebrook.AppImage");
  writeFileSync(app, "the old image");
  chmodSync(app, 0o755);
  writeFileSync(join(published, `Cuebrook_${NEW}_amd64.AppImage`), `the image ${NEW}`);
  program = given;
  version = () => (readFileSync(app, "utf8") === `the image ${NEW}` ? NEW : "old");
}
const component = join(published, "component-geopolitics-2099-01-01-any.json");
const glossary = JSON.parse(
  readFileSync(new URL("../../../crates/cuebrook-library/data/geopolitics.json", import.meta.url), "utf8"),
);
writeFileSync(component, JSON.stringify({ ...glossary, made: "2099-01-01" }));

const { privateKey, publicKey } = generateKeyPairSync("ed25519");
const server = createServer((ask, answer) => {
  const path = join(published, decodeURIComponent(ask.url.slice(1)));
  if (!existsSync(path)) return answer.writeHead(404).end();
  const bytes = readFileSync(path);
  const [, from, to] = /^bytes=(\d+)-(\d+)$/.exec(ask.headers.range ?? "") ?? [];
  if (from === undefined) return answer.writeHead(200, { "content-length": bytes.length }).end(bytes);
  const part = bytes.subarray(Number(from), Number(to) + 1);
  answer
    .writeHead(206, {
      "content-range": `bytes ${from}-${Number(from) + part.length - 1}/${bytes.length}`,
      "content-length": part.length,
    })
    .end(part);
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const url = `http://127.0.0.1:${server.address().port}`;
const list = makeList(published, {
  version: NEW,
  url,
  notes: { en: "A test.", "pt-BR": "Um teste." },
  key: privateKey,
});
// The component is for the app that is installed, and not for the new one.
const here = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8")).version;
const release = JSON.parse(list.release);
for (const one of release.components) one.apps = [here];
writeFileSync(join(published, "stable.json"), JSON.stringify(seal(JSON.stringify(release), privateKey)));

let failed = 0;
const say = (good, text) => {
  if (!good) failed += 1;
  console.log(`${good ? "ok  " : "FAIL"} ${text}`);
};
const report = join(base, "report.txt");
const open = (task, more = {}) =>
  new Promise((done) => {
    rmSync(report, { force: true });
    const child = spawn(program, {
      stdio: "inherit",
      env: {
        ...process.env,
        ...(mac ? {} : { APPIMAGE: app }),
        CUEBROOK_HOME: home,
        CUEBROOK_SELF_CHECK: report,
        CUEBROOK_SELF_CHECK_TASK: task,
        CUEBROOK_RELEASE_KEY: Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url").toString("base64"),
        CUEBROOK_RELEASE_PLACE: `${url}/`,
        ...more,
      },
    });
    const said = () => (existsSync(report) ? readFileSync(report, "utf8").trim() : "it left by itself");
    child.on("exit", (status) => done({ status, text: said() }));
  });

const before = version();
const first = await open("update");
say(first.status === 0, `by the buttons: ${first.text}`);
say(version() === NEW, `the new one took the place: ${before} became ${version()}`);
if (mac)
  say(spawnSync("/usr/bin/codesign", ["--verify", "--deep", "--strict", app]).status === 0, "its signature is whole");
say(readdirSync(place).length === 1, "nothing was left beside it");
say(readdirSync(join(home, "backups")).length > 0, "the library was copied before");
const glossaryHere = join(home, "components/geopolitics.json");
say(existsSync(glossaryHere), "a component was updated apart from the app");

// And then it leaves, by its buttons. In the bin of a person that does not exist.
mkdirSync(join(base, ".Trash"));
const left = await open("leave", { HOME: base });
say(left.status === 0 && !existsSync(app), `it uninstalls itself: ${left.text}`);
if (mac) say(existsSync(join(base, ".Trash/Cuebrook.app")), "it is in the bin, and not lost");
const stays = readdirSync(home).sort().join(" ");
say(
  !/projects|backups|components|logs/.test(stays) && stays.includes("settings.json"),
  `only what was chosen stays: ${stays}`,
);
server.close();
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
process.exit(failed ? 1 : 0);
