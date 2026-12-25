/** Os comandos e eventos do núcleo, como passam pela casca do Tauri. */
import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreError =
  | { kind:
        | "sourceNotFound"
        | "unsupportedSource"
        | "passwordProtected"
        | "drmProtected"
        | "splitArchive"
        | "noImages"
        | "diskFull"
        | "noKindle"
        | "deviceDisconnected"
        | "deviceFull"
        | "deviceBusy"
        | "deviceDenied"
        | "deviceLocked"
        | "bookNotFound"
        | "noCalibreFolder"
        | "calibreFolderIsDestination";
    }
  | { kind: "unreadableSource" | "write" | "converter" | "deviceFailed"; detail: string }
  | { kind: "unsupportedImage" | "unknownProfile"; name: string }
  | { kind: "pageNotImage"; page: string }
  | { kind: "corruptImages" | "noReadableImages"; names: string[] }
  | { kind: "folderNotFound" | "folderDenied"; folder: string };

export type Profile = {
  id: string;
  name: string;
  /** Largura e altura; `null` no Perfil "Original". */
  screen: [number, number] | null;
  color: boolean;
};

export type Format = "mobi" | "azw3" | "epub";

export type Adjustments = {
  cropMargins: boolean;
  /** Só vale junto do corte das bordas. */
  cropPageNumbers: boolean;
  contrast: boolean;
};

export type ReadingDirection = "rtl" | "ltr";

export type DoublePages = "split" | "rotate" | "splitAndRotate";

export type Settings = {
  format: Format;
  readingDirection: ReadingDirection;
  doublePages: DoublePages;
  adjustments: Adjustments;
  destination: string | null;
  calibreFolder: string | null;
  skipAuthorSearch: boolean;
};

export type Details = { title: string; series: string; volume: number | null; author: string };

export type Info = Details & {
  /** O nome com que o Livro aparece no Kindle. */
  name: string;
  /** A chave da imagem da Fonte escolhida para a Capa. */
  cover: string | null;
  /** Identifica o arquivo do usuário escolhido para a Capa. */
  ownCover: string | null;
  /** A capa achada na internet; sem nenhuma, a Capa é a primeira imagem. */
  webCover: string | null;
  /** As Fontes reunidas, em ordem; vazio quando o Livro não é uma Junção. */
  parts: Part[];
};

export type Part = { id: number; name: string; source: string };

export type ImageRef = { key: string; name: string };

/** De onde vem a Capa. `automatic` é a da internet ou, sem ela, a primeira imagem. */
export type CoverChoice =
  | { from: "automatic" }
  | { from: "page"; image: string }
  | { from: "file"; path: string };

export type SendToKindle = "accepted" | "tooLarge" | null;

/** Uma pasta que daria vários Livros. */
export type Shelf = {
  folder: string;
  /** Os nomes dos Livros, na ordem em que entrariam na Fila. */
  books: string[];
  /** A Junção deles; os Capítulos são posições em `books`. */
  joined: { name: string; chapters: number[] };
};

export type CoreCommand =
  | { type: "restore" | "clearDone" | "detectKindle" }
  | { type: "sendByCable"; ids: number[] }
  | { type: "sendToCalibre"; ids: number[] }
  | { type: "setCalibreFolder"; folder: string | null }
  | { type: "add"; sources: string[]; join?: boolean }
  | { type: "inspect"; sources: string[] }
  | { type: "edit"; id: number; details: Details }
  | { type: "setCover"; id: number; cover: CoverChoice }
  | { type: "join"; ids: number[] }
  | { type: "reorder"; id: number; parts: number[] }
  | { type: "unjoin"; id: number }
  | { type: "setKeepWhole"; id: number; image: string; keepWhole: boolean }
  | { type: "listImages"; id: number }
  | { type: "previewImage"; id: number; image: string; session: number }
  | { type: "measurePreview"; id: number; session: number }
  | { type: "closePreview"; session: number }
  | { type: "thumbnail"; id: number; cover: CoverChoice | null }
  | { type: "remove"; id: number }
  | { type: "locate"; id: number; sources: string[] }
  | { type: "estimateEpub"; id: number }
  | { type: "convertAnyway"; id: number; format: Format }
  | { type: "convertQueue"; format: Format }
  | { type: "convertSelected"; ids: number[]; format: Format }
  | { type: "loadSettings" }
  | { type: "setFormat"; format: Format }
  | { type: "setReadingDirection"; direction: ReadingDirection }
  | { type: "setDoublePages"; doublePages: DoublePages }
  | { type: "setAdjustments"; adjustments: Adjustments }
  | { type: "setAuthorSearch"; enabled: boolean }
  | { type: "setDestination"; folder: string | null }
  | { type: "resolveConflict"; id: number; choice: Choice; applyToAll: boolean }
  | { type: "listProfiles" }
  | { type: "selectProfile"; id: string };

export type Choice = "replace" | "skip" | "keepBoth";

export type Stage =
  | { name: "unpacking"; source: string }
  | { name: "converting" }
  | { name: "writing"; format: Format };

/** Os eventos de um Livro na Fila. */
export type BookEvent =
  | ({ type: "added" | "located"; id: number; source: string } & Info)
  | ({ type: "edited"; id: number } & Info)
  | ({ type: "joined"; id: number; replaces: number[]; source: string } & Info)
  | { type: "unjoined"; id: number; books: ({ id: number; source: string } & Info)[] }
  | { type: "removed" | "waiting" | "started"; id: number }
  | { type: "coverSearch"; id: number; active: boolean }
  | { type: "progress"; id: number; stage: Stage; percent: number }
  | {
      type: "completed";
      id: number;
      book: string;
      /** Os arquivos quando o Livro saiu em Partes; `book` é o primeiro. */
      bookParts: string[];
      sendToKindle: SendToKindle;
      missing: string[];
    }
  | { type: "failed"; id: number; error: CoreError }
  | { type: "skipped"; id: number };

/** O tamanho previsto do EPUB, e em quantas Partes ele deve sair. */
export type Estimate = { bytes: number; parts: number; unsure: boolean };

/** As respostas sobre as imagens de uma Fonte, que não mudam a Fila. */
type PreviewEvent =
  | { type: "images"; id: number; images: ImageRef[] }
  | { type: "thumbnail"; id: number; cover: CoverChoice | null; jpeg: string }
  | { type: "previewFailed"; id: number; cover: CoverChoice | null; error: CoreError }
  | { type: "epubEstimate"; id: number; estimate: Estimate | null }
  | {
      type: "preview";
      id: number;
      image: string;
      original: string;
      mime: string;
      pages: string[];
      /** `null` quando "Não dividir" não vale para a imagem. */
      keepWhole: boolean | null;
      exact: boolean;
    }
  | { type: "imagePreviewFailed"; id: number; image: string; error: CoreError }
  | { type: "measuring"; id: number; done: number; total: number }
  | { type: "measured"; id: number };

/** Os eventos do envio por cabo, que não mudam a Fila. */
export type CableEvent =
  | { type: "sending"; id: number; done: number; total: number }
  | { type: "sent"; id: number; cover: boolean }
  | { type: "sendSkipped"; id: number }
  | { type: "sendFailed"; id: number; error: CoreError }
  | { type: "sendFinished"; sent: number; connected: boolean };

/** Os eventos da entrega ao Calibre, que também não mudam a Fila. */
export type CalibreEvent =
  | { type: "calibreSent"; id: number }
  | { type: "calibreFailed"; id: number; error: CoreError }
  | { type: "calibreFinished"; sent: number };

export type CoreEvent =
  | BookEvent
  | CableEvent
  | CalibreEvent
  | { type: "inspected"; folders: Shelf[] }
  | { type: "shelfCover"; folder: string; book: number; jpeg: string | null }
  | { type: "kindle"; connected: boolean }
  | { type: "deviceConflict"; id: number; book: string }
  | PreviewEvent
  | { type: "overall"; percent: number }
  | { type: "savedDataDamaged" }
  | { type: "notSaved"; error: CoreError }
  | { type: "conflict"; id: number; book: string }
  | { type: "settings"; settings: Settings; folder: string }
  | { type: "settingsNotSaved"; error: CoreError }
  | { type: "profiles"; profiles: Profile[]; selected: string }
  | { type: "rejected"; error: CoreError };

export const openSendToKindle = () => invoke<void>("open_send_to_kindle");

/**
 * Só termina depois de `onEvent` receber todos os eventos. O Tauri entrega os
 * grandes, como os que levam imagens, por outro caminho, e a resposta do comando
 * pode chegar antes deles.
 *
 * Rejeita só quando o próprio comando não roda; a falha de um Livro é um evento.
 */
export async function execute(command: CoreCommand, onEvent: (event: CoreEvent) => void) {
  const channel = new Channel<CoreEvent>();
  let received = 0;
  let sent: number | undefined;
  let arrived = () => {};
  const all = new Promise<void>((resolve) => (arrived = resolve));
  channel.onmessage = (event) => {
    try {
      onEvent(event);
    } finally {
      received += 1;
      if (received === sent) arrived();
    }
  };
  sent = await invoke<number>("execute", { command, onEvent: channel });
  if (received < sent) await all;
}

/** Um comando com uma só resposta. */
function ask(command: CoreCommand) {
  return new Promise<CoreEvent>((resolve, reject) => {
    execute(command, resolve).catch(reject);
  });
}

/** A miniatura como URL; `null` se a imagem não pôde ser lida. */
export async function thumbnail(id: number, cover: CoverChoice | null) {
  const answer = await ask({ type: "thumbnail", id, cover });
  return answer.type === "thumbnail" ? `data:image/jpeg;base64,${answer.jpeg}` : null;
}

export async function listImages(id: number) {
  const answer = await ask({ type: "listImages", id });
  return answer.type === "images" ? answer.images : null;
}

export async function estimateEpub(id: number) {
  const answer = await ask({ type: "estimateEpub", id });
  return answer.type === "epubEstimate" ? answer.estimate : null;
}

/** Mostra uma notificação do sistema. */
export async function notify(title: string, body: string) {
  await invoke("notify", { title, body });
}

/** Se há um Kindle ligado por cabo. */
export async function detectKindle() {
  const answer = await ask({ type: "detectKindle" });
  return answer.type === "kindle" && answer.connected;
}

/** Só estes o Kindle abre quando copiados por cabo. */
export const goesByCable = (book: string) => /\.(mobi|azw3)$/i.test(book);

/** Mostra o arquivo do Livro na pasta dele. */
export async function showBook(book: string) {
  await invoke("show_book", { book });
}

export type UpdateNotice = { type: "downloading" | "ready"; version: string } | { type: "failed" };

/** Procura uma versão nova e a baixa; a instalação acontece quando o app fecha. */
export async function checkUpdate(onNotice: (notice: UpdateNotice) => void) {
  const channel = new Channel<UpdateNotice>();
  channel.onmessage = onNotice;
  await invoke("check_update", { onNotice: channel });
}
