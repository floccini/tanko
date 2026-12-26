/** Todos os textos da interface. Outro idioma é outro arquivo com este formato. */
export const texts = {
  dropTitle: "Solte o mangá aqui",
  dropHint: "CBZ, ZIP, EPUB, PDF escaneado, imagens ou pastas. Cada Fonte vira um Livro para o Kindle.",
  chooseFiles: "Escolher arquivos",
  chooseFolder: "Escolher pasta",
  addFiles: "Adicionar arquivos",
  addFolder: "Adicionar pasta",
  filesDialogTitle: "Escolher CBZ, ZIP, EPUB, PDF ou imagens",
  folderDialogTitle: "Escolher uma pasta de imagens",
  dialogFilter: "CBZ, ZIP, EPUB, PDF e imagens",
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
  failure: {
    window: "A tela do Tankō teve um erro",
    windowHint: "A Fila e as escolhas guardadas continuam salvas. Recarregue para continuar.",
    reload: "Recarregar a tela",
    advanced: "Não consegui abrir o Avançado.",
    edit: "Não consegui abrir os dados deste Livro.",
    preview: "Não consegui abrir o preview deste Livro.",
    retry: "Tentar de novo",
  },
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
  doublePagesOriginal: "O Perfil Original não altera as imagens.",
  choiceNotSaved: "Não consegui guardar esta escolha. Continua valendo a anterior.",
  formatNotSaved: "Não consegui guardar o Formato escolhido para a próxima vez.",
  adjustments: {
    cropMargins: {
      name: "Cortar bordas vazias",
      help: "Tira as margens brancas ou pretas para o desenho ocupar a tela.",
    },
    cropPageNumbers: {
      name: "Cortar números de página",
      help: "Pode cortar algo do desenho que pareça um número solto.",
    },
    contrast: {
      name: "Corrigir o contraste",
      help: "De leve e igual no Livro inteiro, para scans lavados.",
    },
  },
  authorSearch: {
    name: "Procurar autor e capa na internet",
    help: "Envia só o nome da série ao AniList e ao MangaDex, de onde vêm os dados e as capas.",
  },
  searchingCover: "Procurando a capa…",
  preview: {
    open: (name: string) => `Ver o preview de ${name}`,
    title: (name: string) => `Preview: ${name}`,
    close: "Fechar o preview",
    loading: "Preparando as Páginas…",
    measuringLabel: "Conferindo o Livro inteiro",
    measuring: (done: number, total: number) =>
      `Conferindo o Livro inteiro: ${done} de ${total}. Até terminar, o tom ainda pode mudar um pouco.`,
    source: "Na Fonte",
    sourceImage: "A imagem como está na Fonte",
    keepWhole: "Não dividir",
    pages: (count: number) => (count === 1 ? "No Kindle: 1 Página" : `No Kindle: ${count} Páginas`),
    page: (number: number) => `Página ${number} desta imagem`,
    previous: "Imagem anterior",
    next: "Próxima imagem",
    position: "Posição no Livro",
    jump: "Ir para a imagem",
    count: (at: number, total: number) => `Imagem ${at} de ${total}`,
  },
  cable: {
    connected: "Kindle ligado por cabo.",
    send: "Enviar para o Kindle",
    sendAll: "Enviar todos para o Kindle",
    sending: "Enviando. Não desconecte o Kindle.",
    safe: (sent: number) =>
      sent === 0
        ? "Nada foi enviado. Já pode desconectar o Kindle."
        : `${sent === 1 ? "1 Livro enviado" : `${sent} Livros enviados`}. Já pode desconectar o Kindle.`,
    queued: "Esperando para ir ao Kindle",
    sent: "Está no Kindle",
    sentWithoutThumbnail: "Está no Kindle, sem a miniatura da Capa. Converter de novo resolve.",
    skipped: "Pulado: já estava no Kindle",
    progressLabel: (title: string) => `Envio de “${title}” para o Kindle`,
    conflictTitle: "Este Livro já está no Kindle",
    closeQuestion:
      "Há um envio para o Kindle em andamento. Se fechar agora, o Livro não chega ao Kindle.",
    closeCancel: "Continuar enviando",
  },
  calibre: {
    name: "Calibre",
    help: "Escolha a pasta de adição automática para enviar Livros prontos à sua biblioteca. No Calibre, ela é ligada em Preferências > Adicionar livros > Adição automática (Preferences > Adding books > Automatic adding).",
    warning: "O Calibre apaga da pasta o que adiciona: use uma pasta só para isso.",
    choose: "Escolher pasta",
    change: "Trocar pasta",
    forget: "Não usar",
    dialogTitle: "Escolher a pasta de adição automática do Calibre",
    send: "Enviar para o Calibre",
    sendAll: "Enviar todos para o Calibre",
    sending: "Copiando para a pasta do Calibre…",
    sent: "Entregue à pasta do Calibre. Ele adiciona na hora, ou quando for aberto.",
    folderNotFound: (folder: string) =>
      `A pasta do Calibre “${folder}” não existe. Escolha outra em “Avançado”.`,
    folderDenied: (folder: string) =>
      `Sem permissão para gravar em “${folder}”. Escolha outra pasta do Calibre em “Avançado”.`,
  },
  sendToKindle: "Abrir o Send to Kindle",
  sendToKindleTooLarge:
    "Este EPUB passa de 200 MB e a página do Send to Kindle vai recusá-lo. Para copiar por cabo, converta em MOBI.",
  estimate: (parts: number, megabytes: number, unsure: boolean) =>
    `O EPUB ${unsure ? "pode sair" : "vai sair"} em ${parts} Partes: cerca de ${megabytes} MB, e o Send to Kindle aceita até 200 MB por arquivo.`,
  bookParts: (count: number) => `${count} Partes, uma para cada envio`,
  sendToKindleFailed: "Não consegui abrir o navegador. Acesse amazon.com.br/sendtokindle.",
  queue: (count: number) => (count === 1 ? "Fila: 1 Livro" : `Fila: ${count} Livros`),
  emptyQueue: "Fila vazia",
  states: {
    waiting: "Na Fila",
    converting: "Convertendo…",
    done: "Livro pronto",
    failed: "Não foi convertido",
    skipped: "Pulado: o arquivo já existe",
  },
  stages: {
    unpacking: (source: string) => `Descompactando ${source}…`,
    converting: "Convertendo Páginas…",
    writing: (format: string) => `Gravando o ${format}…`,
  },
  percent: (percent: number) => `${percent}%`,
  overall: "Conversão inteira",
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
  incomplete: (count: number) =>
    count === 1
      ? "Livro pronto, com Páginas faltando: 1 imagem ficou de fora"
      : `Livro pronto, com Páginas faltando: ${count} imagens ficaram de fora`,
  images: "Imagens com defeito",
  convertAnyway: "Converter mesmo assim",
  volume: (volume: number) => `Volume ${volume}`,
  shelf: {
    title: (folder: string, count: number) => `“${folder}” tem ${count} arquivos`,
    question: "Como eles entram na Fila?",
    joined: "Um Livro só",
    separate: (count: number) => `${count} Livros separados`,
    chapters: (count: number) => `${count} Capítulos, nesta ordem`,
    online: "A prévia usa as imagens dos arquivos. Uma capa achada na internet chega depois.",
    cancel: "Cancelar",
    confirm: "Adicionar à Fila",
  },
  join: {
    select: (name: string) => `Selecionar “${name}”`,
    button: (count: number) => `Juntar ${count} Livros`,
    selectAll: "Selecionar todos",
    remove: (count: number) => `Remover ${count} da Fila`,
    convert: (count: number) => (count === 1 ? "Converter 1 Livro" : `Converter ${count} Livros`),
    hint: "Marque dois ou mais Livros para juntar em um só.",
    label: (count: number) => `Junção de ${count} Fontes`,
    undo: "Desfazer Junção",
    chapters: "Capítulos",
    help: "Arraste ou use as setas para mudar a ordem. Cada Fonte é um Capítulo.",
    drag: (name: string) => `Arrastar “${name}”`,
    up: (name: string) => `Subir “${name}”`,
    down: (name: string) => `Descer “${name}”`,
    moved: (name: string, position: number) => `“${name}” agora é o Capítulo ${position}.`,
  },
  edit: {
    open: (name: string) => `Editar dados e Capa de “${name}”`,
    title: "Dados e Capa",
    close: "Fechar sem salvar",
    name: "Título",
    series: "Série",
    volume: "Volume",
    author: "Autor",
    help: "No Kindle, o nome do Livro junta série, volume e título.",
    cover: "Capa",
    chooseImage: "Usar uma imagem sua…",
    imageDialogTitle: "Escolher a imagem da Capa",
    images: "Imagens",
    web: "Internet",
    webCover: "Capa da internet",
    webCredit: "Capa da internet: MangaDex.",
    joinedCover: "Aparece a primeira imagem de cada Capítulo. Para outra, use uma imagem sua.",
    singleCover: "Aparece a primeira imagem. Para outra, use uma imagem sua.",
    current: "Atual",
    own: "Sua",
    ownCover: "Sua imagem",
    image: (position: number, name: string) => `Imagem ${position}: ${name}`,
    loading: "Lendo as imagens…",
    noImages: "Não consegui ler as imagens desta Fonte.",
    cancel: "Cancelar",
    save: "Salvar",
  },
  finished: "Conversão concluída",
  finishedWithFailure: "A conversão falhou",
  summary: (done: number, failed: number, skipped: number) =>
    [
      done > 0 && (done === 1 ? "1 Livro pronto" : `${done} Livros prontos`),
      failed > 0 && `${failed} com falha`,
      skipped > 0 && (skipped === 1 ? "1 pulado" : `${skipped} pulados`),
    ]
      .filter(Boolean)
      .join(", ") + ".",
  version: (version: string) => `Versão ${version}`,
  update: {
    downloading: (version: string) => `Baixando a versão ${version}…`,
    ready: (version: string) => `A versão ${version} será instalada quando você fechar o Tankō.`,
  },
  destination: "Os Livros vão para",
  changeFolder: "Mudar pasta",
  defaultFolder: "Usar a padrão",
  destinationDialogTitle: "Escolher a pasta dos Livros",
  conflict: {
    title: "Já existe um arquivo com este nome",
    applyToAll: "Aplicar a todos os próximos",
    replace: "Substituir",
    skip: "Pular",
    keepBoth: "Manter os dois",
  },
  profile: "Perfil",
  convert: "Converter",
  converting: "Convertendo…",
  errors: {
    sourceNotFound: () => "Não achei esta Fonte. Ela pode ter sido movida ou apagada.",
    unsupportedSource: () =>
      "O Tankō não abre este tipo de arquivo. Use CBZ, ZIP, CBR, RAR, CB7, 7z, EPUB, PDF, uma pasta ou imagens JPEG, PNG ou WebP.",
    unreadableSource: () => "Não consegui ler esta Fonte. O arquivo pode estar danificado.",
    passwordProtected: () =>
      "Este arquivo tem senha. Extraia as imagens com a senha e solte a pasta aqui.",
    drmProtected: () =>
      "Este EPUB tem proteção contra cópia (DRM). O Tankō não abre arquivos protegidos.",
    pageNotImage: (page: string) =>
      `O Tankō só abre arquivos em que cada página é uma imagem. A página ${page} não é.`,
    splitArchive: () =>
      "Este arquivo é uma parte de um RAR dividido. Junte as partes extraindo tudo em uma pasta e solte a pasta aqui.",
    noImages: () =>
      "Não há nenhuma imagem JPEG, PNG ou WebP aqui. Confira se escolheu a Fonte certa.",
    unsupportedImage: (name: string) =>
      `A imagem “${name}” é de um tipo não aceito. Converta para JPEG, PNG ou WebP.`,
    corruptImages: (count: number) =>
      count === 1
        ? "1 imagem está corrompida. Nenhum Livro foi gerado."
        : `${count} imagens estão corrompidas. Nenhum Livro foi gerado.`,
    noReadableImages: () => "Nenhuma imagem pôde ser lida. Nenhum Livro foi gerado.",
    folderNotFound: (folder: string) =>
      `A pasta “${folder}” não existe. Conecte o disco ou escolha outra em “Mudar pasta”.`,
    folderDenied: (folder: string) =>
      `Sem permissão para gravar em “${folder}”. Feche o arquivo, se estiver aberto, ou escolha outra pasta.`,
    diskFull: () => "O disco está cheio. Libere espaço e tente de novo.",
    write: () => "Não consegui gravar o arquivo.",
    converter: () => "O conversor falhou ao gerar o Livro.",
    unknownProfile: () => "Este Perfil não existe mais. Escolha outro.",
    noKindle: () => "Não há Kindle ligado. Conecte o cabo e tente de novo.",
    deviceDisconnected: () =>
      "O Kindle foi desconectado e o Livro não foi enviado. Ligue o cabo e envie de novo.",
    deviceFull: () => "O Livro não cabe no Kindle. Libere espaço nele e envie de novo.",
    deviceBusy: () =>
      "Outro programa está usando o Kindle. Ejete o Kindle no gerenciador de arquivos, sem tirar o cabo, e envie de novo.",
    deviceDenied: () =>
      "O sistema não deixou o Tankō abrir o Kindle. Desconecte e conecte o cabo; se continuar, instale o Tankō pelo pacote .deb ou .rpm.",
    deviceLocked: () =>
      "O Kindle não está mostrando os arquivos. Desbloqueie o Kindle, espere alguns segundos e envie de novo.",
    deviceFailed: () =>
      "O Kindle recusou a cópia. Desconecte, conecte o cabo e envie de novo.",
    bookNotFound: () =>
      "Não achei o arquivo do Livro. Ele pode ter sido movido ou apagado.",
    noCalibreFolder: () => "Escolha a pasta do Calibre em “Avançado”.",
    calibreFolderIsDestination: () =>
      "A pasta do Calibre não pode ser a mesma dos Livros: o Calibre apaga o que adiciona. Use pastas diferentes.",
    unexpected: () => "Algo deu errado na conversão.",
  },
  detail: "Detalhe técnico",
};
