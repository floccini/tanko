<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="112" alt="Ícone do Tankō">

# Tankō

**Seus mangás e HQs no Kindle, em poucos cliques.**

Para Windows, Linux e macOS. Grátis e de código aberto.

[**Baixar**](https://github.com/floccini/tanko/releases/latest) · [Como instalar](#instalar) · [O que ele faz](#o-que-ele-faz)

</div>

<p align="center">
  <img src="docs/imagens/fila.png" width="400" alt="A Fila do Tankō com três volumes prontos para converter">
  <img src="docs/imagens/preview.png" width="400" alt="Preview comparando a página original com a que vai para o Kindle">
</p>

<p align="center"><sub>Nas imagens: <a href="https://www.peppercarrot.com">Pepper&amp;Carrot</a>, de David Revoy, <a href="https://creativecommons.org/licenses/by/4.0/">CC BY 4.0</a>.</sub></p>

## Como funciona

1. **Solte os arquivos** na janela.
2. **Escolha o Kindle** e o formato.
3. **Converta.** O Livro sai pronto em `Documentos\Tankō`, ou na pasta que você escolher.

## O que ele faz

- **Páginas no tamanho da sua tela**, com Perfis para Paperwhite, Kindle básico, Colorsoft e Scribe.
- **Feito para mangá:** lê da direita para a esquerda (ou o contrário, para HQ ocidental) e cuida das páginas duplas.
- **Preview antes/depois:** veja como cada página vai ficar antes de converter.
- **Capa e autor preenchidos sozinhos**, e você pode corrigir tudo antes de converter.
- **Junta volumes ou capítulos** em um Livro só, com índice.
- **Envia para o Kindle por cabo**, direto do app.
- **Envia para o Calibre:** os Livros prontos entram na sua biblioteca pela pasta de adição automática.
- **Não perde o trabalho:** a Fila e os Concluídos continuam lá quando você reabre o app.
- **Se atualiza sozinho** (no Linux, só o AppImage).

## Formatos

**Você entrega:** CBZ, ZIP, CBR, RAR, CB7, 7z, EPUB de imagens (sem DRM), PDF escaneado (sem senha), imagens soltas ou pastas. EPUB e PDF precisam ter uma imagem por página. Uma pasta com vários arquivos vira um Livro por arquivo, ou um só, se você pedir.

**Você recebe:**

| Formato | Como chega ao Kindle |
|---|---|
| **MOBI** (padrão) | Por cabo USB |
| **AZW3** | Por cabo USB |
| **EPUB** | Pelo Send to Kindle; acima de 200 MB, sai em Partes |

## Bom saber

- **Envio por cabo:** funciona com Kindles que aparecem como unidade USB (como o Paperwhite 2018) e, no Windows e no Linux, com os que usam MTP. Se o seu não for reconhecido, copie o arquivo como um pendrive. No Linux, quem usa o AppImage talvez precise instalar o `.deb` ou o `.rpm` para ter permissão de abrir o aparelho.
- **Capa sumindo:** o Kindle pode apagar a miniatura de um Livro copiado por cabo quando se conecta à internet.
- **Privacidade:** para achar a Capa e o autor, o app envia só o nome da série ao [AniList](https://anilist.co) e ao [MangaDex](https://mangadex.org). Dá para desligar em "Avançado".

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

CI, instaladores de teste e como lançar uma versão: [docs/desenvolvimento.md](docs/desenvolvimento.md).

## Licença

O código do Tankō é [MIT](LICENSE). A leitura de RAR e CBR usa o código do UnRAR, que tem [licença própria](licencas/unrar.txt) e não pode servir para criar um compactador RAR.
