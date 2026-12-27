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
  Select,
  TextArea,
  TextField,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Glossary, Rule, Term } from "../lib/library.ts";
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
    async (library) => ({ glossaries: await library.readGlossaries(), projects: (await library.read()).projects }),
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
  if (!value) return <Reading problem={problem} />;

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
            <Button variant="primary" icon="plus" onClick={create}>
              {t.create}
            </Button>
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
  const found = glossary.terms.filter((one) =>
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
        </nav>
        <div className="stack">
          <TextField
            label={fill(t.search, { count: words.number(glossary.terms.length) })}
            type="search"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
          <div className="table-box">
            <DataTable
              caption={glossary.name}
              minWidth={460}
              rows={found.slice(0, 500)}
              rowKey={(one) => one.id}
              selected={open?.id}
              onSelect={setTerm}
              empty={t.noTerms}
              columns={[
                {
                  id: "text",
                  label: t.term,
                  width: 34,
                  render: (one) => one.text,
                  sort: (a, b) => a.text.localeCompare(b.text),
                },
                {
                  id: "to",
                  label: t.becomes,
                  width: 40,
                  render: (one) =>
                    one.rule === "translate"
                      ? Object.entries(one.translations)
                          .map(([code, word]) => `${code}: ${word}`)
                          .join("; ")
                      : one.text,
                },
                { id: "rule", label: t.rule, width: 26, render: (one) => <Chip>{t.rules[one.rule]}</Chip> },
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
  const rest = languageCodes.filter((code) => !(code in translations));
  return (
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
