# Tankō

Conversão de mangás e HQs, feitos de imagens, em livros prontos para ler no Kindle.

## Language

### Conteúdo

**Fonte**:
Um arquivo ou pasta de imagens que o usuário entrega ao app. Nunca é modificada. Uma pasta que guarda CBZ, ZIP, CBR, RAR, CB7, 7z, EPUB ou PDF não é uma Fonte: cada arquivo dentro dela é.
_Avoid_: Input, original, arquivo de entrada

**Livro**:
A unidade que aparece na biblioteca do Kindle. Cada Fonte gera um Livro, a menos que o usuário peça uma Junção.
_Avoid_: Volume, documento, ebook

**Capítulo**:
Uma divisão de um Livro que aparece no índice; vem de uma subpasta da Fonte ou, em uma Junção, de cada Fonte reunida.
_Avoid_: Seção, parte

**Junção**:
A reunião de várias Fontes em um único Livro, sempre pedida explicitamente pelo usuário.
_Avoid_: Merge, combinar, volume

**Parte**:
Um dos arquivos em que um Livro é dividido por ser grande demais para o Destino, identificado como "(1/3)".
_Avoid_: Volume, capítulo, split

**Capa**:
A imagem que representa o Livro na biblioteca do Kindle; por padrão, a capa do volume achada na internet ou, sem ela, a primeira imagem da Fonte.
_Avoid_: Thumbnail, miniatura

**Página**:
Uma tela de leitura do Livro. Uma imagem da Fonte pode dar origem a mais de uma Página.
_Avoid_: Imagem, folha

**Página dupla**:
Uma imagem da Fonte que contém duas páginas lado a lado. O app reconhece como tal a imagem mais larga que alta, a não ser que a maioria das imagens do Livro seja assim: aí o Livro é em paisagem, e cada imagem é uma Página inteira, girada.
_Avoid_: Spread, página larga

**Sentido de leitura**:
A ordem em que as Páginas avançam: da direita para a esquerda (mangá, o padrão) ou da esquerda para a direita (HQ ocidental).
_Avoid_: Modo mangá, direção, RTL

### Conversão e entrega

**Fila**:
Os Livros à espera de conversão, cujos título, série, volume e Capa ainda podem ser corrigidos. Permanece entre uma sessão e outra.
_Avoid_: Lista, lote, batch

**Concluídos**:
Os Livros já convertidos, mantidos à parte da Fila entre uma sessão e outra.
_Avoid_: Histórico, prontos, finalizados

**Perfil**:
As características de um modelo de aparelho que determinam como as Páginas são tratadas. O Perfil "Original" mantém as imagens intactas.
_Avoid_: Dispositivo, preset, modelo

**Formato**:
O tipo de arquivo em que um Livro é gravado: AZW3, MOBI ou EPUB.
_Avoid_: Saída, extensão

**MOBI**:
O Formato que reúne, em um só arquivo, a versão antiga e a moderna (KF8) do Livro. Nunca significa apenas a versão antiga.
_Avoid_: MOBI clássico, MOBI duplo, KF7

**Destino**:
Para onde o Livro vai depois de convertido: uma pasta, o Kindle por USB ou o Send to Kindle.
_Avoid_: Export, saída, envio
