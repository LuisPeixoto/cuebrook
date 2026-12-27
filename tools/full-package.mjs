// The full installation: a folder with the installer and the models already chosen, for computers without internet (docs/releasing.md).
//   node tools/full-package.mjs <folder> [--models id,id] [--installer <file>] [--from <folder with models>]
// It is some gigabytes, more than GitHub takes in one file, so who needs it makes it: a school, a newsroom, or someone for a friend.
import { createHash } from "node:crypto";
import {
  copyFileSync,
  createReadStream,
  createWriteStream,
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const { positionals, values } = parseArgs({
  allowPositionals: true,
  options: {
    // Transcription, translation, speakers, and a model that reviews and summarises.
    models: { type: "string", default: "whisper-large-v3-turbo-q5,whisper-base,hy-mt3-1.8b,titanet-small,gemma-4-e4b" },
    installer: { type: "string" },
    from: { type: "string" },
  },
});
if (!positionals[0]) {
  console.error("It needs the folder to make.");
  process.exit(2);
}
const catalogue = JSON.parse(readFileSync(join(root, "crates/cuebrook-models/catalogue.json"), "utf8"));
const out = resolve(positionals[0]);
const folder = join(out, "cuebrook-models");
const wanted = values.models.split(",").map((id) => {
  const model = catalogue.find((one) => one.id === id);
  if (!model) throw new Error(`There is no model "${id}". These are: ${catalogue.map((one) => one.id).join(", ")}`);
  return model;
});
mkdirSync(folder, { recursive: true });
const sum = async (path) => {
  const hash = createHash("sha256");
  await pipeline(createReadStream(path), hash);
  return hash.digest("hex");
};
for (const model of wanted) {
  for (const part of model.parts?.length ? model.parts : [model]) {
    const to = join(folder, part.file);
    if (existsSync(to) && statSync(to).size === part.size) continue;
    const here = values.from && join(values.from, part.file);
    const fresh = `${to}.part`;
    if (here && existsSync(here)) copyFileSync(here, fresh);
    else {
      const answer = await fetch(part.url);
      if (!answer.ok) throw new Error(`${part.url}: ${answer.status}`);
      await pipeline(Readable.fromWeb(answer.body), createWriteStream(fresh));
    }
    if ((await sum(fresh)) !== part.sha256) {
      rmSync(fresh);
      throw new Error(`${part.file} is not the file that was published`);
    }
    renameSync(fresh, to);
    console.log(`${part.file}  ${(part.size / 1e6).toFixed(0)} MB`);
  }
}
if (values.installer) copyFileSync(values.installer, join(out, basename(values.installer)));
writeFileSync(
  join(out, "README.txt"),
  `Cuebrook, full installation\n\n1. Install Cuebrook with the file in this folder.\n2. Keep this disk plugged in, or copy the folder "cuebrook-models" to your downloads.\n3. Open Cuebrook. It finds the models by itself, checks each one and copies them. On a Mac, press\n   "I already have the models in a folder" and choose "cuebrook-models". It needs no internet.\n\nModels and their licences:\n${wanted
    .map((model) => `- ${model.name}: ${model.licence}`)
    .join("\n")}\n`,
);
console.log(`${out}: ${(wanted.reduce((all, model) => all + model.size, 0) / 1e9).toFixed(1)} GB of models`);
