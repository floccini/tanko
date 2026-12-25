# Tankō

App para Windows, feito em Rust, que converte mangás de vários formatos para o Kindle.

> Em construção. Hoje o app recebe CBZ, ZIP, imagens ou pastas e grava um MOBI, AZW3 ou EPUB de cada
> Fonte em `Documentos\Tankō`, ou na pasta que você escolher, com as Páginas ajustadas ao Perfil do
> Kindle escolhido (os Perfis ficam em `core/src/profile.rs`). Se o arquivo já existe, pergunta se deve
> substituir, pular ou manter os dois. A Fila e os Concluídos continuam lá quando o app é reaberto, e
> limpar um Concluído não apaga o arquivo.
> Título, série, volume e Capa vêm preenchidos (do `ComicInfo.xml` ou do nome da Fonte) e podem ser
> corrigidos na Fila.
> Dois ou mais Livros da Fila podem ser juntados em um só, com cada Fonte como Capítulo; a ordem pode
> ser mudada, e a Junção desfeita antes de converter.
> O MOBI como padrão é provisório: os Formatos ainda dependem do teste em um Kindle (ADRs 0002 e 0003).

## Objetivo do MVP

- **Entrada:** CBZ, ZIP, imagens e pastas de imagens
- **Saída:** MOBI ou AZW3 (USB) e EPUB (Send to Kindle)
- **Primeiro modelo suportado:** Kindle Paperwhite

## Instalar

1. Na [página de releases](https://github.com/floccini/manga-kindle/releases/latest), baixe o arquivo `Tanko_x.y.z_x64-setup.exe`.
2. Abra o arquivo. A instalação é só para o seu usuário e não pede senha de administrador.

O instalador não tem assinatura digital paga, então o Windows pode avisar que não reconhece o app:

- Se o navegador segurar o download, escolha **Manter** no menu do arquivo.
- Na tela **O Windows protegeu o computador**, clique em **Mais informações** e depois em **Executar assim mesmo**.

Faça isso só com o arquivo baixado da página acima.

Para atualizar, baixe a versão nova e instale por cima: as configurações continuam. Se o computador não tiver o WebView2 (o Windows 11 já vem com ele), o instalador o baixa, e para isso precisa de internet.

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

### Lançar uma versão

```sh
git tag v0.1.0 origin/main
git push origin v0.1.0
```

O GitHub Actions roda os testes, gera o instalador e publica a release. Se algo falhar, nada é publicado. A versão do app vem da tag, sem precisar editar arquivo.
