import { useEffect, useState } from "react";
import * as U from "../src";
import { at, cues, peaks, segments } from "./data";

export const nav: U.NavItem[] = [
  ["inicio", "Início", "home"],
  ["projetos", "Projetos", "folder"],
  ["aovivo", "Ao vivo", "mic"],
  ["biblioteca", "Biblioteca", "book"],
  ["glossarios", "Glossários", "tag"],
  ["modelos", "Modelos", "cube"],
  ["provedores", "Provedores", "key"],
  ["tarefas", "Tarefas", "list"],
  ["config", "Configurações", "gear"],
].map(([id, label, icon]) => ({ id, label, icon: icon as U.IconName }));
const steps = [
  "Mídia",
  "Áudio",
  "Transcrição",
  "Falantes",
  "Tradução",
  "Legendas",
  "Vídeo",
  "Dublagem",
  "Análise",
  "Exportar",
].map((l) => ({ id: l, label: l }));

export const Frame = () => (
  <svg viewBox="0 0 640 360" role="img" aria-label="Quadro do vídeo: ponte sobre um rio">
    <rect width="640" height="360" fill="#D7CFC8" />
    <circle cx="480" cy="100" r="36" fill="#F2452D" />
    <path d="M0 190l100-68 90 56 106-86 126 94 100-50 118 60v70H0z" fill="#A6988F" />
    <rect y="218" width="640" height="142" fill="#8C9AA0" />
    <path
      d="M50 218a132 108 0 0 1 264 0h-22a110 86 0 0 0-220 0zM326 218a132 108 0 0 1 264 0h-22a110 86 0 0 0-220 0z"
      fill="#4B403A"
    />
    <rect y="104" width="640" height="17" fill="#4B403A" />
    <path d="M0 360v-60c90-26 160 12 262 0s218-44 378-8v68z" fill="#3B332E" />
  </svg>
);

/** The approved transcript editor, built with nothing but the kit. */
export function Editor() {
  const [ms, setMs] = useState(at(33.6));
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState("1x");
  const [states, setStates] = useState(() => Object.fromEntries(segments.map((s) => [s.id, s.state])));
  const from = at(20),
    to = at(55);
  useEffect(() => {
    if (!playing) return;
    const t = setInterval(() => setMs((v) => (v + 100 > to ? from : v + 100)), 100);
    return () => clearInterval(t);
  }, [playing]);
  const i = Math.max(
    0,
    segments.reduce((a, s, n) => (s.start <= ms ? n : a), 0),
  );
  const cur = segments[i];
  const label = U.useUiText().review;
  const go = (n: number) => setMs(segments[Math.min(segments.length - 1, Math.max(0, n))].start);
  return (
    <U.AppShell
      compact
      nav={nav}
      active="projetos"
      location="Produção 2026 / Documentário do rio"
      tools={
        <>
          <U.IconButton icon="search" label="Pesquisar em tudo" />
          <U.IconButton icon="list" label="Tarefas" count={3} />
          <U.IconButton icon="bell" label="Notificações" count={2} />
        </>
      }
      tabs={
        <U.StepTabs label="Etapas do projeto" tabs={steps} active="Transcrição">
          <U.Select
            label="Arquivo aberto"
            hideLabel
            options={["Entrevista 04, Tomás Reis", "Entrevista 03, Lúcia Prado"]}
          />
        </U.StepTabs>
      }
      footer={
        <U.Timeline
          from={from}
          to={to}
          position={ms}
          playing={playing}
          onPlay={() => setPlaying(!playing)}
          onStep={(d) => go(i + d)}
          controls={
            <U.Segmented
              label="Velocidade"
              options={["0,75x", "1x", "1,25x", "1,5x"]}
              value={speed}
              onChange={setSpeed}
            />
          }
          rows={[
            {
              id: "a",
              label: "Áudio",
              content: (
                <U.Waveform
                  label="Áudio"
                  peaks={peaks}
                  position={(ms - from) / (to - from)}
                  duration={35}
                  onSeek={(p) => setMs(from + p * (to - from))}
                />
              ),
            },
            {
              id: "t",
              label: "Trechos",
              content: (
                <U.CueTrack
                  label="Trechos"
                  cues={cues}
                  from={from}
                  to={to}
                  tone={2}
                  active={cur.id}
                  onPick={(id) => go(segments.findIndex((s) => s.id === id))}
                />
              ),
            },
          ]}
        />
      }
      status={["Metal, Apple M3 Pro", "RAM 15,3 de 36 GB", "Disco livre 212 GB", "Salvo há 4 segundos"]}
    >
      <div className="cb-row">
        <U.IconButton icon="undo" label="Desfazer" />
        <U.IconButton icon="redo" label="Refazer" />
        <U.Button icon="cut">Dividir</U.Button>
        <U.Button icon="join">Unir</U.Button>
        <U.Button icon="spark">Reprocessar trecho</U.Button>
        <U.Button icon="search">Buscar e substituir</U.Button>
      </div>
      <U.SplitPane
        sideLabel="Detalhes do trecho"
        side={
          <div style={{ display: "grid", gap: 12 }}>
            <U.VideoStage>
              <Frame />
            </U.VideoStage>
            <U.Panel title={`Trecho ${210 + i}`}>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 10 }}>
                <U.TextField label="Início" key={`a${i}`} defaultValue={U.formatTime(cur.start, true)} />
                <U.TextField label="Fim" key={`b${i}`} defaultValue={U.formatTime(cur.end, true)} />
              </div>
              <U.Segmented
                label="Estado"
                showLabel
                options={(["pending", "reviewed", "approved"] as const).map((v) => ({ value: v, label: label[v] }))}
                value={states[cur.id]}
                onChange={(v) => setStates({ ...states, [cur.id]: v as U.ReviewState })}
              />
              <U.KeyValues
                items={[
                  { label: "Falante", value: cur.speaker },
                  { label: "Idioma", value: "Inglês" },
                ]}
              />
            </U.Panel>
          </div>
        }
      >
        <U.Panel>
          <U.RowList label="Trechos">
            {segments.map((s) => (
              <U.SegmentRow
                key={s.id}
                {...s}
                state={states[s.id]}
                selected={s.id === cur.id}
                position={ms}
                onSelect={() => s.id !== cur.id && setMs(s.start)}
                onWord={setMs}
              />
            ))}
          </U.RowList>
        </U.Panel>
      </U.SplitPane>
    </U.AppShell>
  );
}
