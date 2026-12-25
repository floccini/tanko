/** Os comandos e eventos do núcleo, como passam pela casca do Tauri. */
import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreError =
  | { kind: "sourceNotFound" | "unsupportedSource" | "passwordProtected" | "noImages" | "diskFull" }
  | { kind: "unreadableSource" | "write" | "converter"; detail: string }
  | { kind: "unsupportedImage" | "unknownProfile"; name: string }
  | { kind: "corruptImages" | "noReadableImages"; names: string[] }
  | { kind: "folderNotFound" | "folderDenied"; folder: string };

export type Profile = {
  id: string;
  name: string;
  /** Largura e altura; `null` no Perfil "Original". */
  screen: [number, number] | null;
  color: boolean;
  tested: boolean;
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
};

export type SendToKindle = "accepted" | "tooLarge" | null;

export type CoreCommand =
  | { type: "restore" | "clearDone" }
  | { type: "add"; sources: string[] }
  | { type: "remove"; id: number }
  | { type: "locate"; id: number; sources: string[] }
  | { type: "convertAnyway"; id: number; format: Format }
  | { type: "convertQueue"; format: Format }
  | { type: "loadSettings" }
  | { type: "setFormat"; format: Format }
  | { type: "setReadingDirection"; direction: ReadingDirection }
  | { type: "setDoublePages"; doublePages: DoublePages }
  | { type: "setAdjustments"; adjustments: Adjustments }
  | { type: "setDestination"; folder: string | null }
  | { type: "resolveConflict"; id: number; choice: Choice; applyToAll: boolean }
  | { type: "listProfiles" }
  | { type: "selectProfile"; id: string };

export type Choice = "replace" | "skip" | "keepBoth";

/** Os eventos de um Livro na Fila. */
export type BookEvent =
  | { type: "added" | "located"; id: number; source: string; title: string }
  | { type: "removed" | "waiting" | "started"; id: number }
  | { type: "progress"; id: number; done: number; total: number }
  | {
      type: "completed";
      id: number;
      book: string;
      sendToKindle: SendToKindle;
      missing: string[];
    }
  | { type: "failed"; id: number; error: CoreError }
  | { type: "skipped"; id: number };

export type CoreEvent =
  | BookEvent
  | { type: "savedDataDamaged" }
  | { type: "notSaved"; error: CoreError }
  | { type: "conflict"; id: number; book: string }
  | { type: "settings"; settings: Settings; folder: string }
  | { type: "settingsNotSaved"; error: CoreError }
  | { type: "profiles"; profiles: Profile[]; selected: string }
  | { type: "rejected"; error: CoreError };

export const openSendToKindle = () => invoke<void>("open_send_to_kindle");

/** Rejeita só quando o próprio comando não roda; a falha de um Livro é um evento. */
export async function execute(command: CoreCommand, onEvent: (event: CoreEvent) => void) {
  const channel = new Channel<CoreEvent>();
  channel.onmessage = onEvent;
  await invoke("execute", { command, onEvent: channel });
}

/** Mostra o arquivo do Livro na pasta dele. */
export async function showBook(book: string) {
  await invoke("show_book", { book });
}
