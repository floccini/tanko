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
  },
  remove: (title: string) => `Tirar “${title}” da Fila`,
  clear: (title: string) => `Limpar “${title}” dos Concluídos (o arquivo fica)`,
  done: (count: number) => `Concluídos (${count})`,
  clearAll: "Limpar tudo",
  showBook: "Abrir pasta",
  sourceMissing: "Fonte não encontrada",
  locate: "Localizar",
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
