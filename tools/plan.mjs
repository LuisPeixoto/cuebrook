// Keeps the plan consistent: phases, requirements and screens live in JSON, and the tables in docs/ are written from them.
// `node tools/plan.mjs` writes the tables; `--check` fails when one is stale or something was left out.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const check = process.argv.includes("--check");
const read = (path) => readFileSync(join(root, path), "utf8").replace(/\r\n/g, "\n");
const json = (path) => JSON.parse(read(path));
const errors = [];

const phases = json("docs/plan/phases.json");
const requirements = json("docs/plan/requirements.json");
const screens = json("design/screens.json");
const repository = "https://github.com/LuisPeixoto/cuebrook";

const file = (phase) => `${String(phase.number).padStart(2, "0")}-${phase.slug}.md`;
const phaseOf = new Map(requirements.map((r) => [r.id, r.phase]));
// Platform and quality describe how the program behaves. They need a phase, and only sometimes a screen.
const technical = (id) => /^(PLT|QUA)-/.test(id);
const at = (screen, phase) => screen.stages.find((stage) => stage.phase === phase);
const isNew = (screen, phase) => screen.stages[0].phase === phase;

// Rules
const unique = (ids, what) => {
  const seen = new Set();
  for (const id of ids) seen.has(id) ? errors.push(`${what} ${id} appears twice`) : seen.add(id);
};
unique(
  requirements.map((r) => r.id),
  "requirement",
);
unique(
  screens.map((s) => s.id),
  "screen",
);
for (const r of requirements) {
  if (!phases.some((p) => p.number === r.phase)) errors.push(`${r.id} is in phase ${r.phase}, which does not exist`);
  if (!["must", "should", "could"].includes(r.priority)) errors.push(`${r.id} has no priority`);
  if (!r.id.startsWith("QUA-") && !screens.some((s) => s.requirements.includes(r.id)))
    errors.push(`${r.id} has no screen`);
}
for (const phase of phases)
  if (!existsSync(join(root, "docs/phases", file(phase)))) errors.push(`phase ${phase.number} has no page`);
for (const screen of screens) {
  if (!screen.stages?.length) errors.push(`screen ${screen.id} is in no phase`);
  if (screen.stages.some((s, i) => i && s.phase <= screen.stages[i - 1].phase))
    errors.push(`screen ${screen.id}: phases out of order`);
  for (const id of screen.requirements) {
    if (!phaseOf.has(id)) errors.push(`screen ${screen.id} names ${id}, which does not exist`);
    else if (!technical(id) && !at(screen, phaseOf.get(id)))
      errors.push(`${id} is due in phase ${phaseOf.get(id)}, but ${screen.id} delivers nothing then`);
  }
}

// Tables
const table = (head, rows) =>
  [
    `| ${head.join(" | ")} |`,
    `|${head.map(() => "---").join("|")}|`,
    ...rows.map((row) => `| ${row.join(" | ")} |`),
  ].join("\n");
const priority = { must: "Must", should: "Should", could: "Could" };
const areas = [
  ["start", "Start and projects"],
  ["media", "Media and audio"],
  ["transcription", "Transcription"],
  ["translation", "Translation"],
  ["subtitles", "Subtitles"],
  ["video", "Video and export"],
  ["analysis", "Analysis and library"],
  ["live", "Live"],
  ["system", "Models, providers and tasks"],
  ["settings", "Settings"],
  ["feedback", "Warnings and search"],
  ["install", "Installation"],
];
const groups = [
  ["PLT", "Platform and architecture"],
  ["ENT", "Media and audio sources"],
  ["TRS", "Transcription"],
  ["TRD", "Translation"],
  ["FAL", "Speakers"],
  ["EDT", "Transcript editor"],
  ["LEG", "Subtitles"],
  ["VID", "Video and rendering"],
  ["MOD", "Models and providers"],
  ["TAR", "Tasks"],
  ["AUD", "Audio tools"],
  ["GEO", "Geopolitics, politics and journalism"],
  ["IAP", "AI post-processing"],
  ["MUL", "Multilingual projects"],
  ["VIV", "Live transcription"],
  ["PRJ", "Projects and history"],
  ["EXP", "Export and integration"],
  ["UIX", "Interface and experience"],
  ["SEG", "Security and privacy"],
  ["HAR", "Hardware"],
  ["QUA", "Quality"],
  ["DIF", "What sets it apart"],
  ["PLG", "Plugins"],
  ["DIS", "Distribution"],
];
for (const screen of screens)
  if (!areas.some(([id]) => id === screen.area)) errors.push(`screen ${screen.id} is in an unknown area`);
for (const r of requirements)
  if (!groups.some(([id]) => r.id.startsWith(`${id}-`))) errors.push(`${r.id} is in an unknown group`);

const picture = (screen, from) => `[${screen.title}](${from}design/screens/${screen.id}.webp)`;
const phaseSection = (phase) => {
  const own = screens.filter((s) => at(s, phase.number));
  const fresh = own.filter((s) => isNew(s, phase.number)).length;
  const due = requirements.filter((r) => r.phase === phase.number);
  const inPhase = (screen) => screen.requirements.filter((id) => phaseOf.get(id) === phase.number).join(", ") || "n/a";
  const out = [
    "## Screens",
    "",
    `${fresh} new, ${own.length - fresh} that grow. Each one follows its picture in \`design/screens/\`.`,
    "",
  ];
  out.push(
    table(
      ["Screen", "", "Delivers in this phase", "Requirements"],
      own.map((s) => [
        picture(s, "../../"),
        isNew(s, phase.number) ? "New" : "Grows",
        at(s, phase.number).delivers,
        inPhase(s),
      ]),
    ),
  );
  out.push("", "## Features", "", `${due.length} requirements.`);
  for (const [prefix, title] of groups) {
    const rows = due.filter((r) => r.id.startsWith(`${prefix}-`));
    if (rows.length)
      out.push(
        "",
        `### ${title}`,
        "",
        table(
          ["ID", "Requirement", "Priority", "Screens"],
          rows.map((r) => [
            r.id,
            r.text,
            priority[r.priority],
            own
              .filter((s) => s.requirements.includes(r.id))
              .map((s) => picture(s, "../../"))
              .join(", ") || "n/a",
          ]),
        ),
      );
  }
  return out.join("\n");
};
const link = (number) => `[${number}](phases/${file(phases.find((p) => p.number === number))})`;
const overview = () =>
  table(
    ["Phase", "Release", "New screens", "Screens that grow", "Requirements", "Progress"],
    phases.map((phase) => {
      const own = screens.filter((s) => at(s, phase.number));
      const fresh = own.filter((s) => isNew(s, phase.number)).length;
      return [
        `${phase.done ? "✅ " : ""}[${phase.number}. ${phase.title}](phases/${file(phase)})`,
        `v${phase.release}`,
        fresh,
        own.length - fresh,
        requirements.filter((r) => r.phase === phase.number).length,
        `[#${phase.issue}](${repository}/issues/${phase.issue})`,
      ];
    }),
  );
const matrix = () =>
  table(
    ["Screen", ...phases.map((p) => link(p.number))],
    screens.map((s) => [
      picture(s, "../"),
      ...phases.map((p) => (at(s, p.number) ? (isNew(s, p.number) ? "**New**" : "Grows") : "")),
    ]),
  );
const screenIndex = () =>
  areas
    .map(([id, title]) =>
      [
        `## ${title}`,
        "",
        table(
          ["Screen", "In the interface", "Phases", "Requirements"],
          screens
            .filter((s) => s.area === id)
            .map((s) => [
              `${picture(s, "../")}${s.dark ? ` ([dark](../design/screens/${s.id}-dark.webp))` : ""}`,
              s.titlePt,
              s.stages.map((stage) => link(stage.phase)).join(", "),
              s.requirements.join(", ") || "n/a",
            ]),
        ),
      ].join("\n"),
    )
    .join("\n\n");
const requirementTables = () =>
  groups
    .map(([prefix, title]) =>
      [
        `## ${title}`,
        "",
        table(
          ["ID", "Requirement", "Priority", "Phase", "Screens"],
          requirements
            .filter((r) => r.id.startsWith(`${prefix}-`))
            .map((r) => [
              r.id,
              r.text,
              priority[r.priority],
              link(r.phase),
              screens
                .filter((s) => s.requirements.includes(r.id))
                .map((s) => picture(s, "../"))
                .join(", ") || "n/a",
            ]),
        ),
      ].join("\n"),
    )
    .join("\n\n");

const fill = (path, content, name = "plan") => {
  const before = read(path);
  const [start, end] = [`<!-- ${name}:start -->`, `<!-- ${name}:end -->`];
  const [a, b] = [before.indexOf(start), before.indexOf(end)];
  if (a < 0 || b < a) return errors.push(`${path}: the ${name} markers are missing`);
  const after = `${before.slice(0, a + start.length)}\n${content}\n${before.slice(b)}`;
  if (after === before) return;
  if (check) errors.push(`${path} is stale: run node tools/plan.mjs`);
  else writeFileSync(join(root, path), after);
};
if (!errors.length) {
  for (const phase of phases) fill(`docs/phases/${file(phase)}`, phaseSection(phase));
  fill("docs/roadmap.md", overview());
  fill("docs/roadmap.md", matrix(), "matrix");
  fill("docs/screens.md", screenIndex());
  fill("docs/requirements.md", requirementTables());
}
if (errors.length) {
  console.error(errors.join("\n"));
  process.exit(1);
}
console.log(`plan: ${phases.length} phases, ${screens.length} screens, ${requirements.length} requirements`);
