import {
  Button,
  Checkbox,
  Chip,
  DataTable,
  Dialog,
  EmptyState,
  fill,
  PageHeader,
  Panel,
  Segmented,
  Select,
  TextArea,
  TextField,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useLanguage, useText } from "../lib/i18n/index.tsx";
import type { Category, Glossary, Office, Rule, Term } from "../lib/library.ts";
import { groupOf, groups, isDue, type Group } from "../lib/terms.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { languageCodes, useWords } from "../lib/words.ts";

const rules = ["translate", "keep", "prefer"] as const;
const newId = () => crypto.randomUUID();

export function Glossaries({ query }: { query: URLSearchParams }) {
  const text = useText();
  const t = text.glossaries;
  const words = useWords();
  const { library, run } = useDesk();
  const { value, problem } = useRead(
    async (library) => ({
      glossaries: await library.readGlossaries(),
      projects: (await library.read()).projects,
      ready: await library.readReadyGlossary(),
    }),
    "glossaries",
    "library",
  );
  const [chosen, setChosen] = useState<string | null>(query.get("glossary"));
  /** A word that came from the search, to become a term. */
  const word = query.get("term");
  const [term, setTerm] = useState<string | null>(word ? "new" : null);
  const [search, setSearch] = useState("");
  const [naming, setNaming] = useState<Glossary | null>(null);
  const [removing, setRemoving] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [off, setOff] = useState<ReadonlySet<Group>>(new Set());
  const [which, setWhich] = useState("all");
  if (!value) return <Reading problem={problem} />;

  const ready = !value.ready.there && (
    <div className="stack-tight">
      <Button
        icon="plus"
        onClick={async () => {
          const id = await run(() => library.addReadyGlossary(t.readyName));
          if (id) setChosen(id);
        }}
      >
        {t.ready}
      </Button>
      <p className="quiet text-small">
        {fill(t.readyBody, {
          count: words.number(value.ready.terms),
          date: words.date(Date.parse(`${value.ready.made}T12:00`)),
        })}
      </p>
    </div>
  );
  const create = () => setNaming({ id: newId(), name: "", projects: [], terms: [] });
  const dialog = naming && (
    <NameGlossary
      glossary={naming}
      projects={value.projects.filter((one) => one.shelf.shelf === "active")}
      onClose={() => setNaming(null)}
      onSave={async (next) => {
        await run(() => library.saveGlossary(next));
        setChosen(next.id);
        setNaming(null);
      }}
    />
  );
  if (!value.glossaries.length) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{text.nav.glossaries}</h1>
        <EmptyState
          title={t.empty}
          actions={
            <>
              <Button variant="primary" icon="plus" onClick={create}>
                {t.create}
              </Button>
              {ready}
            </>
          }
        >
          {t.description}
        </EmptyState>
        {dialog}
        <Ready />
      </div>
    );
  }
  const glossary = value.glossaries.find((one) => one.id === chosen) ?? value.glossaries[0];
  const kinds = (Object.keys(groups) as Group[]).filter((key) => glossary.terms.some((one) => groupOf(one) === key));
  const due = glossary.terms.filter((one) => isDue(one));
  const found = glossary.terms.filter(
    (one) =>
      !off.has(groupOf(one)) &&
      (which === "all" || isDue(one)) &&
      [one.text, ...Object.values(one.translations), ...one.wrong].some((word) =>
        word.toLowerCase().includes(search.trim().toLowerCase()),
      ),
  );
  const open = glossary.terms.find((one) => one.id === term) ?? (term === "new" ? undefined : found[0]);
  const saveTerm = (next: Term) =>
    run(async () => {
      const terms = glossary.terms.some((one) => one.id === next.id)
        ? glossary.terms.map((one) => (one.id === next.id ? next : one))
        : [...glossary.terms, next];
      await library.saveGlossary({ ...glossary, terms });
      setTerm(next.id);
    });
  return (
    <>
      <PageHeader
        title={text.nav.glossaries}
        description={t.description}
        actions={
          <>
            <Button
              icon="up"
              onClick={async () => {
                const count = await run(() => library.importTerms(glossary.id, t.import));
                setSaid(count ? words.count(count, t.imported) : null);
              }}
            >
              {t.import}
            </Button>
            <Button variant="primary" icon="plus" onClick={() => setTerm("new")}>
              {t.newTerm}
            </Button>
          </>
        }
      />
      <p role="status" className="quiet text-small">
        {said}
      </p>
      <div className="glossary-page">
        <nav className="places" aria-label={text.nav.glossaries}>
          {value.glossaries.map((one) => (
            <button
              key={one.id}
              type="button"
              className="place"
              aria-current={one.id === glossary.id || undefined}
              onClick={() => (setChosen(one.id), setTerm(null))}
            >
              <span>{one.name}</span>
              <small>{words.number(one.terms.length)}</small>
            </button>
          ))}
          <Button icon="plus" onClick={create}>
            {t.create}
          </Button>
          {ready}
          {kinds.length > 1 && (
            <div role="group" aria-label={t.categories} className="stack-tight">
              <strong className="quiet text-small">{t.categories}</strong>
              {kinds.map((key) => (
                <Checkbox
                  key={key}
                  label={t.groups[key]}
                  checked={!off.has(key)}
                  onChange={(on) => {
                    const next = new Set(off);
                    if (on) next.delete(key);
                    else next.add(key);
                    setOff(next);
                  }}
                />
              ))}
            </div>
          )}
        </nav>
        <div className="stack">
          <TextField
            label={fill(t.search, { count: words.number(glossary.terms.length) })}
            type="search"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
          {glossary.terms.some((one) => one.office) && (
            <div className="line">
              <Segmented
                label={t.which}
                value={which}
                onChange={setWhich}
                options={(["all", "check"] as const).map((value) => ({ value, label: t.whiches[value] }))}
              />
              {due.length > 0 && <Chip tone="warning">{words.count(due.length, t.due)}</Chip>}
            </div>
          )}
          <div className="table-box">
            <DataTable
              caption={glossary.name}
              minWidth={560}
              rows={found.slice(0, 500)}
              rowKey={(one) => one.id}
              selected={open?.id}
              onSelect={setTerm}
              empty={t.noTerms}
              columns={[
                {
                  id: "text",
                  label: t.term,
                  width: 30,
                  render: (one) => one.text,
                  sort: (a, b) => a.text.localeCompare(b.text),
                },
                {
                  id: "to",
                  label: t.becomes,
                  width: 30,
                  render: (one) =>
                    one.rule === "translate" ? words.inLanguage(one.translations) || one.text : one.text,
                },
                {
                  id: "category",
                  label: t.category,
                  width: 18,
                  render: (one) => (one.category ? text.categories[one.category] : ""),
                },
                {
                  id: "rule",
                  label: t.rule,
                  width: 22,
                  render: (one) => (isDue(one) ? <Chip tone="warning">{t.whiches.check}</Chip> : t.rules[one.rule]),
                },
              ]}
            />
          </div>
          <div className="cb-row">
            <Button onClick={() => setNaming(glossary)}>{t.settings}</Button>
            <Button variant="danger" icon="trash" onClick={() => setRemoving(true)}>
              {t.remove}
            </Button>
          </div>
          <p className="quiet text-small">
            {glossary.projects.length ? words.count(glossary.projects.length, t.inProjects) : t.everywhere}
          </p>
        </div>
        {(open || term === "new") && (
          <TermForm
            text={term === "new" ? (word ?? undefined) : undefined}
            key={open?.id ?? "new"}
            term={open}
            onSave={saveTerm}
            onRemove={
              open &&
              (() =>
                run(async () => {
                  const terms = glossary.terms.filter((one) => one.id !== open.id);
                  await library.saveGlossary({ ...glossary, terms });
                  setTerm(null);
                }))
            }
          />
        )}
      </div>
      {dialog}
      {removing && (
        <Dialog
          open
          onClose={() => setRemoving(false)}
          title={fill(t.removeTitle, { name: glossary.name })}
          actions={
            <>
              <Button onClick={() => setRemoving(false)}>{text.common.cancel}</Button>
              <Button
                variant="danger"
                onClick={async () => {
                  await run(() => library.removeGlossary(glossary.id));
                  setRemoving(false);
                  setChosen(null);
                }}
              >
                {t.remove}
              </Button>
            </>
          }
        >
          <p>{fill(t.removeBody, { terms: words.count(glossary.terms.length, text.counts.terms) })}</p>
        </Dialog>
      )}
      <Ready />
    </>
  );
}

function TermForm({
  term,
  text: first = "",
  onSave,
  onRemove,
}: {
  term?: Term;
  text?: string;
  onSave: (term: Term) => void;
  onRemove?: () => void;
}) {
  const text = useText();
  const t = text.glossaries;
  const words = useWords();
  const [word, setWord] = useState(term?.text ?? first);
  const [rule, setRule] = useState<Rule>(term?.rule ?? "translate");
  const [translations, setTranslations] = useState<Record<string, string>>(
    term?.translations ?? { "pt-BR": "", es: "" },
  );
  const [wrong, setWrong] = useState(term?.wrong.join(", ") ?? "");
  const [note, setNote] = useState(term?.note ?? "");
  const [category, setCategory] = useState<Category | "">(term?.category ?? "");
  const [office, setOffice] = useState<Office | null>(term?.office ?? null);
  const own = useLanguage();
  const rest = languageCodes.filter((code) => !(code in translations));
  const day = () => new Date().toLocaleDateString("sv");
  return (
    <div className="stack">
      <Panel title={term?.text ?? t.newTerm}>
        <TextField label={t.term} value={word} maxLength={300} onChange={(event) => setWord(event.target.value)} />
        <Select
          label={t.rule}
          hint={t.ruleHints[rule]}
          value={rule}
          onChange={(event) => setRule(event.target.value as Rule)}
          options={rules.map((value) => ({ value, label: t.rules[value] }))}
        />
        {rule === "translate" && (
          <>
            {Object.entries(translations).map(([code, value]) => (
              <TextField
                key={code}
                label={words.language(code)}
                lang={code}
                dir="auto"
                value={value}
                onChange={(event) => setTranslations({ ...translations, [code]: event.target.value })}
              />
            ))}
            <Select
              label={t.addLanguage}
              value=""
              onChange={(event) => event.target.value && setTranslations({ ...translations, [event.target.value]: "" })}
              options={[
                { value: "", label: text.translate.choose },
                ...rest.map((code) => ({ value: code, label: words.language(code) })),
              ]}
            />
          </>
        )}
        {rule === "prefer" && (
          <TextField
            label={t.wrong}
            hint={t.wrongHint}
            value={wrong}
            onChange={(event) => setWrong(event.target.value)}
          />
        )}
        <Select
          label={t.category}
          value={category}
          onChange={(event) => setCategory(event.target.value as Category | "")}
          options={[
            { value: "", label: t.noCategory },
            ...Object.values(groups)
              .flat()
              .map((value) => ({ value, label: text.categories[value] })),
          ]}
        />
        <TextArea label={t.note} rows={2} value={note} onChange={(event) => setNote(event.target.value)} />
        <div className="cb-row">
          <Button
            variant="primary"
            disabled={!word.trim()}
            onClick={() =>
              onSave({
                id: term?.id ?? newId(),
                text: word.trim(),
                rule,
                translations: Object.fromEntries(Object.entries(translations).filter(([, value]) => value.trim())),
                wrong: wrong
                  .split(",")
                  .map((one) => one.trim())
                  .filter(Boolean),
                note: note.trim(),
                category: category || null,
                office,
              })
            }
          >
            {text.common.save}
          </Button>
          {onRemove && (
            <Button variant="danger" onClick={onRemove}>
              {t.removeTerm}
            </Button>
          )}
        </div>
      </Panel>
      {office ? (
        <Panel title={fill(t.office, { name: word || t.newTerm })}>
          <TextField
            label={t.officeTitle}
            value={words.inLanguage(office.title)}
            maxLength={200}
            onChange={(event) => setOffice({ ...office, title: { ...office.title, [own]: event.target.value } })}
          />
          <div className="pair">
            <TextField
              label={t.since}
              type="date"
              value={office.since}
              onChange={(event) => setOffice({ ...office, since: event.target.value })}
            />
            <TextField
              label={t.checked}
              type="date"
              value={office.checked}
              onChange={(event) => setOffice({ ...office, checked: event.target.value })}
            />
          </div>
          <TextField
            label={t.source}
            value={office.source}
            maxLength={500}
            onChange={(event) => setOffice({ ...office, source: event.target.value })}
          />
          <Button onClick={() => setOffice({ ...office, checked: day() })}>{t.checkNow}</Button>
          <p className="quiet text-small">{t.officeHint}</p>
        </Panel>
      ) : (
        (category === "official" || category === "military" || category === "diplomacy" || category === "name") && (
          <Button icon="plus" onClick={() => setOffice({ title: {}, since: "", checked: day(), source: "" })}>
            {t.addOffice}
          </Button>
        )
      )}
    </div>
  );
}

function NameGlossary(props: {
  glossary: Glossary;
  projects: { id: string; name: string }[];
  onClose: () => void;
  onSave: (glossary: Glossary) => void;
}) {
  const { glossary, projects, onClose, onSave } = props;
  const text = useText();
  const t = text.glossaries;
  const [name, setName] = useState(glossary.name);
  const [all, setAll] = useState(!glossary.projects.length);
  const [picked, setPicked] = useState(glossary.projects);
  return (
    <Dialog
      open
      onClose={onClose}
      title={glossary.name || t.create}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button
            variant="primary"
            disabled={!name.trim() || (!all && !picked.length)}
            onClick={() => onSave({ ...glossary, name: name.trim(), projects: all ? [] : picked })}
          >
            {text.common.save}
          </Button>
        </>
      }
    >
      <TextField
        label={text.common.name}
        value={name}
        maxLength={200}
        onChange={(event) => setName(event.target.value)}
      />
      <Checkbox label={t.everywhere} checked={all} onChange={setAll} />
      {!all && (
        <div className="languages" role="group" aria-label={text.nav.projects}>
          {projects.map((one) => (
            <Checkbox
              key={one.id}
              label={one.name}
              checked={picked.includes(one.id)}
              onChange={(on) => setPicked(on ? [...picked, one.id] : picked.filter((id) => id !== one.id))}
            />
          ))}
        </div>
      )}
    </Dialog>
  );
}
