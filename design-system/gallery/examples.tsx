import { useState, type CSSProperties, type FC, type ReactNode } from "react";
import * as U from "../src";
import { at, captions, cues, peaks, segments } from "./data";
import { Editor, Frame, nav } from "./screens";

export interface Example {
  name: string;
  group: string;
  summary: string;
  rules: string[];
  code: string;
  height: number;
  Demo: FC;
}
const Stack = ({ children, w }: { children: ReactNode; w?: number }) => (
  <div style={{ display: "grid", gap: 14, maxWidth: w }}>{children}</div>
);
const Row = ({ children }: { children: ReactNode }) => <div className="cb-row">{children}</div>;
function useV<T>(v: T) {
  return useState(v);
}
const e = (
  name: string,
  group: string,
  height: number,
  summary: string,
  rules: string[],
  code: string,
  Demo: FC,
): Example => ({ name, group, height, summary, rules, code, Demo });

export const examples: Example[] = [
  e(
    "Logo",
    "Base",
    90,
    "The quote marks with the name.",
    [
      "First mark in the colour of the text, second in `brand-signal`.",
      'On `brand-signal`, use `on="signal"`.',
      "The name is left out only in the collapsed menu, the icon of the system and empty screens.",
    ],
    "<Logo />\n<Logo size={64} wordmark={false} />",
    () => (
      <Row>
        <U.Logo size={48} />
        <span style={{ background: "var(--brand-signal)", padding: 16, display: "inline-block" }}>
          <U.Logo size={40} on="signal" />
        </span>
        <U.Logo size={48} wordmark={false} />
      </Row>
    ),
  ),
  e(
    "Icon",
    "Base",
    150,
    "Line drawings on a grid of 24.",
    [
      "Use it beside text. Alone, only inside `IconButton`.",
      "Sizes: 13 in a chip, 16 in a button, 17 or 18 in a menu, 22 to 28 in a notice.",
      "No emoji and no other library. Is one missing? Add it to `icons.ts`.",
    ],
    '<Icon name="captions" />',
    () => (
      <Row>
        {(Object.keys(U.icons) as U.IconName[]).map((n) => (
          <span key={n} title={n}>
            <U.Icon name={n} size={22} />
          </span>
        ))}
      </Row>
    ),
  ),
  e(
    "Button",
    "Base",
    110,
    "Starts an action or leads to another screen.",
    [
      "One `primary` per screen: the next step.",
      "`strong` is the main action of a panel. `danger` deletes or cancels.",
      'The text says what happens: "Transcribe 3 files", never "OK".',
      "The amount goes in the text when there is one.",
      "`busy` while the action runs: same place, same words, and no second start.",
    ],
    '<Button variant="primary" icon="plus">Nova transcrição</Button>',
    () => (
      <Stack>
        <Row>
          <U.Button variant="primary" icon="plus">
            Nova transcrição
          </U.Button>
          <U.Button variant="strong">Aplicar</U.Button>
          <U.Button icon="cut">Dividir</U.Button>
          <U.Button variant="quiet">Usar</U.Button>
          <U.Button variant="danger" icon="trash">
            Remover
          </U.Button>
        </Row>
        <Row>
          <U.Button variant="primary" disabled>
            Transcrever
          </U.Button>
          <U.Button disabled>Unir</U.Button>
          <U.Button variant="strong" busy>
            Gravando
          </U.Button>
        </Row>
      </Stack>
    ),
  ),
  e(
    "IconButton",
    "Base",
    70,
    "A button with only an icon, for repeated actions.",
    [
      "`label` is required: it is the tooltip and what is read aloud.",
      "Only for what people use all the time: play, undo, next.",
      "`count` says what is waiting, like tasks and notifications.",
    ],
    '<IconButton icon="undo" label="Desfazer" />',
    () => (
      <Row>
        <U.IconButton icon="undo" label="Desfazer" />
        <U.IconButton icon="play" label="Reproduzir" filled />
        <U.IconButton icon="list" label="Tarefas" count={3} />
        <U.IconButton icon="redo" label="Refazer" disabled />
      </Row>
    ),
  ),
  e(
    "Chip",
    "Base",
    70,
    "A short state or tag.",
    [
      "Three words at most.",
      "The colour goes with the text and never replaces it.",
      "It is not a button. To choose, use `Segmented`.",
    ],
    '<Chip tone="positive">Instalado</Chip>',
    () => {
      const [on, set] = useV(true);
      return (
        <Row>
          <U.Chip>MP4</U.Chip>
          <U.Chip tone="positive">Instalado</U.Chip>
          <U.Chip tone="warning">Não comercial</U.Chip>
          <U.Chip tone="negative">Corrompido</U.Chip>
          <U.Chip tone="info">Traduzindo</U.Chip>
          {on ? (
            <U.Chip onRemove={() => set(false)}>ambiente</U.Chip>
          ) : (
            <U.Button variant="quiet" onClick={() => set(true)}>
              Mostrar etiqueta
            </U.Button>
          )}
        </Row>
      );
    },
  ),
  e(
    "Kbd",
    "Base",
    60,
    "The keys of a shortcut.",
    ["One key per item.", "⌘ and ⇧ on macOS", " Ctrl and Shift on Windows and Linux."],
    "<Kbd keys={['⌘', 'Enter']} />",
    () => (
      <Row>
        <U.Kbd keys={["⌘", "Enter"]} />
        <U.Kbd keys={["Ctrl", "Espaço"]} />
      </Row>
    ),
  ),
  e(
    "CodeBlock",
    "Base",
    150,
    "What is typed in a terminal, or what a program answers.",
    ["The same in both themes.", "A long line breaks.", "A button to copy goes below, never over the text."],
    '<CodeBlock label="Example">{"cuebrook transcribe interview.mp4"}</CodeBlock>',
    () => (
      <U.CodeBlock label="Exemplo">
        {"cuebrook transcribe entrevista.mp4 \\\n  --speakers auto --translate pt-BR,es --export srt,docx"}
      </U.CodeBlock>
    ),
  ),
  e(
    "Progress",
    "Base",
    190,
    "How far a task has gone.",
    [
      "Show the time left when it is known.",
      "With no estimate, leave `value` out.",
      "`warning` for a task that stopped or a limit that is close.",
    ],
    '<Progress label="Entrevista 04" value={64} hint="Restam 9 min" />',
    () => (
      <Stack w={460}>
        <U.Progress label="Gravador de mão 0012" value={64} hint="Whisper large-v3, restam 9 min" />
        <U.Progress label="Preparando áudio" detail="Etapa 1 de 7" />
        <U.Progress label="DeepL" value={92} detail="US$ 4,60 de US$ 5,00" tone="warning" size="sm" />
      </Stack>
    ),
  ),
  e(
    "PrivacyBadge",
    "Base",
    60,
    "Says whether something is leaving the computer.",
    ["Always visible in the top bar.", "When something is sent, it names the service."],
    '<PrivacyBadge />\n<PrivacyBadge external="OpenAI" />',
    () => (
      <Row>
        <U.PrivacyBadge />
        <U.PrivacyBadge external="OpenAI" />
      </Row>
    ),
  ),

  e(
    "TextField",
    "Controls",
    200,
    "A field of one line.",
    [
      "The label stays above and always visible.",
      "The error says how to solve it, in the place of the hint.",
      'Keys and passwords use `type="password"`.',
    ],
    '<TextField label="Nome" defaultValue="Documentário do rio" />',
    () => (
      <Stack w={420}>
        <U.TextField
          label="Nome dos arquivos"
          defaultValue="{projeto}_{midia}_{idioma}"
          hint="Exemplo: Rio_Entrevista04_pt-BR.srt"
        />
        <U.TextField label="Fim" defaultValue="00:14:30,100" error="O fim precisa vir depois de 00:14:32,480." />
      </Stack>
    ),
  ),
  e(
    "TextArea",
    "Controls",
    130,
    "A field of several lines.",
    ["Subtitle text, vocabulary and notes."],
    '<TextArea label="Texto" />',
    () => (
      <Stack w={420}>
        <U.TextArea label="Texto da legenda" defaultValue={"O rio não espera\na cidade decidir."} />
      </Stack>
    ),
  ),
  e(
    "Select",
    "Controls",
    90,
    "A choice in a list.",
    ["For five options or more, or when space is short.", "In filters of a bar, hide the label with `hideLabel`."],
    '<Select label="Falante" options={["Marina", "Tomás"]} />',
    () => (
      <Row>
        <U.Select label="Idioma falado" options={["Detectar automaticamente", "Inglês", "Português"]} />
        <U.Select label="Falante" options={["Tomás Reis", "Marina Duarte"]} />
      </Row>
    ),
  ),
  e(
    "Slider",
    "Controls",
    80,
    "A continuous setting with its value in sight.",
    ["The value shows its unit.", "If people need the exact number, use `TextField`."],
    '<Slider label="Ganho" value={2} onChange={setGain} format={(v) => `${v} dB`} />',
    () => {
      const [v, set] = useV(17);
      return (
        <Stack w={320}>
          <U.Slider label="Caracteres por segundo" value={v} min={10} max={25} onChange={set} />
        </Stack>
      );
    },
  ),
  e(
    "Equalizer",
    "Controls",
    150,
    "One upright slider for each band of the sound.",
    ["Each band goes 12 dB up and down.", "With the keyboard, each one is a slider with its name in full."],
    '<Equalizer label="Equalizador" bands={bands} values={values} onChange={setValues} />',
    () => {
      const [v, set] = useV([-6, 0, 1, 1.5, 4, 3, -1]);
      const names = ["60", "200", "500", "1k", "3k", "8k", "14k"];
      const bands = names.map((label) => ({ id: label, label, name: `${label.replace("k", "000")} Hz` }));
      return (
        <Stack w={320}>
          <U.Equalizer label="Equalizador" bands={bands} values={v} onChange={set} format={(one) => `${one} dB`} />
        </Stack>
      );
    },
  ),
  e(
    "Toggle",
    "Controls",
    130,
    "Turns something on or off at once.",
    ["It takes effect as it changes, with no save button.", "Inside a form that will be sent, use `Checkbox`."],
    '<Toggle label="Modo offline estrito" checked={on} onChange={setOn} />',
    () => {
      const [a, A] = useV(true),
        [b, B] = useV(false);
      return (
        <Stack w={460}>
          <U.Toggle
            label="Usar a CPU se a GPU falhar"
            checked={a}
            onChange={A}
            hint="O Cuebrook avisa quando fizer a troca"
          />
          <U.Toggle label="Modo offline estrito" checked={b} onChange={B} hint="Bloqueia toda conexão de rede" />
        </Stack>
      );
    },
  ),
  e(
    "Checkbox",
    "Controls",
    100,
    "Marks items of a list or of a form.",
    ["Write what happens when it is on.", "Avoid negatives in the text."],
    '<Checkbox label="Gerar legendas" checked={on} onChange={setOn} />',
    () => {
      const [a, A] = useV(true),
        [b, B] = useV(false);
      return (
        <Stack w={420}>
          <U.Checkbox
            label="Só transcrever onde há fala"
            checked={a}
            onChange={A}
            hint="Evita texto inventado em silêncio e música"
          />
          <U.Checkbox label="Exportar SRT e TXT" checked={b} onChange={B} />
        </Stack>
      );
    },
  ),
  e(
    "RadioCards",
    "Controls",
    180,
    "One choice, when each option needs an explanation.",
    [
      "Two to four options.",
      "The recommended one comes first and is already chosen.",
      "The explanation gives the cost: size, time or licence.",
    ],
    '<RadioCards label="Modelo" columns={2} options={models} value={v} onChange={setV} />',
    () => {
      const [v, set] = useV("a");
      return (
        <U.RadioCards
          label="Motor de transcrição"
          columns={2}
          value={v}
          onChange={set}
          options={[
            { value: "a", label: "Whisper large-v3", hint: "Mais preciso. 2,9 GB, cerca de 38 min." },
            { value: "b", label: "Whisper large-v3-turbo", hint: "Equilibrado. 1,6 GB, cerca de 14 min." },
            { value: "c", label: "Distil-Whisper", hint: "Rápido, só inglês. 1,5 GB." },
            { value: "d", label: "Whisper large-v3 em CUDA", hint: "Precisa de uma GPU NVIDIA.", disabled: true },
          ]}
        />
      );
    },
  ),
  e(
    "Segmented",
    "Controls",
    80,
    "Switches between a few short options.",
    ["Two to five options of up to three words.", "It changes a view or a mode. To change screens, use `StepTabs`."],
    "<Segmented label=\"Estado\" options={['Pendente', 'Revisado']} value={v} onChange={setV} />",
    () => {
      const [v, set] = useV("Revisado");
      return (
        <U.Segmented label="Estado" showLabel options={["Pendente", "Revisado", "Aprovado"]} value={v} onChange={set} />
      );
    },
  ),
  e(
    "Swatches",
    "Controls",
    80,
    "Choice of the colour of a subtitle.",
    ["Each colour has a name that is read aloud.", "Not for the colours of the interface: those come from the theme."],
    '<Swatches label="Cor do texto" colors={colors} value={v} onChange={setV} />',
    () => {
      const [v, set] = useV("#F2452D");
      return (
        <U.Swatches
          label="Cor do destaque"
          value={v}
          onChange={set}
          colors={[
            { value: "#F2452D", name: "Vermelho" },
            { value: "#FFE14D", name: "Amarelo" },
            { value: "#7FE0B0", name: "Verde" },
            { value: "#8CC4FF", name: "Azul" },
          ]}
        />
      );
    },
  ),

  e(
    "AppShell",
    "Structure",
    440,
    "The frame of every screen of the app.",
    [
      "Open menu on general screens, collapsed inside a project.",
      "The top bar always shows the state of privacy.",
      "The timeline goes in `footer`, fixed to the foot.",
      "In windows under 1000 px the menu collapses by itself.",
    ],
    '<AppShell nav={nav} active="modelos" status={status}>…</AppShell>',
    () => (
      <div
        style={
          {
            border: "1px solid var(--line)",
            height: 430,
            overflow: "hidden",
            "--shell-height": "428px",
          } as CSSProperties
        }
      >
        <U.AppShell
          nav={nav}
          active="modelos"
          location="Modelos"
          tools={
            <>
              <U.IconButton icon="list" label="Tarefas" count={3} />
              <U.IconButton icon="bell" label="Notificações" />
            </>
          }
          status={["Metal, Apple M3 Pro", "Disco livre 212 GB", "Salvo há 4 segundos"]}
        >
          <U.PageHeader
            title="Modelos"
            description="9 instalados, 14,6 GB"
            actions={
              <U.Button variant="primary" icon="search">
                Buscar no Hugging Face
              </U.Button>
            }
          />
        </U.AppShell>
      </div>
    ),
  ),
  e(
    "StepTabs",
    "Structure",
    60,
    "The steps of a project, in the order of the work.",
    [
      "The order is fixed: Media, Audio, Transcript, Speakers, Translation, Subtitles, Video, Dubbing, Analysis, Export.",
      "The choice of the open file stays on the right.",
    ],
    '<StepTabs label="Etapas do projeto" tabs={steps} active="transcricao" />',
    () => {
      const [v, set] = useV("Transcrição");
      return (
        <U.StepTabs
          label="Etapas do projeto"
          active={v}
          onChange={set}
          tabs={["Mídia", "Áudio", "Transcrição", "Falantes", "Tradução", "Legendas", "Exportar"].map((x) => ({
            id: x,
            label: x,
          }))}
        />
      );
    },
  ),
  e(
    "PageHeader",
    "Structure",
    80,
    "Title of the screen with its actions.",
    [
      "One per screen. Editors have none, because the tab already says where the person is.",
      "The main action is the last one on the right.",
    ],
    '<PageHeader title="Falantes" actions={…} />',
    () => (
      <U.PageHeader
        title="Falantes"
        description="4 pessoas encontradas em Entrevista 04"
        actions={
          <>
            <U.Button icon="join">Juntar falantes</U.Button>
            <U.Button variant="primary" icon="spark">
              Identificar de novo
            </U.Button>
          </>
        }
      />
    ),
  ),
  e(
    "Panel",
    "Structure",
    190,
    "Groups one subject of the screen.",
    [
      "`surface` with a thin line, no shadow.",
      "Never a panel inside a panel. Part them with a title or a line.",
      "`urgent` only when the person must decide something.",
    ],
    '<Panel title="O original mudou" urgent>…</Panel>',
    () => (
      <Stack w={400}>
        <U.Panel title="O original mudou" urgent actions={<U.Button variant="quiet">Ouvir</U.Button>}>
          <p>
            Ninguém queria assinar embaixo. A <strong>comporta</strong> foi aberta duas vezes.
          </p>
          <Row>
            <U.Button>Manter atual</U.Button>
            <U.Button variant="strong">Aceitar</U.Button>
          </Row>
        </U.Panel>
      </Stack>
    ),
  ),
  e(
    "KeyValues",
    "Structure",
    120,
    "Pairs of name and value.",
    ["For summaries of up to six lines. For more, use `DataTable`."],
    '<KeyValues items={[{ label: "Custo", value: "Nenhum" }]} />',
    () => (
      <Stack w={340}>
        <U.KeyValues
          items={[
            { label: "Duração", value: "3 h 25 min" },
            { label: "Tempo estimado", value: "38 min" },
            { label: "Custo", value: "Nenhum" },
          ]}
        />
      </Stack>
    ),
  ),
  e(
    "DataTable",
    "Structure",
    260,
    "A list of records to compare and choose.",
    [
      "The first column names the row.",
      'Numbers align to the end (`align="end"`).',
      "Speech uses `SegmentRow` and subtitles use `CueRow`, not a table.",
    ],
    '<DataTable caption="Modelos" columns={columns} rows={models} rowKey={(m) => m.id} />',
    () => {
      const [k, set] = useV("Whisper large-v3");
      const rows = [
        { n: "Whisper large-v3", s: 2.9, l: "MIT", c: false },
        { n: "MADLAD-400 3B", s: 3.1, l: "Apache 2.0", c: false },
        { n: "NLLB-200 600M", s: 2.4, l: "Não comercial", c: true },
      ];
      return (
        <U.DataTable
          caption="Modelos instalados"
          rows={rows}
          rowKey={(r) => r.n}
          selected={k}
          onSelect={set}
          columns={[
            { id: "n", label: "Modelo", width: 50, render: (r) => r.n, sort: (a, b) => a.n.localeCompare(b.n) },
            {
              id: "s",
              label: "Tamanho",
              width: 20,
              align: "end",
              render: (r) => `${String(r.s).replace(".", ",")} GB`,
              sort: (a, b) => a.s - b.s,
            },
            {
              id: "l",
              label: "Licença",
              width: 30,
              render: (r) => <U.Chip tone={r.c ? "warning" : "positive"}>{r.l}</U.Chip>,
            },
          ]}
        />
      );
    },
  ),
  e(
    "SplitPane",
    "Structure",
    160,
    "Two panels with a movable divider.",
    ["Arrow keys change the width", " a double click restores it.", "Keep the width of each project with `onResize`."],
    '<SplitPane sideLabel="Detalhes" side={…}>…</SplitPane>',
    () => (
      <U.SplitPane
        sideLabel="Detalhes do trecho"
        defaultSize={280}
        side={
          <U.Panel title="Trecho 212">
            <p>Tomás Reis</p>
          </U.Panel>
        }
      >
        <U.Panel title="Transcrição">
          <p>The river does not wait for the city to decide.</p>
        </U.Panel>
      </U.SplitPane>
    ),
  ),

  e(
    "Dialog",
    "Feedback",
    70,
    "Asks for a decision before going on.",
    [
      "Only for decisions. News go in `Toast`, and the state of the screen in `Notice`.",
      "The title says what happened or asks the question.",
      "Before sending anything out, it shows what goes, what stays and the cost.",
      "Esc closes it and changes nothing.",
    ],
    '<Dialog open={open} onClose={close} title="Enviar para a OpenAI?" actions={…}>…</Dialog>',
    () => {
      const [o, set] = useV(false);
      return (
        <>
          <U.Button onClick={() => set(true)}>Abrir exemplo</U.Button>
          <U.Dialog
            open={o}
            onClose={() => set(false)}
            title="Enviar para a OpenAI?"
            actions={
              <>
                <U.Button onClick={() => set(false)}>Fazer neste computador</U.Button>
                <U.Button variant="primary" onClick={() => set(false)}>
                  Enviar
                </U.Button>
              </>
            }
          >
            <p>Esta tarefa usa um serviço externo.</p>
            <U.KeyValues
              items={[
                { label: "Será enviado", value: "Texto de 41 trechos, 18 KB" },
                { label: "Fica aqui", value: "Áudio, vídeo, nomes" },
                { label: "Custo estimado", value: "US$ 0,02" },
              ]}
            />
          </U.Dialog>
        </>
      );
    },
  ),
  e(
    "Notice",
    "Feedback",
    190,
    "A notice that belongs to the screen.",
    ["Say what happened, what is saved and the way out.", "`negative` interrupts screen readers. Only for failures."],
    '<Notice tone="warning" title="A transcrição parou em 38%" actions={…}>…</Notice>',
    () => (
      <Stack>
        <U.Notice
          tone="warning"
          title="A transcrição de “Discurso na câmara” parou em 38%"
          actions={<U.Button variant="strong">Continuar tarefa</U.Button>}
        >
          O aplicativo fechou às 09:12. Os 41 minutos já transcritos estão salvos.
        </U.Notice>
        <U.Notice
          tone="negative"
          title="Faltou memória na terceira tentativa"
          actions={<U.Button>Tentar com modelo menor</U.Button>}
        >
          As partes prontas estão salvas.
        </U.Notice>
      </Stack>
    ),
  ),
  e(
    "Toast",
    "Feedback",
    200,
    "Says that something finished, without interrupting.",
    ["In the corner for 8 seconds, longer while the pointer is on it.", "Failures do not leave by themselves."],
    '<Toast title="Transcrição concluída" onClose={close} />',
    () => {
      const [o, set] = useV(true);
      return o ? (
        <U.Toast title="Transcrição concluída" onClose={() => set(false)} actions={<U.Button>Abrir</U.Button>}>
          Gravador de mão 0012: 2 h 05 min, 97 palavras a conferir.
        </U.Toast>
      ) : (
        <U.Button onClick={() => set(true)}>Mostrar de novo</U.Button>
      );
    },
  ),
  e(
    "EmptyState",
    "Feedback",
    400,
    "A screen with no content yet.",
    ["Say what is missing and offer the first step.", "The only place in the app where the symbol appears large."],
    '<EmptyState title="Este projeto ainda não tem mídia" actions={…}>…</EmptyState>',
    () => (
      <U.EmptyState
        title="Este projeto ainda não tem mídia"
        actions={
          <>
            <U.Button variant="primary" icon="plus">
              Escolher arquivos
            </U.Button>
            <U.Button icon="mic">Gravar áudio</U.Button>
          </>
        }
      >
        Solte vídeos, áudios ou uma pasta inteira.
      </U.EmptyState>
    ),
  ),
  e(
    "Loading",
    "Feedback",
    130,
    "Keeps the place of content that is still being read.",
    [
      "Only when it takes longer than half a second.",
      "`label` says what is being read, and `lines` keeps the height the content will have.",
      "For work with an end in sight, use `Progress`.",
    ],
    '<Loading label="Lendo o projeto" lines={4} />',
    () => (
      <Stack w={460}>
        <U.Loading label="Lendo o projeto" />
      </Stack>
    ),
  ),
  e(
    "DropZone",
    "Feedback",
    190,
    "Takes files dropped or chosen.",
    ["A click or a key opens the choice of files.", "Remind people that the originals stay where they are."],
    '<DropZone title="Solte arquivos aqui" onFiles={add} />',
    () => {
      const [n, set] = useV(0);
      return (
        <U.DropZone
          title="Solte arquivos ou pastas inteiras aqui"
          hint={n ? `${n} arquivos recebidos` : "Os originais ficam onde estão."}
          onFiles={(f) => set(f.length)}
        />
      );
    },
  ),
  e(
    "Menu",
    "Feedback",
    230,
    "Actions of the right button or of an item.",
    ["Up to eight items.", "What deletes goes last, with `danger`.", "Show the shortcut when there is one."],
    '<Menu label="Projeto" items={items} onPick={run} />',
    () => (
      <U.Menu
        label="Ações do projeto"
        onPick={() => {}}
        items={[
          { id: "a", label: "Abrir", icon: "folder", keys: "Enter" },
          { id: "d", label: "Duplicar projeto", icon: "copy" },
          { id: "e", label: "Exportar", icon: "up", keys: "⌘E" },
          { id: "t", label: "Mover para a lixeira", icon: "trash", danger: true },
        ]}
      />
    ),
  ),

  e(
    "MenuButton",
    "Feedback",
    60,
    "Three dots that open the actions of a row.",
    ["Last cell of the row.", "The arrows move, Escape closes and the focus goes back to the dots."],
    '<MenuButton name="Documentário do rio" items={items} onPick={run} />',
    () => (
      <U.MenuButton
        name="Documentário do rio"
        onPick={() => {}}
        items={[
          { id: "a", label: "Abrir", icon: "folder" },
          { id: "t", label: "Mover para a lixeira", icon: "trash", danger: true },
        ]}
      />
    ),
  ),
  e(
    "ActionCard",
    "Feedback",
    100,
    "One of the ways to begin, on the start screen.",
    ["At most four, side by side.", "The hint says what goes in, not how it works."],
    '<ActionCard icon="down" title="Importar mídia" hint="Vídeo ou áudio, um ou vários" href="#/import" />',
    () => <U.ActionCard icon="film" title="Transcrever e legendar" hint="Vídeo ou áudio, um ou vários" />,
  ),
  e(
    "Picture",
    "Feedback",
    100,
    "A frame of the video, or an icon that says what the file is.",
    ["Always beside the name, which is what a screen reader says.", "In lists it is 72 px wide."],
    '<Picture src={picture} icon="film" />',
    () => (
      <div style={{ width: 144 }}>
        <U.Picture icon="wave" />
      </div>
    ),
  ),

  e(
    "Waveform",
    "Speech and subtitles",
    90,
    "The waveform of the audio.",
    [
      "What was played is in `accent`.",
      "A click or the arrow keys move the position when there is `onSeek`.",
      "Peaks are computed in Rust and arrive ready.",
      "With `onSelect`, dragging chooses a stretch, and so do the arrow keys with Shift.",
    ],
    '<Waveform label="Áudio" peaks={peaks} position={0.4} onSeek={seek} />',
    () => {
      const [p, set] = useV(0.38);
      const [chosen, choose] = useV<[number, number] | null>([0.55, 0.7]);
      return (
        <U.Waveform
          label="Áudio da Entrevista 04"
          peaks={peaks}
          position={p}
          duration={35}
          onSeek={set}
          selection={chosen}
          onSelect={choose}
        />
      );
    },
  ),
  e(
    "SpanTrack",
    "Speech and subtitles",
    80,
    "Where something happens along a sound: speech, silence, noise.",
    ["It is only to be looked at: what can be done with each one is in a table."],
    '<SpanTrack label="Fala" spans={speech} from={0} to={60000} tone="positive" />',
    () => (
      <Stack w={460}>
        <U.SpanTrack
          label="Fala"
          spans={[
            [8000, 18000],
            [21000, 36000],
          ]}
          from={0}
          to={60000}
          tone="positive"
        />
        <U.SpanTrack label="Silêncio" spans={[[18000, 21000]]} from={0} to={60000} />
        <U.SpanTrack
          label="Ruído"
          spans={[
            [12000, 14000],
            [28000, 33000],
          ]}
          from={0}
          to={60000}
          tone="warning"
        />
      </Stack>
    ),
  ),
  e(
    "CueTrack",
    "Speech and subtitles",
    60,
    "Blocks of speech or of subtitles in a track.",
    [
      "The original in `speaker-1`, the translation in `speaker-2`.",
      "The current block is solid",
      " the others are light.",
    ],
    '<CueTrack label="PT-BR" cues={cues} from={from} to={to} tone={2} />',
    () => {
      const [k, set] = useV(cues[2].id);
      return <U.CueTrack label="PT-BR" cues={cues} from={at(20)} to={at(55)} tone={2} active={k} onPick={set} />;
    },
  ),
  e(
    "Timeline",
    "Speech and subtitles",
    220,
    "Playback, ruler and tracks with the playhead.",
    [
      "Fixed to the foot of the editors.",
      "Audio first, then the tracks in the order of the languages.",
      "One playhead, the same for every track.",
    ],
    "<Timeline from={from} to={to} position={ms} playing={playing} onPlay={toggle} rows={rows} />",
    () => {
      const [on, set] = useV(false);
      const [v, sv] = useV("1x");
      return (
        <U.Timeline
          from={at(20)}
          to={at(55)}
          position={at(33.2)}
          playing={on}
          onPlay={() => set(!on)}
          controls={<U.Segmented label="Velocidade" options={["0,75x", "1x", "1,5x"]} value={v} onChange={sv} />}
          rows={[
            {
              id: "a",
              label: "Áudio",
              content: <U.Waveform label="Áudio" peaks={peaks} position={0.377} height={52} />,
            },
            {
              id: "en",
              label: "EN",
              content: <U.CueTrack label="EN" cues={cues} from={at(20)} to={at(55)} active={cues[2].id} />,
            },
            {
              id: "pt",
              label: "PT-BR",
              content: <U.CueTrack label="PT-BR" cues={cues} from={at(20)} to={at(55)} tone={2} active={cues[2].id} />,
            },
          ]}
        />
      );
    },
  ),
  e(
    "SegmentRow",
    "Speech and subtitles",
    260,
    "A transcribed passage, with or without its translation.",
    [
      "Each word plays the audio from there.",
      "Confidence under 80% marks the word as uncertain.",
      "The word spoken now is in `accent`.",
      "An approved passage shows the lock and is not overwritten.",
    ],
    '<SegmentRow start={ms} speaker="Tomás" tone={2} words={words} state="pending" />',
    () => {
      const [k, set] = useV(segments[2].id);
      return (
        <U.Panel>
          <U.RowList label="Trechos">
            {segments.slice(1, 5).map((s) => (
              <U.SegmentRow
                key={s.id}
                {...s}
                translation={s.pt}
                selected={s.id === k}
                position={at(33.6)}
                onSelect={() => set(s.id)}
              />
            ))}
          </U.RowList>
        </U.Panel>
      );
    },
  ),
  e(
    "RowHead",
    "Speech and subtitles",
    70,
    "The names of the columns over the passages.",
    ["Five names when the translation is beside the text, four when it is not."],
    '<RowHead labels={["Tempo", "Falante", "Texto", "Estado"]} />',
    () => <U.RowHead labels={["Tempo", "Falante", "Inglês, original", "Português do Brasil", "Estado"]} />,
  ),
  e(
    "FoundRow",
    "Speech and subtitles",
    170,
    "A passage that has what was searched.",
    [
      "What leaves is struck through and what enters is marked, before anything changes.",
      "Without a replacement, the words that were found are only marked.",
    ],
    '<FoundRow start={ms} speaker="Tomás" tone={2} pieces={pieces} replacement="floodgate" />',
    () => {
      const [on, set] = useV(true);
      const pieces = [
        { text: "They closed the ", hit: false },
        { text: "comporta", hit: true },
        { text: " before sunrise.", hit: false },
      ];
      return (
        <U.Panel>
          <U.FoundRow
            start={at(33.6)}
            speaker="Tomás"
            tone={2}
            pieces={pieces}
            replacement="floodgate"
            checked={on}
            onCheck={set}
            checkLabel="Escolher trecho"
            actions={<U.IconButton icon="play" label="Ouvir" />}
          />
          <U.FoundRow start={at(41)} pieces={pieces} place={<a href="#file">Entrevista 04</a>} />
        </U.Panel>
      );
    },
  ),
  e(
    "SuggestionRow",
    "Speech and subtitles",
    190,
    "One change that a review proposes.",
    [
      "Nothing changes before a person accepts. Each one is accepted or refused by itself.",
      "What leaves is struck through, what enters is marked, and the reason is one sentence.",
    ],
    '<SuggestionRow start={ms} kind="Nome" parts={parts} reason="…" actions={buttons} />',
    () => (
      <U.Panel>
        <U.SuggestionRow
          start={at(879)}
          kind="Nome"
          selected
          parts={[
            { text: "The minister, " },
            { text: "Elena Barga", after: "Elena Varga" },
            { text: ", never answered." },
          ]}
          reason="Sugestão do glossário “Geopolítica geral”. O termo ouvido fica registrado."
          actions={
            <>
              <U.Button>Rejeitar</U.Button>
              <U.Button variant="strong">Aceitar</U.Button>
            </>
          }
        />
      </U.Panel>
    ),
  ),
  e(
    "MarkedRow",
    "Speech and subtitles",
    170,
    "A passage with its names, and what kind of speech it is.",
    ["The colour is of the kind of name, and the list beside the text says each one in words."],
    '<MarkedRow label="Narração" tone="positive" parts={parts} />',
    () => (
      <U.Panel>
        <U.MarkedRow
          label="Narração"
          tone="positive"
          parts={[
            { text: "A sessão da " },
            { text: "Câmara Municipal", tone: 5, title: "Instituição" },
            { text: " começou às nove." },
          ]}
        />
      </U.Panel>
    ),
  ),
  e(
    "QuoteRow",
    "Speech and subtitles",
    150,
    "Words of someone, exactly as they were said.",
    ["The text is never written by a model: it is the one of the transcript."],
    '<QuoteRow text="…" who="Tomás Reis" time={link} copyLabel="Copiar" onCopy={copy} />',
    () => (
      <U.Panel>
        <U.QuoteRow
          text="O rio não espera a cidade decidir."
          who="Tomás Reis"
          time={<a href="#at">00:14:32</a>}
          copyLabel="Copiar"
          onCopy={() => {}}
        />
      </U.Panel>
    ),
  ),
  e(
    "ContextMenu",
    "Feedback",
    240,
    "The menu of the right button.",
    ["Only repeats actions that have a button or a key too.", "The menu key opens it, and Esc closes it."],
    '<ContextMenu at={at} label="Trecho" items={items} onPick={pick} onClose={close} />',
    () => {
      const [point, set] = useV<{ x: number; y: number } | null>(null);
      return (
        <>
          <p onContextMenu={(event) => (event.preventDefault(), set({ x: event.clientX, y: event.clientY }))}>
            Clique com o botão direito aqui.
          </p>
          <U.ContextMenu
            at={point}
            label="Trecho"
            items={[
              { id: "play", label: "Ouvir trecho", icon: "play" },
              { id: "split", label: "Dividir", icon: "cut" },
            ]}
            onPick={() => {}}
            onClose={() => set(null)}
          />
        </>
      );
    },
  ),
  e(
    "SearchButton",
    "Controls",
    70,
    "Opens the search over the whole app.",
    ["One in the top bar.", "In a small window only the icon stays."],
    '<SearchButton label="Pesquisar em tudo" keys="⌘K" onClick={open} />',
    () => <U.SearchButton label="Pesquisar em tudo" keys="⌘K" onClick={() => {}} />,
  ),
  e(
    "Palette",
    "Feedback",
    90,
    "Searches everything and runs commands.",
    ["The arrows choose, Enter opens and Esc closes.", "Each group has few lines. The rest is in a page of its own."],
    "<Palette open={open} groups={groups} value={text} onChange={setText} onPick={run} />",
    () => {
      const [open, set] = useV(false);
      const [text, write] = useV("comporta");
      return (
        <>
          <U.Button onClick={() => set(true)}>Abrir</U.Button>
          <U.Palette
            open={open}
            onClose={() => set(false)}
            label="Pesquisar em tudo"
            value={text}
            onChange={write}
            onPick={() => set(false)}
            enter="Enter abre neste momento"
            empty="Nada encontrado."
            close="Esc para fechar"
            groups={[
              {
                id: "said",
                label: "No que foi dito",
                items: [
                  {
                    id: "a",
                    icon: "mic",
                    title: "A comporta foi aberta duas vezes.",
                    detail: "Entrevista 04, 00:14:39",
                  },
                ],
              },
            ]}
          />
        </>
      );
    },
  ),
  e(
    "ShortcutField",
    "Controls",
    90,
    "The keys of an action, and the way to change them.",
    ["While it waits, Esc gives up.", "A conflict shows the warning and is explained in words nearby."],
    '<ShortcutField label="Dividir" keys={["⌘", "B"]} prompt="Pressione as teclas" onClick={record} />',
    () => {
      const [on, set] = useV(false);
      return (
        <U.ShortcutField
          label="Dividir"
          keys={["⌘", "B"]}
          recording={on}
          prompt="Pressione as teclas"
          onClick={() => set(!on)}
        />
      );
    },
  ),
  e(
    "RowList",
    "Speech and subtitles",
    130,
    "A list of passages or of subtitles.",
    [
      "Always around `SegmentRow` and `CueRow`, so the rows stay together.",
      "With more than 200 rows, draw only the visible ones.",
    ],
    '<RowList label="Trechos">{rows}</RowList>',
    () => (
      <U.RowList label="Trechos">
        {segments.slice(0, 2).map((s) => (
          <U.SegmentRow key={s.id} {...s} />
        ))}
      </U.RowList>
    ),
  ),
  e(
    "CueRow",
    "Speech and subtitles",
    220,
    "A subtitle of the list, with its reading speed.",
    ["The number on the right is characters per second.", "Over the limit, it becomes a warning with an icon."],
    '<CueRow index={212} start={a} end={b} text="O rio não espera" />',
    () => {
      const [k, set] = useV(212);
      return (
        <Stack w={480}>
          <U.RowList label="Legendas">
            {captions.map((c) => (
              <U.CueRow key={c.n} index={c.n} {...c} selected={c.n === k} onSelect={() => set(c.n)} />
            ))}
          </U.RowList>
        </Stack>
      );
    },
  ),
  e(
    "VideoStage",
    "Speech and subtitles",
    290,
    "The video with the subtitle over it.",
    ["The subtitle looks the same as in the exported file.", "It takes 16:9, 9:16 and 1:1."],
    '<VideoStage caption="O rio não espera"><video src={src} /></VideoStage>',
    () => (
      <Stack w={460}>
        <U.VideoStage caption={"O rio não espera\na cidade decidir."}>
          <Frame />
        </U.VideoStage>
      </Stack>
    ),
  ),
  e(
    "SpeakerName",
    "Speech and subtitles",
    60,
    "The name of who speaks, in the colour of that person.",
    ["The colour never appears without the name.", "A person keeps the colour on every screen."],
    "<SpeakerName tone={2}>Tomás</SpeakerName>",
    () => (
      <div style={{ display: "flex", gap: 24 }}>
        {["Marina", "Tomás", "Narração", "Falante 4", "Falante 5", "Falante 6"].map((n, i) => (
          <U.SpeakerName key={n} tone={i + 1}>
            {n}
          </U.SpeakerName>
        ))}
      </div>
    ),
  ),
  e(
    "TextChange",
    "Speech and subtitles",
    60,
    "Shows a change of text.",
    [
      "In AI review, in the history and in suggested names.",
      "The text that was heard never disappears: it stays struck through beside.",
    ],
    '<TextChange before="Elena Barga" after="Elena Varga" />',
    () => (
      <p className="text-transcript">
        The minister, <U.TextChange before="Elena Barga" after="Elena Varga" />, never answered.
      </p>
    ),
  ),
  e(
    "RecordingBar",
    "Speech and subtitles",
    90,
    "While something is recorded this is always in sight.",
    [
      "The colour is the one of the brand, and nothing else in the app has it.",
      "Paused is a square, and says so in words.",
    ],
    '<RecordingBar label="Gravando" time={1661000} title="Reunião com a prefeitura" hint="Salvo no disco" />',
    () => (
      <Stack>
        <U.RecordingBar label="Gravando" time={1_661_000} title="Reunião com a prefeitura" hint="Salvo no disco" />
        <U.RecordingBar label="Pausada" time={1_661_000} title="Reunião com a prefeitura" paused />
      </Stack>
    ),
  ),
  e(
    "RecordingBadge",
    "Speech and subtitles",
    70,
    "The same, small, for the top of every other screen.",
    ["A click goes back to the recording."],
    '<RecordingBadge label="Gravando" time={1661000} href="#/live" />',
    () => <U.RecordingBadge label="Gravando" time={1_661_000} href="#" />,
  ),
  e(
    "LiveRow",
    "Speech and subtitles",
    200,
    "A sentence of a live text, with its translation below.",
    ["What is still being said is softer, because it can change."],
    '<LiveRow time={1618000} speaker="Marina" text="The archive opens at nine." translation="O arquivo abre às nove." />',
    () => (
      <Stack>
        <U.LiveRow
          time={1_618_000}
          speaker="Marina"
          text="The archive opens at nine tomorrow."
          translation="O arquivo abre às nove amanhã."
        />
        <U.LiveRow time={1_657_000} speaker="Falante 2" tone={2} text="That is exactly what we want to" pending />
      </Stack>
    ),
  ),
  e(
    "FloatingCaption",
    "Speech and subtitles",
    260,
    "Captions over any other app.",
    [
      "It has the same colours in both themes, because it is over anything.",
      "It always says that a recording is happening.",
    ],
    '<FloatingCaption label="Gravando" time={1661000} controls={buttons} above={original} text={translation} size="medium" />',
    () => (
      <U.FloatingCaption
        label="Gravando"
        time={1_661_000}
        size="small"
        controls={
          <>
            <button type="button">A−</button>
            <button type="button">A+</button>
          </>
        }
        above="Some of the boxes were damaged by the flood."
        text="Algumas caixas foram danificadas pela enchente."
      />
    ),
  ),
  e(
    "LevelMeter",
    "Speech and subtitles",
    90,
    "Level of the sound coming in.",
    ["Above −3 dB it says in words that it is too loud."],
    '<LevelMeter label="Microfone" value={-12} />',
    () => (
      <Stack w={460}>
        <U.LevelMeter label="Microfone" value={-12} />
        <U.LevelMeter label="Lapela" value={-1} />
      </Stack>
    ),
  ),
];
export { Editor };
