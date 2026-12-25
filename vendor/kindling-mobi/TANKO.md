# kindling-mobi 0.46.4, com alteração

Cópia do crate publicado (https://github.com/open-greek/kindling, commit `696dde8`,
MIT, © Open Greek, ver `LICENSE`),
usada no lugar da original pelo `[patch.crates-io]` do `Cargo.toml` da raiz.

- **Alteração:** em `src/kf8.rs`, `build_ncx_nodes` só cria entrada no índice para os
  arquivos que o índice do EPUB cita. O original cria uma por Página.
- **Alteração:** em `src/mobi.rs`, `fit_ld_image` (imagem acima de 128 KB, o limite do leitor) baixa a qualidade JPEG até 7, e não só até 25, antes de reduzir o tamanho; e reduz de 3/4 em 3/4, não pela metade. Com o original, 170 das 209 páginas do Black Jack v01 saíam em 536×724 num Kindle de 1072×1448; assim, quase todas saem inteiras. A original continua guardada no contêiner HD. O teste `screentone_pages_keep_the_screen_size_in_mobi_and_azw3` acusa se ela se perder.
- **Alteração:** em `src/mobi.rs`, `build_mobi_reporting` avisa a cada imagem tratada, para o Tankō mostrar a porcentagem enquanto o MOBI ou o AZW3 é gravado. O teste `progress_keeps_moving_while_the_book_is_written` acusa se ela se perder.
- **Alteração:** em `src/mobi.rs`, `build_book_mobi` deixa as imagens no disco (tipo `Record`) e grava o arquivo registro por registro (`write_palmdb`). O original guarda o Livro inteiro na memória mais de uma vez: um Livro junto de 860 MB chegava a 2,4 GB de RAM, e assim fica em 60 MB, com o mesmo arquivo na saída.
- **Removido:** o programa de linha de comando, os testes, os exemplos e o README.

Para atualizar a biblioteca, copie a versão nova e refaça as alterações. O teste
`the_kindle_index_lists_chapters_and_not_pages` acusa se a do índice se perder.
