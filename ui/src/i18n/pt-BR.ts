/** Todos os textos da interface. Outro idioma é outro arquivo com este formato. */
export const texts = {
  dropTitle: "Solte seus CBZ aqui",
  dropHint: "Cada arquivo vira um Livro em MOBI para o Kindle.",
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
    skipped: "Pulado: o arquivo já existe",
  },
  remove: (title: string) => `Tirar “${title}” da Fila`,
  progressLabel: (title: string) => `Progresso de “${title}”`,
  summary: (done: number, failed: number, skipped: number) =>
    [
      done > 0 && (done === 1 ? "1 Livro pronto" : `${done} Livros prontos`),
      failed > 0 && `${failed} com falha`,
      skipped > 0 && (skipped === 1 ? "1 pulado" : `${skipped} pulados`),
    ]
      .filter(Boolean)
      .join(", ") + ".",
  destination: "Os Livros vão para",
  changeFolder: "Mudar pasta",
  defaultFolder: "Usar a padrão",
  folderDialogTitle: "Escolher a pasta dos Livros",
  conflict: {
    title: "Já existe um arquivo com este nome",
    applyToAll: "Aplicar a todos os próximos",
    replace: "Substituir",
    skip: "Pular",
    keepBoth: "Manter os dois",
  },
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
    folderNotFound: (folder: string) =>
      `A pasta “${folder}” não existe. Conecte o disco ou escolha outra em “Mudar pasta”.`,
    folderDenied: (folder: string) =>
      `Sem permissão para gravar em “${folder}”. Feche o arquivo, se estiver aberto, ou escolha outra pasta.`,
    diskFull: () => "O disco está cheio. Libere espaço e tente de novo.",
    write: () => "Não consegui gravar o arquivo.",
    converter: () => "O conversor falhou ao gerar o Livro.",
    unexpected: () => "Algo deu errado na conversão.",
  },
  detail: "Detalhe técnico",
};
