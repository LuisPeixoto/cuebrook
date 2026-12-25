import type { ReactNode } from "react";
import * as U from "../src";
import { segments } from "./data";

const none = () => {};
/** `data-force` names the state the picture is taken in, because a hover or a focus cannot stay by itself. */
const F = ({ on, children }: { on?: "hover" | "focus-visible" | "active"; children: ReactNode }) => (
  <div data-force={on}>{children}</div>
);
const button = (variant: U.ButtonProps["variant"], text: string) => [
  <U.Button variant={variant}>{text}</U.Button>,
  <F on="hover">
    <U.Button variant={variant}>{text}</U.Button>
  </F>,
  <F on="focus-visible">
    <U.Button variant={variant}>{text}</U.Button>
  </F>,
  <F on="active">
    <U.Button variant={variant}>{text}</U.Button>
  </F>,
  <U.Button variant={variant} disabled>
    {text}
  </U.Button>,
  <U.Button variant={variant} busy>
    {text}
  </U.Button>,
];
const field = (props: Partial<U.TextFieldProps>) => <U.TextField label="Fim" defaultValue="00:14:35,320" {...props} />;
const segment = segments[1]!;
const rows: [string, ReactNode[]][] = [
  ["Main action", button("primary", "Transcrever")],
  ["Action of a panel", button("strong", "Aplicar")],
  ["Other action", button("secondary", "Dividir")],
  ["Deletes", button("danger", "Remover")],
  [
    "Field",
    [
      field({}),
      <F on="hover">{field({})}</F>,
      <F on="focus-visible">{field({})}</F>,
      null,
      field({ disabled: true }),
      field({ error: "Precisa vir depois do início." }),
    ],
  ],
  [
    "Switch",
    [
      <U.Toggle label="Desligado" checked={false} onChange={none} />,
      <U.Toggle label="Ligado" checked onChange={none} />,
      <F on="focus-visible">
        <U.Toggle label="Com foco" checked onChange={none} />
      </F>,
      null,
      <U.Toggle label="Indisponível" checked={false} onChange={none} disabled />,
      null,
    ],
  ],
];
const heads = ["At rest", "Pointer over", "Keyboard focus", "Pressed", "Disabled", "Busy or wrong"];

/** The states the approved screens do not show, on one board. `npm run states` takes its picture. */
export function States() {
  return (
    <div className="cb" style={{ padding: 32, display: "grid", gap: 28 }}>
      <U.PageHeader
        title="States of the components"
        description="What the approved screens, all at rest, do not show."
      />
      <div
        style={{
          display: "grid",
          gridTemplateColumns: "130px repeat(6, minmax(0, 1fr))",
          gap: "22px 20px",
          alignItems: "start",
        }}
      >
        <span />
        {heads.map((head) => (
          <strong key={head}>{head}</strong>
        ))}
        {rows.map(([name, cells]) => [
          <span key={name}>{name}</span>,
          ...cells.map((cell, i) => <div key={name + i}>{cell}</div>),
        ])}
      </div>
      <U.Panel title="A passage: at rest, under the pointer, selected">
        <U.RowList label="Passage">
          <U.SegmentRow {...segment} />
          <F on="hover">
            <U.SegmentRow {...segment} />
          </F>
          <U.SegmentRow {...segment} selected />
        </U.RowList>
      </U.Panel>
      <div style={{ display: "grid", gridTemplateColumns: "repeat(3, minmax(0, 1fr))", gap: 16, alignItems: "start" }}>
        <U.Panel title="Loading">
          <U.Loading label="Lendo o projeto" />
        </U.Panel>
        <U.Panel title="Empty">
          <U.DataTable
            caption="Tarefas"
            columns={[{ id: "a", label: "Tarefa", render: () => null }]}
            rows={[]}
            rowKey={() => ""}
            empty="Nenhuma tarefa na fila."
          />
        </U.Panel>
        <U.Panel title="Failed">
          <U.Notice
            tone="negative"
            title="Não foi possível ler o projeto"
            actions={<U.Button>Tentar de novo</U.Button>}
          >
            O arquivo está em uso por outro programa.
          </U.Notice>
        </U.Panel>
      </div>
    </div>
  );
}
