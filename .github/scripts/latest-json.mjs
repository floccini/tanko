// Monta o latest.json da release, que o app instalado lê para se atualizar, e
// confere cada assinatura com a chave pública do app antes.
//
// Uso: node latest-json.mjs <pasta dos pacotes> <versão> <tag>
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [folder, version, tag] = process.argv.slice(2);
const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
const work = mkdtempSync(join(tmpdir(), "latest-"));
const decode = (base64, name) => {
  const file = join(work, name);
  writeFileSync(file, Buffer.from(base64.trim(), "base64"));
  return file;
};
const publicKey = decode(config.plugins.updater.pubkey, "chave.pub");

function entry(suffix) {
  const name = `Tanko_${version}${suffix}`;
  const signature = readFileSync(join(folder, `${name}.sig`), "utf8").trim();
  execFileSync(
    "minisign",
    ["-V", "-q", "-p", publicKey, "-m", join(folder, name), "-x", decode(signature, `${name}.minisig`)],
    { stdio: ["ignore", "ignore", "inherit"] },
  );
  const url = `https://github.com/${process.env.GH_REPO}/releases/download/${tag}/${name}`;
  return { url, signature };
}

const mac = entry("_universal.app.tar.gz");
console.log(JSON.stringify({
  version,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": entry("_x64-setup.exe"),
    "linux-x86_64": entry("_amd64.AppImage"),
    "darwin-x86_64": mac,
    "darwin-aarch64": mac,
  },
}, null, 2));
