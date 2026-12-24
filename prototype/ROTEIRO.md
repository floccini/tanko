# Roteiro de conferência no Paperwhite 2026 (issue #3)

São três arquivos com as mesmas imagens: a Capa, as Páginas 1 a 8 e dois Capítulos, da direita para a esquerda.

| Arquivo | Título na biblioteca | Como passar |
|---|---|---|
| `tanko-teste-mobi.mobi` | Teste MOBI - Tankō | USB |
| `tanko-teste-azw3.azw3` | Teste AZW3 - Tankō | USB |
| `tanko-teste-epub.epub` | Teste EPUB - Tankō | Send to Kindle |

## Como passar os arquivos

**MOBI e AZW3, por USB**

1. Ligue o Kindle ao computador com o cabo. Ele aparece no Explorador de Arquivos (nos modelos recentes, como um aparelho, sem letra de unidade).
2. Copie os dois arquivos para a pasta `documents`.
3. Desconecte e espere os dois aparecerem na biblioteca.

**EPUB, pelo Send to Kindle**

1. Abra <https://www.amazon.com/sendtokindle> com a conta do seu Kindle.
2. Envie o `.epub` e marque a opção de adicionar à biblioteca.
3. Com o Kindle no Wi-Fi, espere o Livro chegar (pode levar alguns minutos). Se a Amazon recusar o arquivo, anote a mensagem.

## O que conferir

Anote `ok` ou o que viu. Em "Margens", "Zoom" e "Resolução", um print ajuda muito (toque dois cantos opostos da tela ao mesmo tempo). Os prints ficam no armazenamento do Kindle e podem ser copiados por USB.

| # | Item | Onde | O que esperar | MOBI | AZW3 | EPUB |
|---|---|---|---|---|---|---|
| 1 | Capa na biblioteca | Biblioteca, em grade | O sol com "CAPA", sem quadro cinza. Confira de novo depois de ligar o Wi-Fi | | | |
| 2 | Sentido de leitura | Livro todo | Tocar no lado **esquerdo** avança de 1 para 8 | | | |
| 3 | Margens e corte | Página 1 | Cantos A, B, C e D inteiros e as quatro molduras; anote faixas sobrando | | | |
| 4 | Sangria preta | Página 5 | Preto até as bordas, ou anote onde sobra branco | | | |
| 5 | Nitidez | Página 2 | Listras de 3 e 4 px separadas; texto médio legível; 16 tons distintos | | | |
| 6 | Página pesada | Página 6 | Retícula e texto tão nítidos quanto as outras Páginas (ver nota abaixo) | | | |
| 7 | Zoom por quadro | Página 3 | Anote o que o toque duplo faz e em que ordem anda pelos quadros (1, 2, 3, 4) | | | |
| 8 | Índice | Menu "Ir para" | "Capítulo 1: tela" leva à Página 1 e "Capítulo 2: fluxo" à Página 5 | | | |
| 9 | Páginas em branco | Livro todo | Nenhuma em branco, repetida ou fora de ordem | | | |
| 10 | Resolução da tela | Página 4 | Tamanho em pixels do PNG do print | | | |
| 11 | Sair do Livro | Qualquer Página | O menu aparece e dá para voltar à biblioteca | | | |

**Nota da Página 6:** ela passa de propósito do limite de 128 KB por imagem do `kindling-mobi`. No MOBI e no AZW3 há uma cópia com metade da resolução e, à parte, o original. O que interessa é saber qual das duas o Kindle mostra.

**Nota do índice:** é esperado que o MOBI e o AZW3 listem também uma entrada para cada Página, além dos dois Capítulos.

## Resultado

- Resolução real da tela:
- Formato que deve ser o padrão no USB:
- ADR 0002 (`kindling-mobi`): aceitar / rever
- ADR 0003 (MOBI duplo como padrão): aceitar / rever
