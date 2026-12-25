# Tankō

App para Windows, Linux e macOS, feito em Rust, que converte mangás de vários formatos para o Kindle.

> O app recebe CBZ, ZIP, CBR, RAR, CB7, 7z, EPUB de imagens, PDF escaneado, imagens ou pastas e grava um MOBI, AZW3 ou EPUB de cada
> Fonte em `Documentos\Tankō`, ou na pasta que você escolher, com as Páginas ajustadas ao Perfil do
> Kindle escolhido (os Perfis ficam em `core/src/profile.rs`). Se o arquivo já existe, pergunta se deve
> substituir, pular ou manter os dois. A Fila e os Concluídos continuam lá quando o app é reaberto, e
> limpar um Concluído não apaga o arquivo. Quando a conversão termina, o sistema mostra uma notificação; no macOS, aceite o pedido de permissão na primeira vez.
> Com um Kindle que aparece como unidade USB (como o Paperwhite 2018) ligado por cabo, um botão nos
> Concluídos copia os MOBI e AZW3 para ele, com a Capa. O mesmo botão serve aos Kindles mais novos,
> que usam MTP, no Linux e no Windows; no macOS o envio a eles fica de fora, e aos outros pode não
> funcionar. No Linux, se o gerenciador de arquivos já abriu o Kindle, o app o ejeta de lá antes de
> copiar; quem usa o AppImage talvez precise instalar o `.deb` ou o `.rpm` para ter permissão de
> abrir o aparelho. O Kindle pode apagar a miniatura da Capa de um Livro copiado por cabo quando
> se conecta à internet.
> Título, série, volume, autor e Capa vêm preenchidos (do `ComicInfo.xml` ou do nome da Fonte, como
> em `[Autor] Título`) e podem ser corrigidos na Fila. A Capa é a do volume (a do primeiro, em um
> capítulo avulso), e dá para trocá-la por uma imagem da Fonte ou por um arquivo seu. Para achar a
> Capa e o autor que o arquivo não diz, o app envia só o nome da série ao [AniList](https://anilist.co)
> e ao [MangaDex](https://mangadex.org), de onde vêm as capas (dá para desligar em "Avançado"). Sem
> certeza da obra, a Capa é a primeira imagem e o Livro sem autor sai assinado "Tankō".
> Dois ou mais Livros da Fila podem ser juntados em um só, com cada Fonte como Capítulo; a ordem pode
> ser mudada, e a Junção desfeita antes de converter.

## Objetivo do MVP

- **Entrada:** CBZ, ZIP, CBR, RAR, CB7, 7z, EPUB (uma imagem por página, sem DRM), PDF escaneado (uma imagem por página, sem senha), imagens e pastas de imagens. Uma pasta com vários CBZ, ZIP, CBR, RAR, CB7, 7z, EPUB ou PDF põe um Livro por arquivo na Fila
- **Saída:** MOBI ou AZW3 (USB) e EPUB (Send to Kindle; acima de 200 MB, em Partes)
- **Primeiro modelo suportado:** Kindle Paperwhite

## Instalar

Baixe o arquivo do seu sistema na [página de releases](https://github.com/floccini/tanko/releases/latest).

### Windows

1. Baixe o arquivo `Tanko_x.y.z_x64-setup.exe`.
2. Abra o arquivo. A instalação é só para o seu usuário e não pede senha de administrador.

O instalador não tem assinatura digital paga, então o Windows pode avisar que não reconhece o app:

- Se o navegador segurar o download, escolha **Manter** no menu do arquivo.
- Na tela **O Windows protegeu o computador**, clique em **Mais informações** e depois em **Executar assim mesmo**.

Faça isso só com o arquivo baixado da página acima.

Se o computador não tiver o WebView2 (o Windows 11 já vem com ele), o instalador o baixa, e para isso precisa de internet.

### Linux (x86_64)

Precisa de uma distribuição do nível do Ubuntu 22.04 ou mais nova.

- **Ubuntu, Debian e derivados:** `sudo apt install ./Tanko_x.y.z_amd64.deb`
- **Fedora e derivados:** `sudo dnf install ./Tanko_x.y.z_x86_64.rpm`
- **Outras:** `chmod +x Tanko_x.y.z_amd64.AppImage` e abra o arquivo. Se pedir FUSE, instale o `libfuse2` ou rode com `APPIMAGE_EXTRACT_AND_RUN=1`.

### macOS (Apple Silicon: M1 ou mais novo)

1. Abra o `Tanko_x.y.z_aarch64.dmg` e arraste o Tankō para Aplicativos.
2. Abra o app. Como ele não tem assinatura paga da Apple, o macOS avisa que não pôde verificá-lo. Feche o aviso.
3. Em **Ajustes do Sistema > Privacidade e Segurança**, clique em **Abrir Mesmo Assim**. Isso só é pedido na primeira vez.

Faça isso só com o arquivo baixado da página de releases.

### Atualizações

Ao abrir, o Tankō procura uma versão nova, baixa em segundo plano e instala quando você o fecha. A Fila, os Concluídos e as configurações continuam. No Linux isso vale só para o AppImage: com `.deb` ou `.rpm`, instale o pacote novo por cima.

## Desenvolvimento

Precisa de Rust, Node 22 e, no Linux, das [dependências do Tauri](https://tauri.app/start/prerequisites/).

```sh
npm ci
npm run tauri dev                          # o app
cargo test                                 # testes do núcleo
cargo run -p tanko-cli -- --epub manga.cbz saida  # a mesma conversão, sem tela
```

| Pasta | O que tem |
|---|---|
| `core/` | O núcleo: todo o comportamento que não é tela |
| `cli/` | Linha de comando interna |
| `src-tauri/` | Casca do app, em Tauri |
| `ui/` | Interface em React, Tailwind e Base UI |

### CI e instaladores

Cada PR, e cada merge na main, confere no Windows que o app compila e que o lint e os testes passam (`.github/workflows/ci.yml`). Os instaladores não são gerados aí.

Para testar um instalador antes de lançar: **Actions > Gerar o app > Run workflow**, escolha o branch e o sistema (`windows`, `linux`, `macos` ou `todos`) e baixe o arquivo na página da execução. Pela linha de comando:

```sh
gh workflow run build.yml --ref main -f sistema=windows
```

O código que só existe no Linux ou no macOS só é compilado aí e na release: antes de lançar, vale rodar com `todos`.

### Lançar uma versão

```sh
git tag v0.1.0 origin/main
git push origin v0.1.0
```

O GitHub Actions roda os testes, gera os instaladores de Windows, Linux e macOS e publica a release. Se algo falhar, nada é publicado. A versão do app vem da tag, sem precisar editar arquivo.

As atualizações são assinadas com os segredos `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, e a chave pública fica em `src-tauri/tauri.conf.json`. Sem a chave privada não dá mais para atualizar os apps já instalados: guarde uma cópia fora do GitHub.

## Licença

O código do Tankō é MIT (ver `LICENSE`). A leitura de RAR e CBR usa o código do UnRAR, que tem licença própria (`licencas/unrar.txt`) e não pode servir para criar um compactador RAR.
