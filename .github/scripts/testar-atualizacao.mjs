// Testa a atualização entre duas versões: gera a 0.0.1 e a 0.0.2 com uma chave
// descartável e um endereço local, instala a antiga e confere o que acontece ao
// abrir e fechar. Só para o CI: mexe no perfil do usuário de quem roda.
//
// No Linux precisa de um gerenciador de janelas na tela (openbox) e do wmctrl.
import { execFileSync, spawn } from "node:child_process";
import { createServer } from "node:http";
import {
  chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync,
  readdirSync, rmSync, writeFileSync,
} from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, resolve } from "node:path";

const windows = process.platform === "win32";
const mac = process.platform === "darwin";
const OLD = "0.0.1";
const NEW = "0.0.2";
const PORT = 8765;
const URL = `http://127.0.0.1:${PORT}`;
const PASSWORD = "so-para-o-teste";

const work = mkdtempSync(join(tmpdir(), "tanko-atualizacao-"));
const tauriCli = resolve("node_modules/@tauri-apps/cli/tauri.js");
const tauri = (args, env = {}) =>
  execFileSync(process.execPath, [tauriCli, ...args], {
    stdio: "inherit",
    env: { ...process.env, ...env },
  });
const sleep = (seconds) => new Promise((done) => setTimeout(done, seconds * 1000));

function check(condition, message) {
  if (!condition) throw new Error(message);
  console.log(`ok: ${message}`);
}

async function until(condition, seconds, message) {
  for (let i = 0; i < seconds; i++) {
    if (condition()) return;
    await sleep(1);
  }
  throw new Error(`não aconteceu: ${message}`);
}

// A chave só existe durante o teste. A de verdade fica nos segredos do GitHub.
const keyFile = join(work, "chave");
tauri(["signer", "generate", "--ci", "-p", PASSWORD, "-w", keyFile]);
const signing = {
  TAURI_SIGNING_PRIVATE_KEY: readFileSync(keyFile, "utf8"),
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD: PASSWORD,
};

const target = windows ? "nsis" : mac ? "app" : "appimage";
const suffix = windows ? "-setup.exe" : mac ? ".app.tar.gz" : ".AppImage";

function build(version) {
  const config = join(work, `${version}.json`);
  writeFileSync(config, JSON.stringify({
    version,
    bundle: { createUpdaterArtifacts: true },
    plugins: {
      updater: {
        pubkey: readFileSync(`${keyFile}.pub`, "utf8").trim(),
        endpoints: [`${URL}/latest.json`],
        dangerousInsecureTransportProtocol: true,
      },
    },
  }));
  const folder = resolve("target/release/bundle", mac ? "macos" : target);
  rmSync(folder, { recursive: true, force: true });
  tauri(["build", "--bundles", target, "--config", config], signing);
  const name = readdirSync(folder).find((f) => f.endsWith(suffix));
  if (!name) throw new Error(`não achei o pacote ${version} em ${folder}`);
  const file = join(work, `${version}${suffix}`);
  copyFileSync(join(folder, name), file);
  // No macOS "instalar" é copiar o .app; o resto do teste o compara pela versão.
  if (mac && version === OLD) cpSync(join(folder, "Tankō.app"), app, { recursive: true });
  return { file, signature: readFileSync(join(folder, `${name}.sig`), "utf8") };
}

const app = join(work, "instalado", "Tankō.app");
const old = build(OLD);
const fresh = build(NEW);

// O endereço de teste.
let downloads = 0;
function serve(signature) {
  const platform = windows
    ? "windows-x86_64"
    : mac ? `darwin-${process.arch === "arm64" ? "aarch64" : "x86_64"}` : "linux-x86_64";
  const server = createServer((request, response) => {
    if (request.url === "/latest.json") {
      response.setHeader("content-type", "application/json");
      response.end(JSON.stringify({
        version: NEW,
        platforms: { [platform]: { url: `${URL}/pacote`, signature } },
      }));
    } else {
      response.on("finish", () => downloads++);
      response.end(readFileSync(fresh.file));
    }
  });
  return new Promise((done) => server.listen(PORT, "127.0.0.1", () => done(server)));
}

const data = windows
  ? join(process.env.APPDATA, "io.github.floccini.tanko")
  : join(homedir(), mac ? "Library/Application Support" : ".local/share", "io.github.floccini.tanko");
const installed = join(work, "Tanko.AppImage");

const powershell = (command) =>
  execFileSync("powershell", ["-NoProfile", "-Command", command], { encoding: "utf8" }).trim();
const registry = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Tankō";

function install() {
  if (windows) {
    execFileSync(old.file, ["/S"]);
  } else if (!mac) {
    copyFileSync(old.file, installed);
    chmodSync(installed, 0o755);
  }
}

function version() {
  if (mac) {
    try {
      const plist = join(app, "Contents/Info.plist");
      return execFileSync("plutil", ["-extract", "CFBundleShortVersionString", "raw", plist], { encoding: "utf8" }).trim();
    } catch {
      return "pela metade";
    }
  }
  if (!windows) {
    const bytes = readFileSync(installed);
    if (bytes.equals(readFileSync(old.file))) return OLD;
    return bytes.equals(readFileSync(fresh.file)) ? NEW : "pela metade";
  }
  return powershell(`(Get-ItemProperty '${registry}').DisplayVersion`);
}

function running() {
  try {
    if (windows) return powershell("@(Get-Process tanko -ErrorAction SilentlyContinue).Count") !== "0";
    execFileSync("pgrep", ["-x", "tanko"]);
    return true;
  } catch {
    return false;
  }
}

const output = (command, args) => {
  try {
    return execFileSync(command, args, { encoding: "utf8" });
  } catch (error) {
    return `${command}: ${error.message}`;
  }
};

// Pelo identificador, achado pela classe: o título tem acento e o wmctrl nem
// sempre o casa. O processo existe antes da janela, então espera por ela.
async function closeWindow() {
  let found;
  for (let i = 0; i < 90 && !found; i++) {
    found = output("wmctrl", ["-l", "-x"]).split("\n").find((line) => /^0x.*tanko/i.test(line));
    if (!found) await sleep(1);
  }
  if (!found) {
    console.log(output("xwininfo", ["-root", "-tree"]));
    console.log(output("ps", ["-ef"]));
    throw new Error("não achei a janela do app");
  }
  execFileSync("wmctrl", ["-i", "-c", found.split(/\s+/)[0]]);
}

/** Abre o app, espera e pede para a janela fechar, como o usuário faria. */
async function openAndClose(wait) {
  const program = windows
    ? join(powershell(`(Get-ItemProperty '${registry}').InstallLocation`).replaceAll('"', ""), "tanko.exe")
    : installed;
  if (mac) execFileSync("open", [app]);
  else spawn(program, [], { stdio: "inherit", env: { ...process.env, APPIMAGE_EXTRACT_AND_RUN: "1" } });
  await until(running, 30, "o app abrir");
  await wait();
  check(running(), "o app continua aberto");
  if (windows) powershell("(Get-Process tanko).CloseMainWindow() | Out-Null");
  else if (mac) execFileSync("osascript", ["-e", 'tell application id "io.github.floccini.tanko" to quit']);
  else await closeWindow();
  await until(() => !running(), 30, "o app fechar");
}

const snapshot = () =>
  ["configuracoes.json", "fila.json"].map((name) => readFileSync(join(data, name), "utf8")).join("\n");

install();
check(version() === OLD, `instalada a versão ${OLD}`);

// Configurações e um Livro concluído, para conferir depois da atualização.
rmSync(data, { recursive: true, force: true });
mkdirSync(data, { recursive: true });
writeFileSync(join(data, "configuracoes.json"), JSON.stringify({ format: "azw3" }));
writeFileSync(join(data, "fila.json"), JSON.stringify({
  books: [{
    id: 1,
    source: { path: join(work, "fonte.cbz") },
    title: "Teste", series: "", volume: null,
    book: join(work, "Teste.azw3"),
  }],
}));

// Sem o endereço no ar, como sem internet: abre, fecha e nada muda.
await openAndClose(() => sleep(10));
check(version() === OLD, "sem conexão, o app abre, fecha e continua na versão antiga");
const before = snapshot();
check(before.includes("Teste") && before.includes("azw3"), "os dados de teste foram mantidos");

let server = await serve(old.signature); // assinatura de outro arquivo
await openAndClose(async () => {
  await until(() => downloads === 1, 120, "o download");
  await sleep(10);
});
await sleep(20);
check(version() === OLD, "a assinatura inválida é recusada");
server.close();
server.closeAllConnections();

server = await serve(fresh.signature);
await openAndClose(async () => {
  await until(() => downloads === 2, 120, "o download");
  await sleep(10);
  check(version() === OLD, "nada é instalado com o app aberto");
});
await until(() => version() === NEW, 120, "a instalação ao fechar");
check(true, `a versão ${NEW} foi instalada ao fechar`);
await sleep(10);
check(!running(), "o app não reabre sozinho");
check(snapshot() === before, "Fila, Concluídos e configurações iguais depois de atualizar");
server.close();
server.closeAllConnections();
if (existsSync(work)) rmSync(work, { recursive: true, force: true });
