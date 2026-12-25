// Regras do projeto que o compilador e o clippy não pegam. Roda no CI (`npm run check`).
// Cada falha diz o arquivo, a regra e o que fazer.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { parseSync } from "vite";

const failures = [];
const fail = (where, message) => failures.push(`${where}: ${message}`);

const read = (path) => readFileSync(path, "utf8");
const json = (path) => JSON.parse(read(path));
const run = (command, args) =>
  execFileSync(command, args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
// Inclui os arquivos ainda fora do git, para a checagem valer antes do commit.
const files = run("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
  .split("\0")
  .filter(Boolean);

// --- Licenças (ADR 0004): o Tankō é MIT e não leva código GPL. ---

const ALLOWED = new Set([
  "0BSD", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause",
  "BlueOak-1.0.0",
  "BSL-1.0", "bzip2-1.0.6", "CC-BY-4.0", "CC0-1.0", "CDLA-Permissive-2.0", "ISC", "MIT",
  "MIT-0", "MPL-2.0", "NCSA", "Unicode-3.0", "Unlicense", "Zlib",
]);

/** Aceita uma expressão SPDX se alguma escolha (`OR`) só exige licenças da lista. */
function allowed(expression) {
  const tokens = expression.replaceAll("/", " OR ").match(/\(|\)|[^\s()]+/g) ?? [];
  let at = 0;
  const either = () => {
    let ok = all();
    while (tokens[at] === "OR") {
      at++;
      ok = all() || ok;
    }
    return ok;
  };
  const all = () => {
    let ok = one();
    while (tokens[at] === "AND") {
      at++;
      ok = one() && ok;
    }
    return ok;
  };
  const one = () => {
    if (tokens[at] === "(") {
      at++;
      const ok = either();
      at++;
      return ok;
    }
    let name = tokens[at++];
    if (tokens[at] === "WITH") {
      name += ` WITH ${tokens[at + 1]}`;
      at += 2;
    }
    return ALLOWED.has(name);
  };
  return either();
}

const cargo = JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--locked"]));
for (const { name, license } of cargo.packages) {
  if (!license || !allowed(license)) {
    fail("Cargo.lock", `${name} tem licença "${license}", fora da lista (ADR 0004).`);
  }
}
for (const [path, { license }] of Object.entries(json("package-lock.json").packages)) {
  if (path && (!license || !allowed(license))) {
    fail("package-lock.json", `${path} tem licença "${license}", fora da lista (ADR 0004).`);
  }
}
const resources = json("src-tauri/tauri.conf.json").bundle.resources;
if (!resources?.["../licencas/unrar.txt"]) {
  fail("src-tauri/tauri.conf.json", "o instalador precisa levar licencas/unrar.txt (ADR 0004).");
}

// --- O núcleo não conhece Tauri (ADR 0001). ---

const names = new Map(cargo.packages.map((p) => [p.id, p.name]));
const nodes = new Map(cargo.resolve.nodes.map((n) => [n.id, n.dependencies]));
const core = cargo.packages.find((p) => p.name === "tanko-core").id;
const reached = new Set([core]);
for (const id of reached) {
  for (const dependency of nodes.get(id)) reached.add(dependency);
}
for (const id of reached) {
  if (/^tauri($|-)/.test(names.get(id))) {
    fail("core/Cargo.toml", `tanko-core não pode depender de ${names.get(id)} (ADR 0001).`);
  }
}

// --- O conversor fica atrás da nossa interface (ADR 0002). ---

for (const file of files.filter((f) => /^(core|cli|src-tauri)\/.*\.rs$/.test(f))) {
  if (file !== "core/src/converter.rs" && /\bkindling(_mobi)?::/.test(read(file))) {
    fail(file, "só core/src/converter.rs usa a biblioteca kindling-mobi (ADR 0002).");
  }
}

// --- Testes só pela interface pública do núcleo: eles ficam em core/tests/. ---

for (const file of files.filter((f) => /^(core|cli|src-tauri)\/src\/.*\.rs$/.test(f))) {
  if (/#\[(cfg\(test\)|([\w]+::)?test\b)/.test(read(file))) {
    fail(file, "teste dentro do código: escreva em core/tests/, pela interface pública.");
  }
}

// --- Nenhum mangá no repositório: imagens e livros só nos lugares abaixo. ---

const MEDIA = /\.(cbz|zip|cbr|rar|7z|cb7|epub|pdf|mobi|azw3?|jpe?g|png|webp|gif|bmp|avif|tiff?)$/i;
const MEDIA_HOMES = ["core/tests/fixtures/", "src-tauri/icons/"];
for (const file of files) {
  if (MEDIA.test(file) && !MEDIA_HOMES.some((home) => file.startsWith(home))) {
    fail(file, `imagens e livros só em ${MEDIA_HOMES.join(" ou ")}, e nunca de mangá comercial.`);
  }
}

// --- Textos da interface só em ui/src/i18n/, para dar para traduzir. ---

// "Tankō" é o nome do app e não se traduz.
const LETTER = /\p{L}/u;
const READ_ALOUD = new Set(["alt", "aria-label", "aria-description", "placeholder", "title"]);

function walk(node, visit) {
  if (Array.isArray(node)) {
    for (const child of node) walk(child, visit);
  } else if (node && typeof node === "object") {
    if (typeof node.type === "string") visit(node);
    for (const child of Object.values(node)) walk(child, visit);
  }
}

/** As cadeias literais que uma expressão pode mostrar. */
function shown(node) {
  if (!node) return [];
  if (node.type === "Literal") return typeof node.value === "string" ? [node.value] : [];
  if (node.type === "TemplateLiteral") return node.quasis.map((q) => q.value.cooked ?? "");
  if (node.type === "ConditionalExpression") {
    return [...shown(node.consequent), ...shown(node.alternate)];
  }
  if (node.type === "LogicalExpression") return [...shown(node.left), ...shown(node.right)];
  return [];
}

for (const file of files.filter((f) => /^ui\/src\/.*\.tsx$/.test(f))) {
  const source = read(file);
  const { program, errors } = parseSync(file, source);
  if (errors.length) fail(file, errors[0].message);
  const literal = (node, texts) => {
    for (const text of texts.filter((t) => LETTER.test(t) && t.trim() !== "Tankō")) {
      const line = source.slice(0, node.start).split("\n").length;
      fail(`${file}:${line}`, `texto "${text.trim()}" na tela: mova para ui/src/i18n/pt-BR.ts.`);
    }
  };
  walk(program, (node) => {
    if (node.type === "JSXText") literal(node, [node.value]);
    if (node.type === "JSXAttribute" && READ_ALOUD.has(node.name.name)) {
      const value = node.value;
      literal(node, shown(value?.type === "JSXExpressionContainer" ? value.expression : value));
    }
    if (node.type === "JSXElement" || node.type === "JSXFragment") {
      for (const child of node.children) {
        if (child.type === "JSXExpressionContainer") literal(child, shown(child.expression));
      }
    }
  });
}

// --- Vocabulário da tela: a palavra do domínio, não um sinônimo. ---

const WORDS = [
  [/\be-?books?\b/i, "Livro"],
  [/\bthumbnails?\b/i, "Capa"],
  [/\bspreads?\b|página larga/i, "Página dupla"],
  [/\bmodo mangá\b|\bRTL\b/i, "Sentido de leitura"],
  [/\bpresets?\b|\bdispositivos?\b/i, "Perfil, ou o nome do aparelho"],
  [/\bbatch\b|\blotes?\b/i, "Fila"],
  [/\bfinalizad[oa]s?\b|\bhistórico\b/i, "Concluídos"],
  [/\bKF7\b|MOBI (duplo|clássico)/i, "MOBI"],
  [/\bmerge\b|\bcombinar\b/i, "Junção ou juntar"],
  // Pedido do dono do projeto: a tela não avisa que algo não foi testado.
  [/não testad|provisóri|experimental/i, "nada: a tela não avisa o que não foi testado"],
];

for (const file of files.filter((f) => f.startsWith("ui/src/i18n/"))) {
  const source = read(file);
  walk(parseSync(file, source).program, (node) => {
    for (const text of node.type === "Literal" || node.type === "TemplateLiteral" ? shown(node) : []) {
      for (const [avoided, instead] of WORDS) {
        const found = text.match(avoided);
        if (found) {
          const line = source.slice(0, node.start).split("\n").length;
          fail(`${file}:${line}`, `"${found[0]}" na tela: use ${instead}.`);
        }
      }
    }
  });
}

if (failures.length) {
  console.error(failures.join("\n"));
  process.exit(1);
}
console.log("Regras do projeto: tudo certo.");
