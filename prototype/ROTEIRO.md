# Roteiro de conferência no Paperwhite (issue #3)

Há um jogo de três arquivos para cada tela, com o mesmo conteúdo: a Capa, as Páginas 1 a 8 e dois Capítulos, da direita para a esquerda. Use só o jogo do seu aparelho.

| Seu Kindle | Como reconhecer | Tela | Zip | Arquivos |
|---|---|---|---|---|
| Paperwhite de 2018 (10ª geração) | 6", porta **micro-USB** | 1072×1448 | `tanko-prototipo-pw10.zip` | `tanko-teste-pw10-*` |
| Paperwhite de 2021 (11ª geração) | 6,8", porta **USB-C** | 1236×1648 | `tanko-prototipo-pw11.zip` | `tanko-teste-pw11-*` |
| Paperwhite 2026 | o mais novo | 1272×1696 (a confirmar) | `tanko-prototipo.zip` | `tanko-teste-mobi.mobi` etc. |

Os títulos na biblioteca são "Teste MOBI - Tankō", "Teste AZW3 - Tankō" e "Teste EPUB - Tankō", com `PW10` ou `PW11` antes do traço nos jogos antigos. O `.mobi` e o `.azw3` vão por USB; o `.epub`, pelo Send to Kindle.

## O que um teste no Paperwhite de 2018 ou 2021 não prova

Ele mostra se o `kindling-mobi` gera Livros que um Kindle abre e lê, mas não substitui o teste no de 2026:

- a resolução real da tela do 2026 e, com ela, margens, sangria e nitidez nele;
- se a Capa aparece na biblioteca do 2026, que é o ponto do ADR 0003;
- o que o 2026 faz com a Página pesada (metade da resolução ou o original);
- zoom por quadro, índice e sair do Livro, que podem mudar com o aparelho e a versão do sistema.

Os ADRs 0002 e 0003 e a issue #3 falam do Paperwhite 2026. Aceitá-los com base no aparelho antigo é uma decisão sua.

## Como passar os arquivos

**MOBI e AZW3, por USB**

1. Ligue o Kindle ao computador com o cabo. Ele aparece no Explorador de Arquivos, como uma unidade ou, nos modelos recentes, como um aparelho.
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
