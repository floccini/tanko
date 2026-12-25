/** Todos os textos da interface. Outro idioma é outro arquivo com este formato. */
export const texts = {
  dropTitle: "Solte o mangá aqui",
  dropHint: "CBZ, ZIP, imagens ou pastas. Cada Fonte vira um Livro para o Kindle.",
  chooseFiles: "Escolher arquivos",
  chooseFolder: "Escolher pasta",
  addFiles: "Adicionar arquivos",
  addFolder: "Adicionar pasta",
  filesDialogTitle: "Escolher CBZ, ZIP ou imagens",
  folderDialogTitle: "Escolher uma pasta de imagens",
  dialogFilter: "CBZ, ZIP e imagens",
  formatLabel: "Formato",
  formats: {
    mobi: { name: "MOBI", help: "Para copiar para o Kindle pelo cabo USB." },
    azw3: {
      name: "AZW3",
      help: "Também por cabo USB. Se a Capa não aparecer no Kindle, use MOBI.",
    },
    epub: { name: "EPUB", help: "Para enviar sem cabo, pela página do Send to Kindle." },
  },
  formatNotSaved: "Não consegui guardar o Formato escolhido para a próxima vez.",
  sendToKindle: "Abrir o Send to Kindle",
  sendToKindleTooLarge:
    "Este EPUB passa de 200 MB e a página do Send to Kindle vai recusá-lo. Para copiar por cabo, converta em MOBI.",
  sendToKindleFailed: "Não consegui abrir o navegador. Acesse amazon.com.br/sendtokindle.",
  queue: (count: number) => (count === 1 ? "Fila: 1 Livro" : `Fila: ${count} Livros`),
  states: {
    waiting: "Na Fila",
    converting: "Convertendo…",
    done: "Livro pronto",
    failed: "Não foi convertido",
  },
  remove: (title: string) => `Tirar “${title}” da Fila`,
  clear: (title: string) => `Limpar “${title}” dos Concluídos (o arquivo fica)`,
  done: (count: number) => `Concluídos (${count})`,
  clearAll: "Limpar tudo",
  showBook: "Abrir pasta",
  sourceMissing: "Fonte não encontrada",
  locateFile: "Localizar arquivo",
  locateFolder: "Localizar pasta",
  removeMissing: "Remover",
  locateTitle: (title: string) => `Onde está “${title}” agora?`,
  closeTitle: "Fechar o Tankō?",
  closeQuestion:
    "Há uma conversão em andamento. Se fechar agora, o Livro volta para a Fila e terá de ser convertido de novo.",
  closeConfirm: "Fechar",
  closeCancel: "Continuar convertendo",
  notSaved: "Não consegui salvar a Fila. Ela pode voltar diferente quando o Tankō for reaberto.",
  damaged: "Parte da Fila salva estava danificada e não voltou. Nenhum arquivo foi apagado.",
  showFailed: "Não achei o Livro. Ele pode ter sido movido ou apagado.",
  progressLabel: (title: string) => `Progresso de “${title}”`,
  summary: (done: number, failed: number) =>
    [
      done > 0 && (done === 1 ? "1 Livro pronto" : `${done} Livros prontos`),
      failed > 0 && `${failed} com falha`,
    ]
      .filter(Boolean)
      .join(", ") + ".",
  destination: "Os Livros vão para a pasta Tankō, em Documentos.",
  convert: "Converter",
  converting: "Convertendo…",
  errors: {
    sourceNotFound: () => "Não achei esta Fonte. Ela pode ter sido movida ou apagada.",
    unsupportedSource: () =>
      "O Tankō não abre este tipo de arquivo. Use CBZ, ZIP, uma pasta ou imagens JPEG, PNG ou WebP.",
    unreadableSource: () => "Não consegui ler esta Fonte. O arquivo pode estar danificado.",
    passwordProtected: () =>
      "Este arquivo tem senha. Extraia as imagens com a senha e solte a pasta aqui.",
    noImages: () =>
      "Não há nenhuma imagem JPEG, PNG ou WebP aqui. Confira se escolheu a Fonte certa.",
    unsupportedImage: (name: string) =>
      `A imagem “${name}” é de um tipo não aceito. Converta para JPEG, PNG ou WebP.`,
    corruptImage: (name: string) => `A imagem “${name}” está corrompida. Nenhum Livro foi gerado.`,
    write: () => "Não consegui gravar o Livro. Confira o espaço em disco e a pasta Documentos.",
    converter: () => "O conversor falhou ao gerar o Livro.",
    unexpected: () => "Algo deu errado na conversão.",
  },
  detail: "Detalhe técnico",
};
