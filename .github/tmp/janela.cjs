// Temporário: abre o app instalado no Windows e clica nos painéis.
const { spawn, execSync } = require('child_process');
const fs = require('fs');
const { chromium } = require('playwright-core');
const [exe, label, mustPass] = [process.argv[2], process.argv[3], process.argv[4] === 'sim'];
const data = `${process.env.APPDATA}\\io.github.floccini.tanko`;
const out = 'telas'; fs.mkdirSync(out, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let failed = 0;

async function open() {
  const app = spawn(exe, [], { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9222' } });
  let last;
  for (let i = 0; i < 60; i++) {
    try {
      const browser = await chromium.connectOverCDP('http://127.0.0.1:9222');
      const page = browser.contexts()[0].pages()[0];
      await page.getByText('Formato', { exact: true }).waitFor({ timeout: 20000 });
      return { app, browser, page };
    } catch (e) { last = e.message; await sleep(1000); }
  }
  try { console.log(execSync('powershell -c "Get-CimInstance Win32_Process -Filter \\\"Name=\'msedgewebview2.exe\' or Name=\'tanko.exe\'\\\" | ForEach-Object CommandLine"').toString().slice(0, 3000)); } catch (e) { console.log(e.message); }
  throw new Error(`o app não abriu: ${last}`);
}
async function close({ app, browser }) {
  await browser.close().catch(() => {});
  execSync(`taskkill /F /T /PID ${app.pid}`); await sleep(3000);
}

(async () => {
  for (const config of ['sem-arquivo', 'arquivo-antigo']) {
    fs.rmSync(data, { recursive: true, force: true }); fs.mkdirSync(data, { recursive: true });
    if (config === 'arquivo-antigo')
      fs.writeFileSync(`${data}\\configuracoes.json`, JSON.stringify({ format: 'azw3', reading_direction: 'ltr', double_pages: 'rotate' }));
    let s = await open();
    const errors = [];
    await s.page.evaluate(async (sources) => {
      const i = window.__TAURI_INTERNALS__;
      const id = i.transformCallback(() => {});
      await i.invoke('execute', { command: { type: 'add', sources }, onEvent: `__CHANNEL__:${id}` });
    }, [`${process.cwd()}\\a.cbz`, `${process.cwd()}\\b.cbz`]);
    s.page.on('pageerror', (e) => errors.push(e.message));
    const step = async (name, act, check) => {
      let ok = true, note = '';
      try {
        await s.page.reload(); await s.page.getByText('Fila: 2 Livros').waitFor({ timeout: 15000 });
        await act(s.page); await sleep(800); await check(s.page);
      } catch (e) { ok = false; note = e.message.split('\n')[0]; }
      const empty = (await s.page.locator('#root').innerHTML()) === '';
      await s.page.screenshot({ path: `${out}/${label}-${config}-${name}.png` });
      console.log(`${label} | ${config} | ${name} | ${ok && !empty ? 'OK' : 'FALHOU'} | tela vazia: ${empty} | ${errors.splice(0)} ${note}`);
      if (!ok || empty) failed++;
    };
    const advanced = (p) => p.getByRole('button', { name: 'Avançado' }).click();
    const shown = (p) => p.getByLabel('Sentido de leitura').waitFor({ timeout: 5000 });
    await step('avancado', advanced, async (p) => {
      await shown(p);
      const want = config === 'arquivo-antigo' ? ['ltr', 'rotate'] : ['rtl', 'split'];
      const got = [await p.getByLabel('Sentido de leitura').inputValue(), await p.getByLabel('Páginas duplas').inputValue()];
      if (String(got) !== String(want)) throw new Error(`esperava ${want}, veio ${got}`);
    });
    await step('editar', (p) => p.getByRole('button', { name: /editar/i }).first().click(), (p) => p.getByRole('dialog').waitFor({ timeout: 5000 }));
    await step('formato', (p) => p.getByRole('radio', { name: 'EPUB' }).click(), (p) => p.getByText('Send to Kindle', { exact: false }).first().waitFor({ timeout: 5000 }));
    await step('perfil', (p) => p.getByLabel('Perfil').selectOption('original'), (p) => p.getByLabel('Perfil').waitFor());
    await step('juntar', async (p) => {
      for (const c of await p.getByRole('checkbox').all()) await c.click();
      await p.getByRole('button', { name: /^Juntar/ }).click();
    }, (p) => p.getByRole('dialog').waitFor({ timeout: 5000 }));
    // A escolha feita no Avançado continua lá depois de fechar o app.
    await s.page.reload(); await advanced(s.page);
    try {
      await s.page.getByLabel('Sentido de leitura').selectOption('ltr', { timeout: 5000 });
      await sleep(1500); await close(s); s = await open(); await advanced(s.page);
      const got = await s.page.getByLabel('Sentido de leitura').inputValue({ timeout: 5000 });
      if (got !== 'ltr') throw new Error(got);
      console.log(`${label} | ${config} | reabrir | OK`);
    } catch (e) { failed++; console.log(`${label} | ${config} | reabrir | FALHOU ${e.message.split('\n')[0]}`); }
    await close(s);
  }
  process.exit(mustPass && failed ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
