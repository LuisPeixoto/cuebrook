// Fails when a Tauri npm package and its Rust crate are on different major.minor releases.
// `tauri build` refuses to bundle in that case, so catch it in CI instead of at release time.
// It fails too when the package of a system would leave without a program.
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = (p) => fileURLToPath(new URL(`../../../${p}`, import.meta.url));
const lock = readFileSync(root("Cargo.lock"), "utf8");

const pairs = {
  tauri: "@tauri-apps/api",
};

const crateVersion = (name) => lock.match(new RegExp(`name = "${name}"\\nversion = "([^"]+)"`))?.[1];
const npmVersion = (name) => JSON.parse(readFileSync(root(`node_modules/${name}/package.json`), "utf8")).version;
const minor = (v) => v.split(".").slice(0, 2).join(".");

let failed = false;
for (const [crate, pkg] of Object.entries(pairs)) {
  const c = crateVersion(crate);
  const n = npmVersion(pkg);
  const ok = c && minor(c) === minor(n);
  console.log(`${ok ? "ok      " : "MISMATCH"} ${crate} ${c ?? "missing"}  and  ${pkg} ${n}`);
  failed ||= !ok;
}
// The list of a system takes the place of the common one, instead of adding to it. A program that is only in the common one would not ship there,
// and no test of the built app would see it, because there every program is in the same folder.
const config = (name) => JSON.parse(readFileSync(root(`apps/desktop/src-tauri/${name}`), "utf8")).bundle?.externalBin;
const common = config("tauri.conf.json");
let left = false;
for (const system of ["windows", "linux", "macos"]) {
  const name = `tauri.${system}.conf.json`;
  const list = existsSync(root(`apps/desktop/src-tauri/${name}`)) ? (config(name) ?? common) : common;
  const missing = common.filter((one) => !list.includes(one));
  console.log(`${missing.length ? "MISSING " : "ok      "} programs for ${system} ${missing.join(", ")}`);
  left ||= missing.length > 0;
}
// On Linux the films come by an address of this computer, and that is the only difference in what the window can reach.
const policy = (name) => JSON.parse(readFileSync(root(`apps/desktop/src-tauri/${name}`), "utf8")).app?.security?.csp;
const wanted = policy("tauri.conf.json").replace("media-src ", "media-src http://127.0.0.1:* ");
const same = policy("tauri.linux.conf.json") === wanted;
console.log(`${same ? "ok      " : "MISMATCH"} what the window can reach on linux`);
left ||= !same;
if (left) {
  console.error("\nThe file of the system has to follow tauri.conf.json.");
  process.exit(1);
}
if (failed) {
  console.error("\nAlign the versions: `cargo update -p <crate>` or change apps/desktop/package.json.");
  process.exit(1);
}
