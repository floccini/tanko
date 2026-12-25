/** Todos os textos da interface. Outro idioma é outro arquivo com este formato. */
export const texts = {
  dropTitle: "Solte seus CBZ aqui",
  dropHint: "Cada arquivo vira um Livro para o Kindle.",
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
  choose: "Escolher arquivos",
  chooseMore: "Adicionar",
  dialogTitle: "Escolher arquivos CBZ",
  dialogFilter: "Mangá em CBZ",
  queue: (count: number) => (count === 1 ? "Fila: 1 Livro" : `Fila: ${count} Livros`),
  states: {
    waiting: "Na Fila",
    converting: "Convertendo…",
    done: "Livro pronto",
    failed: "Não foi convertido",
  },
  remove: (title: string) => `Tirar “${title}” da Fila`,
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
    sourceNotFound: () => "Não achei este arquivo. Ele pode ter sido movido ou apagado.",
    unsupportedSource: () => "Por enquanto o Tankō só abre arquivos CBZ.",
    unreadableSource: () => "Não consegui ler este CBZ. Ele pode estar danificado.",
    passwordProtected: () => "Este CBZ tem senha. Extraia e compacte de novo sem senha.",
    noImages: () => "Não há imagens JPEG, PNG ou WebP neste CBZ.",
    unsupportedImage: (name: string) =>
      `A imagem “${name}” é de um tipo não aceito. Use JPEG, PNG ou WebP.`,
    corruptImage: (name: string) => `A imagem “${name}” está corrompida. Nenhum Livro foi gerado.`,
    write: () => "Não consegui gravar o Livro. Confira o espaço em disco e a pasta Documentos.",
    converter: () => "O conversor falhou ao gerar o Livro.",
    unexpected: () => "Algo deu errado na conversão.",
  },
  detail: "Detalhe técnico",
};
