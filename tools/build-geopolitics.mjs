// Makes the ready glossary of countries, capitals, organisations, parties and offices from Wikidata, whose data is CC0.
// Usage: node tools/build-geopolitics.mjs [folder to keep the answers in]
// It runs by hand, and what it writes is read before it is committed: anyone can edit Wikidata.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

// "mul" is the name that Wikidata keeps once for every language.
const languages = ["mul", "en", "pt", "pt-br", "es", "fr", "de", "it", "ru", "uk", "ar", "zh"];
const keep = process.argv[2];
if (keep) mkdirSync(keep, { recursive: true });

async function ask(name, query, tries = 4) {
  const file = keep && join(keep, `${name}.json`);
  if (file && existsSync(file)) return JSON.parse(readFileSync(file, "utf8"));
  const answer = await fetch("https://query.wikidata.org/sparql?format=json", {
    method: "POST",
    headers: {
      "User-Agent": "glossary-builder/1.0 (open source tool)",
      Accept: "application/sparql-results+json",
      "Content-Type": "application/sparql-query",
    },
    body: query,
    signal: AbortSignal.timeout(90_000),
  });
  if (answer.status >= 500 && tries > 1) {
    await new Promise((done) => setTimeout(done, 6_000));
    return ask(name, query, tries - 1);
  }
  if (!answer.ok) throw new Error(`${name}: ${answer.status} ${(await answer.text()).slice(0, 300)}`);
  const rows = (await answer.json()).results.bindings.map((row) =>
    Object.fromEntries(
      Object.entries(row).map(([key, value]) => [
        key,
        value.value.replace(/^http:\/\/www\.wikidata\.org\/entity\//, ""),
      ]),
    ),
  );
  if (file) writeFileSync(file, JSON.stringify(rows));
  return rows;
}
const labels = async (name, ids) => {
  const out = {};
  const all = [...new Set(ids)];
  for (let at = 0; at < all.length; at += 150) {
    const rows = await ask(
      `${name}-labels-${at}`,
      `SELECT ?item ?lang ?label WHERE { VALUES ?item { ${all
        .slice(at, at + 150)
        .map((id) => `wd:${id}`)
        .join(
          " ",
        )} } ?item rdfs:label ?label. BIND(LANG(?label) AS ?lang) FILTER(?lang IN (${languages.map((one) => `"${one}"`).join(",")})) }`,
    );
    for (const { item, lang, label } of rows) (out[item] ??= {})[lang] = label;
  }
  return out;
};

const states = await ask(
  "states",
  `SELECT DISTINCT ?item ?capital WHERE { ?item wdt:P31 wd:Q3624078. FILTER NOT EXISTS { ?item wdt:P576 [] } OPTIONAL { ?item wdt:P36 ?capital } }`,
);
const all = [...new Set(states.map((one) => `wd:${one.item}`))].join(" ");
const leaders = [];
for (const [kind, holds, office] of [
  ["state", "P35", "P1906"],
  ["government", "P6", "P1313"],
]) {
  const rows = await ask(
    `leaders-${kind}`,
    `SELECT DISTINCT ?state ?person ?office ?since WHERE { VALUES ?state { ${all} } ?state p:${holds} ?said. ?said ps:${holds} ?person; pq:P580 ?since.
     FILTER NOT EXISTS { ?said pq:P582 [] } FILTER NOT EXISTS { ?said wikibase:rank wikibase:DeprecatedRank }
     OPTIONAL { ?state wdt:${office} ?office } }`,
  );
  leaders.push(...rows.map((row) => ({ ...row, kind })));
}
const countries = "Q155 Q30 Q145 Q142 Q183 Q29 Q45 Q414 Q38 Q159 Q212 Q148 Q668 Q96 Q298 Q739 Q43 Q801 Q55 Q258";
const parties = await ask(
  "parties",
  `SELECT DISTINCT ?item ?country ?links WHERE { VALUES ?country { ${countries
    .split(" ")
    .map((id) => `wd:${id}`)
    .join(" ")} } ?item wdt:P31/wdt:P279* wd:Q7278; wdt:P17 ?country; wikibase:sitelinks ?links.
     FILTER(?links >= 40) FILTER NOT EXISTS { ?item wdt:P576 [] } }`,
);
// Chosen by hand: the class of Wikidata has football and chess too.
const organisations =
  `Q458 Q1065 Q7178 Q7184 Q7779 Q7795 Q7159 Q7164 Q7172 Q7809 Q7801 Q7804 Q4230 Q4264 Q7817 Q7768 Q41550 Q4951 Q41984 Q49330 Q83201 Q7825 Q122880 Q123759 Q8475
Q54129 Q8908 Q133207 Q132551 Q47488 Q134102 Q13116 Q47543 Q145700 Q19771 Q166546 Q174240 Q81299 Q182000 Q1764511 Q4173083 Q243630 Q187052 Q170418 Q188822 Q170424 Q170481 Q5987345
Q244323 Q171183 Q192247 Q193272 Q318693 Q205650 Q205995 Q485207 Q656812 Q842490 Q217172 Q253414 Q40970`
    .split(/\s+/)
    // Unesco and BRICS are said as acronyms.
    .filter((item) => item !== "Q7809" && item !== "Q243630")
    .map((item) => ({ item }));
const notParties = new Set(["Q156019", "Q844787", "Q912158", "Q12164074", "Q19683", "Q308714", "Q13129", "Q663535"]);
const names = {
  states: await labels(
    "states",
    states.flatMap((one) => [one.item, one.capital].filter(Boolean)),
  ),
  leaders: await labels(
    "leaders",
    leaders.flatMap((one) => [one.person, one.office].filter(Boolean)),
  ),
  parties: await labels(
    "parties",
    parties.map((one) => one.item),
  ),
  organisations: await labels(
    "organisations",
    organisations.map((one) => one.item),
  ),
};

// Where the page in Portuguese has an old name, or the one of Portugal.
const brazil = {
  Q836: "Mianmar",
  Q965: "Burkina Faso",
  Q148: "China",
  Q219060: "Palestina",
  Q756617: "Dinamarca",
  Q29999: "Países Baixos",
  Q217096: "Naruhito",
  Q114341246: "Ibrahim Traoré",
  Q1951896: "Mohammed bin Zayed Al Nahyan",
  Q1580316: "António José Seguro",
  Q307871: "Abdel Fattah al-Sisi",
  Q47817: "Movimento 5 Estrelas",
  Q1861: "Bangcoc",

  Q3874799: "Volodymyr Zelensky",
  Q205150: "Reagrupamento Nacional",
  Q47543: "Organização para a Cooperação Islâmica",
  Q234277: "Partido Comunista da Índia (Marxista)",
  Q7801: "Corte Internacional de Justiça",
  Q47488: "Tribunal Penal Internacional",
  Q193272: "Comunidade Econômica dos Estados da África Ocidental",
  Q122880: "Corte Europeia de Direitos Humanos",
  Q1757843: "Irmãos da Itália",
  Q49764: "A Esquerda",
  Q6721203: "Alternativa para a Alemanha",
  Q10230: "Partido Bharatiya Janata",
  Q725173: "Partido da Igualdade e Democracia dos Povos",
  Q45376: "Batkivshchyna",
  Q47750: "Liga",
  Q187009: "Likud",
  Q4264: "Mercosul",
  Q485207: "Organização para a Cooperação de Xangai",
  Q83201: "Movimento dos Países Não Alinhados",
  Q849158: "Partido Verde dos Estados Unidos",
  Q49330: "Médicos Sem Fronteiras",
};
const today = new Date().toISOString().slice(0, 10);
const clean = (text) => text?.replace(/\s*\(.*\)$/, "").trim();
function term(id, all, category, more = {}) {
  const one = all[id];
  const text = clean(one?.en ?? one?.mul);
  if (!text || /^Q\d+$/.test(text)) return null;
  const translations = {};
  const put = (code, value) => value && (translations[code] = clean(value));
  put("pt-BR", brazil[id] ?? one["pt-br"] ?? one.pt ?? one.mul ?? one.en);
  if (one.pt && clean(one.pt) !== translations["pt-BR"]) put("pt-PT", one.pt);
  for (const code of ["es", "fr", "de", "it", "ru", "uk", "ar", "zh"])
    put(code, one[code] ?? (/ru|uk|ar|zh/.test(code) ? undefined : one.mul));
  return { text, category, rule: "translate", translations, ...more };
}
// As people say them.
const short = {
  Q148: "China",
  Q756617: "Denmark",
  Q29999: "Netherlands",
  Q27: "Ireland",
  Q778: "Bahamas",
  Q1005: "Gambia",
};
for (const [id, name] of Object.entries(short)) names.states[id].en = name;
const out = [];
const seen = new Set();
const add = (one) => {
  const key = one && `${one.text}|${one.category}`;
  if (!one || seen.has(key)) return;
  seen.add(key);
  out.push(one);
};
for (const { item } of states) add(term(item, names.states, "place"));
for (const { capital } of states) if (capital) add(term(capital, names.states, "place"));

// The newest of each office. An older one that is still open in the data was only not closed.
const newest = new Map();
for (const one of leaders) {
  const key = `${one.state} ${one.kind}`;
  if (!newest.has(key) || newest.get(key) < one.since) newest.set(key, one.since);
}
const people = new Map();
const officeOf = (one) => names.leaders[one.office ?? ""]?.en ?? "";
const odd = /co-prince|governor-general/i;
for (const one of leaders) {
  if (
    one.since !== newest.get(`${one.state} ${one.kind}`) ||
    !/^\d{4}-/.test(one.since) ||
    !one.office ||
    odd.test(officeOf(one))
  )
    continue;
  const newer = leaders.some(
    (other) => other.office === one.office && other.person !== one.person && other.since > one.since,
  );
  const known = people.get(one.person);
  if (!newer && (!known || known.since > one.since)) people.set(one.person, one);
}
for (const [person, one] of people) {
  const offices = names.leaders[one.office];
  const title = {};
  for (const code of ["en", "es", "fr"]) if (offices?.[code]) title[code] = offices[code];
  const pt = offices?.["pt-br"] ?? offices?.pt;
  if (pt) title["pt-BR"] = pt;
  const made = term(person, names.leaders, "official", {
    office: {
      title,
      since: one.since.slice(0, 10),
      checked: today,
      source: `https://www.wikidata.org/wiki/${one.state}`,
    },
  });
  add(made);
}
// Who says the acronym hears the acronym back, and who says the whole name hears the whole name.
const whole = { Q7184: "North Atlantic Treaty Organization", Q7768: "Association of Southeast Asian Nations" };
for (const [id, name] of Object.entries(whole)) names.organisations[id].en = name;
for (const { item } of organisations) add(term(item, names.organisations, "organisation"));
for (const { item } of parties) if (!notParties.has(item)) add(term(item, names.parties, "party"));

const [head, ...rows] = readFileSync(new URL("geopolitics-terms.tsv", import.meta.url), "utf8")
  .trim()
  .split("\n")
  .map((line) => line.split("\t"));
for (const row of rows) {
  if (row.length !== head.length) throw new Error(`a line of the terms has ${row.length} columns: ${row.join(" ")}`);
  const [category, text, ...rest] = row;
  add({
    text,
    category,
    rule: "translate",
    translations: Object.fromEntries(rest.map((value, at) => [head[at + 2], value])),
  });
}
// In a fixed order, so the next time shows only what changed.
out.sort((a, b) => a.category.localeCompare(b.category) || a.text.localeCompare(b.text, "en"));
const file = new URL("../crates/cuebrook-library/data/geopolitics.json", import.meta.url);
writeFileSync(
  file,
  `{"made":"${today}","source":"Wikidata, CC0, and terms of this project","terms":[\n${out.map((one) => JSON.stringify(one)).join(",\n")}\n]}\n`,
);
console.log(
  `${out.length} terms`,
  Object.entries(Object.groupBy(out, (one) => one.category))
    .map(([name, list]) => `${name} ${list.length}`)
    .join(", "),
);
