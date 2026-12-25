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
  advanced: "Avançado",
  readingDirection: "Sentido de leitura",
  readingDirections: {
    rtl: { name: "Da direita para a esquerda", help: "Mangá." },
    ltr: { name: "Da esquerda para a direita", help: "HQ ocidental." },
  },
  doublePages: "Páginas duplas",
  doublePagesOptions: {
    split: { name: "Dividir ao meio", help: "Cada metade vira uma Página, na ordem de leitura." },
    rotate: { name: "Girar a imagem inteira", help: "Vire o Kindle de lado para ler." },
    splitAndRotate: {
      name: "Metades e inteira girada",
      help: "As duas metades e, em seguida, a imagem inteira de lado.",
    },
  },
  doublePagesOriginal: "O Perfil Original não divide nem gira as imagens.",
  choiceNotSaved: "Não consegui guardar esta escolha. Continua valendo a anterior.",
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
  progressLabel: (title: string) => `Progresso de “${title}”`,
  summary: (done: number, failed: number) =>
    [
      done > 0 && (done === 1 ? "1 Livro pronto" : `${done} Livros prontos`),
      failed > 0 && `${failed} com falha`,
    ]
      .filter(Boolean)
      .join(", ") + ".",
  destination: "Os Livros vão para a pasta Tankō, em Documentos.",
  profile: "Perfil",
  untested: "não testado",
  untestedHint: "Este Perfil ainda não foi conferido no aparelho.",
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
    unknownProfile: () => "Este Perfil não existe mais. Escolha outro.",
    unexpected: () => "Algo deu errado na conversão.",
  },
  detail: "Detalhe técnico",
};
