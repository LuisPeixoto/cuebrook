// The signed list that says to every copy of Cuebrook which version there is (docs/adr/0017-updates.md).
//   node tools/release-list.mjs key <file>          makes the key of who publishes, once, and writes its public half in the code. Keep the file secret.
//   node tools/release-list.mjs make <folder> --version 1.0.0 --url <address of the files> --notes <json> [--channel stable]
//   node tools/release-list.mjs check <list>
// The key that signs is the file in CUEBROOK_RELEASE_KEY_FILE, or the text in CUEBROOK_RELEASE_KEY.
import { createHash, createPrivateKey, createPublicKey, generateKeyPairSync, sign, verify } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const PUBLIC = join(root, "crates/cuebrook-library/release.pub");
const raw = (key) => Buffer.from(key.export({ format: "jwk" }).x, "base64url").toString("base64");

/** What each file is, by its name. */
const KINDS = [
  [/_aarch64\.app\.tar\.gz$/, "macos-aarch64-app"],
  [/_x64\.app\.tar\.gz$/, "macos-x86_64-app"],
  [/_amd64\.AppImage$/, "linux-x86_64-appimage"],
  [/_x64-setup\.exe$/, "windows-x86_64-exe"],
  [/_x64.*\.msi$/, "windows-x86_64-msi"],
];
/** `component-whisper-1.9.7-macos-aarch64.zip`, or `component-geopolitics-2027-01-10-any.json`. */
const COMPONENT = /^component-([a-z]+)-([\d.-]+?)-(any|(?:macos|linux|windows)-(?:x86_64|aarch64))\.(?:zip|json)$/;

export const seal = (release, key) => ({
  release,
  signature: sign(null, Buffer.from(release), key).toString("base64"),
});

export function makeList(folder, { version, url, notes, key }) {
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`"${version}" is not a version`);
  const promise = (name) => {
    const bytes = readFileSync(join(folder, name));
    return {
      url: `${url.replace(/\/$/, "")}/${encodeURIComponent(name)}`,
      size: bytes.length,
      sha256: createHash("sha256").update(bytes).digest("hex"),
    };
  };
  const [files, components] = [{}, {}];
  for (const name of readdirSync(folder).sort()) {
    const kind = KINDS.find(([ending]) => ending.test(name))?.[1];
    if (kind) files[kind] = promise(name);
    const [, id, number, system] = COMPONENT.exec(name) ?? [];
    if (id) {
      const one = (components[id] ??= { id, version: number, apps: [version], files: {} });
      if (one.version !== number) throw new Error(`${id} is here in two versions`);
      one.files[system] = promise(name);
    }
  }
  if (!Object.keys(files).length) throw new Error(`There is nothing to install in ${folder}`);
  return seal(JSON.stringify({ version, notes, files, components: Object.values(components) }), key);
}

export const isGood = (list, key) =>
  verify(null, Buffer.from(list.release), key, Buffer.from(list.signature, "base64"));

function main() {
  const { positionals, values } = parseArgs({
    allowPositionals: true,
    options: {
      version: { type: "string" },
      url: { type: "string" },
      notes: { type: "string" },
      channel: { type: "string", default: "stable" },
    },
  });
  const [order, place] = positionals;
  if (order === "key" && place) {
    if (existsSync(place))
      throw new Error(`${place} is there already. A new key would leave every copy without updates.`);
    if (existsSync(PUBLIC) && statSync(PUBLIC).size > 0) throw new Error("The code already has a key.");
    const { privateKey, publicKey } = generateKeyPairSync("ed25519");
    writeFileSync(place, privateKey.export({ type: "pkcs8", format: "pem" }), { mode: 0o600, flag: "wx" });
    writeFileSync(PUBLIC, `${raw(publicKey)}\n`);
    console.log(
      `The secret half is in ${place}. Keep a copy in another place: without it, nobody can publish an update.`,
    );
  } else if (order === "make" && place) {
    const text = process.env.CUEBROOK_RELEASE_KEY ?? readFileSync(process.env.CUEBROOK_RELEASE_KEY_FILE ?? "", "utf8");
    const key = createPrivateKey(text);
    if (raw(createPublicKey(key)) !== readFileSync(PUBLIC, "utf8").trim())
      throw new Error("This key is not the one that the app knows.");
    const notes = JSON.parse(readFileSync(values.notes, "utf8"));
    const list = makeList(place, { version: values.version, url: values.url, notes, key });
    const out = join(root, "releases", `${values.channel === "preview" ? "preview" : "stable"}.json`);
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, `${JSON.stringify(list, null, 2)}\n`);
    console.log(out);
  } else if (order === "check" && place) {
    const key = createPublicKey({
      key: {
        kty: "OKP",
        crv: "Ed25519",
        x: Buffer.from(readFileSync(PUBLIC, "utf8").trim(), "base64").toString("base64url"),
      },
      format: "jwk",
    });
    if (!isGood(JSON.parse(readFileSync(place, "utf8")), key)) throw new Error("The signature is not good.");
    console.log("The signature is good.");
  } else {
    console.error("See the start of this file.");
    process.exit(2);
  }
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    main();
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
