/** Todos os textos da interface. Outro idioma é outro arquivo com este formato. */
export const texts = {
  dropTitle: "Solte o mangá aqui",
  dropHint: "CBZ, ZIP, imagens ou pastas. O Tankō gera um Livro em MOBI para o Kindle.",
  chooseFiles: "Escolher arquivos",
  chooseFolder: "Escolher pasta",
  filesDialogTitle: "Escolher um CBZ, um ZIP ou imagens",
  folderDialogTitle: "Escolher uma pasta de imagens",
  dialogFilter: "CBZ, ZIP e imagens",
  imageCount: (count: number) => `${count} imagens`,
  onlyOne: "Por enquanto é um Livro de cada vez. Fiquei com o primeiro.",
  destination: "O Livro vai para a pasta Tankō, em Documentos.",
  convert: "Converter",
  converting: "Convertendo…",
  progressLabel: "Progresso da conversão",
  done: "Livro pronto",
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
