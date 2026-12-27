// The page of the project: what it is, and how to install it (design/screens/install.webp). It has no script, no cookie and nothing from anyone else.
//   node site/build.mjs [--check]     leaves it in site/dist
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const out = join(here, "dist");
const { version } = JSON.parse(readFileSync(join(root, "apps/desktop/src-tauri/tauri.conf.json"), "utf8"));
/** Only said when it is true: the installers of this version have a certificate. */
const signed = process.env.CUEBROOK_SIGNED === "yes";
const REPO = "https://github.com/LuisPeixoto/cuebrook";
const ADDRESS = "https://luispeixoto.github.io/cuebrook";
const file = (name) => `${REPO}/releases/download/v${version}/Cuebrook_${version}_${name}`;
const files = {
  macArm: file("aarch64.dmg"),
  macIntel: file("x64.dmg"),
  macApp: file("aarch64.app.tar.gz"),
  exe: file("x64-setup.exe"),
  msi: file("x64_en-US.msi"),
  image: file("amd64.AppImage"),
  deb: file("amd64.deb"),
  rpm: `${REPO}/releases/download/v${version}/Cuebrook-${version}-1.x86_64.rpm`,
};

const texts = {
  "pt-BR": {
    path: "index.html",
    title: "Cuebrook: transcrição, tradução e legendas no seu computador",
    description:
      "Transcreva, traduza e legende áudio e vídeo no próprio computador, sem conta, sem chave e sem internet. Código aberto, para Windows, macOS e Linux.",
    other: ["English", "en/"],
    version: "Versão",
    install: "Instale o Cuebrook",
    lead: "Funciona sem conta, sem chave e sem internet depois de instalado.",
    mac: ["Baixar .dmg para Apple Silicon", ".dmg para Intel", ".app compactado", "macOS 13 ou mais novo"],
    windows: ["Baixar instalador .exe", ".msi para empresas", "Windows 10 ou 11, 64 bits"],
    linux: ["Baixar AppImage", ".deb", ".rpm", "Principais distribuições de 64 bits"],
    signed: { mac: "Assinado e reconhecido pela Apple", windows: "Assinado" },
    sums: "Soma de verificação publicada",
    unsigned: "Ainda sem certificado: o sistema pergunta antes de abrir.",
    how: "Como abrir",
    what: "Fala em texto, texto em qualquer idioma",
    points: [
      ["Transcreve", "Com modelos livres, palavra por palavra, com o tempo e a confiança de cada uma."],
      ["Traduz", "Para muitos idiomas de uma vez, com glossários e com o contexto de cada fala."],
      ["Legenda", "Oito formatos, estilos, e o vídeo pronto com a legenda na imagem ou em faixas."],
      ["Ao vivo", "O texto e a tradução aparecem enquanto as pessoas falam, por cima de qualquer aplicativo."],
      ["Dubla", "Com vozes prontas, no tempo do original, e sempre dizendo que a voz é sintética."],
      ["Fiel", "O texto é o que foi dito. Nenhuma opinião, fato ou tom é corrigido."],
    ],
    kind: "Tipo de instalação",
    essential: ["Essencial", "Os modelos são baixados quando você precisar."],
    full: [
      "Completa, 6,7 GB",
      "Para computadores sem internet. Você monta uma vez, em um disco, e instala em quantos quiser.",
    ],
    fullHow: "Como montar",
    included: "Tudo incluído",
    includedBody: "FFmpeg, whisper.cpp e os demais componentes vêm no pacote. Não é preciso instalar mais nada.",
    facts: [
      ["Memória recomendada", "16 GB"],
      ["Memória mínima", "8 GB"],
      ["Espaço para modelos", "A partir de 500 MB"],
    ],
    source: "Código-fonte",
    guides: "Guias",
    privacy: "Esta página não usa cookies e não conta visitas.",
  },
  en: {
    path: "en/index.html",
    title: "Cuebrook: transcription, translation and subtitles on your computer",
    description:
      "Transcribe, translate and subtitle audio and video on your own computer, with no account, no key and no internet. Open source, for Windows, macOS and Linux.",
    other: ["Português", "../"],
    version: "Version",
    install: "Install Cuebrook",
    lead: "It works with no account, no key and no internet once it is installed.",
    mac: ["Download .dmg for Apple silicon", ".dmg for Intel", ".app in a package", "macOS 13 or newer"],
    windows: ["Download the .exe installer", ".msi for companies", "Windows 10 or 11, 64 bits"],
    linux: ["Download the AppImage", ".deb", ".rpm", "The main 64-bit distributions"],
    signed: { mac: "Signed, and known by Apple", windows: "Signed" },
    sums: "Checksum published",
    unsigned: "No certificate yet: the system asks before it opens.",
    how: "How to open it",
    what: "Speech into text, text into any language",
    points: [
      ["It transcribes", "With free models, word by word, with the time and the confidence of each one."],
      ["It translates", "Into many languages at once, with glossaries and with the context of each line."],
      ["It subtitles", "Eight formats, styles, and the finished video with the subtitle in the picture or in tracks."],
      ["Live", "Text and translation appear while people speak, over any other app."],
      ["It dubs", "With ready voices, in the time of the original, and always saying that the voice is synthetic."],
      ["Faithful", "The text is what was said. No opinion, fact or tone is corrected."],
    ],
    kind: "Kind of installation",
    essential: ["Essential", "The models are downloaded when you need them."],
    full: [
      "Full, 6.7 GB",
      "For computers without internet. You make it once, in a disk, and install it in as many as you want.",
    ],
    fullHow: "How to make it",
    included: "Everything is included",
    includedBody: "FFmpeg, whisper.cpp and the other components are in the package. There is nothing else to install.",
    facts: [
      ["Recommended memory", "16 GB"],
      ["Minimum memory", "8 GB"],
      ["Space for the models", "From 500 MB"],
    ],
    source: "Source code",
    guides: "Guides",
    privacy: "This page uses no cookies and counts no visits.",
  },
};

const button = (label, href, kind = "secondary", full = false) =>
  `<a class="cb-button cb-button--${kind}${full ? " cb-button--full" : ""}" href="${href}">${label}</a>`;
const panel = (title, body) => `<section class="cb-panel"><h2>${title}</h2>${body}</section>`;

function page(language, t) {
  const up = t.path.includes("/") ? "../" : "";
  const sign = (system) =>
    signed && t.signed[system]
      ? `<p class="mark">✓ ${t.signed[system]}</p>`
      : system === "linux"
        ? `<p class="mark">✓ <a href="${REPO}/releases/download/v${version}/SHA256SUMS">${t.sums}</a></p>`
        : `<p class="quiet">${t.unsigned} <a href="${REPO}/blob/main/docs/platforms.md#installing-an-unsigned-version">${t.how}</a></p>`;
  const system = (name, id, first, links) =>
    panel(
      name,
      `${button(first[0], first[1], "primary", true)}<p class="row">${links.map(([label, href]) => button(label, href)).join("")}</p><p class="quiet">${t[id].at(-1)}</p>${sign(id)}`,
    );
  return `<!doctype html>
<html lang="${language}" data-theme="light">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${t.title}</title>
<meta name="description" content="${t.description}">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'">
<link rel="canonical" href="${ADDRESS}/${t.path.replace("index.html", "")}">
${Object.entries(texts)
  .map(
    ([code, one]) =>
      `<link rel="alternate" hreflang="${code}" href="${ADDRESS}/${one.path.replace("index.html", "")}">`,
  )
  .join("\n")}
<meta property="og:title" content="${t.title}">
<meta property="og:description" content="${t.description}">
<meta property="og:image" content="${ADDRESS}/transcript-light.webp">
<link rel="icon" href="${up}icon.png">
<link rel="stylesheet" href="${up}kit/src/tokens.css">
<link rel="stylesheet" href="${up}kit/src/styles.css">
<link rel="stylesheet" href="${up}site.css">
</head>
<body class="cb">
<header class="top"><a class="brand" href="./"><img src="${up}icon.png" width="44" height="44" alt=""><strong>Cuebrook</strong></a><nav><a href="${t.other[1]}" lang="${language === "en" ? "pt-BR" : "en"}">${t.other[0]}</a><span>${t.version} ${version}</span></nav></header>
<div class="hero"><h1>${t.install}</h1><p>${t.lead}</p></div>
<main>
<div class="thirds">
${system(
  "macOS",
  "mac",
  [t.mac[0], files.macArm],
  [
    [t.mac[1], files.macIntel],
    [t.mac[2], files.macApp],
  ],
)}
${system("Windows", "windows", [t.windows[0], files.exe], [[t.windows[1], files.msi]])}
${system(
  "Linux",
  "linux",
  [t.linux[0], files.image],
  [
    [t.linux[1], files.deb],
    [t.linux[2], files.rpm],
  ],
)}
</div>
<div class="halves">
${panel(t.kind, `<h3>${t.essential[0]}</h3><p>${t.essential[1]}</p><h3>${t.full[0]}</h3><p>${t.full[1]} <a href="${REPO}/blob/main/docs/releasing.md#the-full-installation">${t.fullHow}</a></p>`)}
${panel(t.included, `<p>${t.includedBody}</p><dl>${t.facts.map(([name, value]) => `<div><dt>${name}</dt><dd>${value}</dd></div>`).join("")}</dl>`)}
</div>
<h2 class="what">${t.what}</h2>
<img class="shot" src="${up}transcript-light.webp" width="1440" height="900" alt="" loading="lazy">
<div class="thirds">
${t.points.map(([title, body]) => panel(title, `<p>${body}</p>`)).join("\n")}
</div>
</main>
<footer><a href="${REPO}">${t.source}</a> <a href="${REPO}#documentation">${t.guides}</a> <span>${t.privacy}</span></footer>
</body>
</html>
`;
}

rmSync(out, { recursive: true, force: true });
mkdirSync(join(out, "en"), { recursive: true });
for (const [language, t] of Object.entries(texts)) writeFileSync(join(out, t.path), page(language, t));
for (const name of ["src/tokens.css", "src/styles.css", "fonts"])
  cpSync(join(root, "design-system", name), join(out, "kit", name), { recursive: true });
cpSync(join(here, "site.css"), join(out, "site.css"));
cpSync(join(root, "design/brand/app-icon.png"), join(out, "icon.png"));
cpSync(join(root, "docs/images/transcript-light.webp"), join(out, "transcript-light.webp"));
writeFileSync(
  join(out, "sitemap.xml"),
  `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${Object.values(
    texts,
  )
    .map((t) => `<url><loc>${ADDRESS}/${t.path.replace("index.html", "")}</loc></url>`)
    .join("")}</urlset>\n`,
);
writeFileSync(join(out, "robots.txt"), `User-agent: *\nAllow: /\nSitemap: ${ADDRESS}/sitemap.xml\n`);

if (process.argv.includes("--check")) {
  const errors = [];
  const [first, second] = Object.values(texts).map((t) =>
    JSON.stringify(Object.entries(t).map(([key, value]) => [key, Array.isArray(value) ? value.length : typeof value])),
  );
  if (first !== second) errors.push("the languages do not say the same things");
  for (const t of Object.values(texts)) {
    const html = readFileSync(join(out, t.path), "utf8");
    if (t.title.length > 70 || t.description.length > 165)
      errors.push(`${t.path}: the title or the description is too long`);
    if (/undefined|<script/.test(html)) errors.push(`${t.path}: something is missing, or it has a script`);
    for (const [, link] of html.matchAll(/(?:href|src)="([^"]+)"/g)) {
      if (link.startsWith(`${REPO}/blob/main/`)) {
        const [path] = link.slice(`${REPO}/blob/main/`.length).split("#");
        if (!existsSync(join(root, path))) errors.push(`${t.path}: ${path} is not in the repository`);
      } else if (!/^https:/.test(link)) {
        const path = resolve(dirname(join(out, t.path)), link);
        if (!existsSync(path) || (statSync(path).isDirectory() && !existsSync(join(path, "index.html"))))
          errors.push(`${t.path}: ${link} does not exist`);
      }
    }
  }
  for (const error of errors) console.error(error);
  if (errors.length) process.exit(1);
}
console.log(`site: ${Object.keys(texts).length} languages, version ${version}`);
