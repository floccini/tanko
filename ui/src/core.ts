/** Os comandos e eventos do núcleo, como passam pela casca do Tauri. */
import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreError =
  | { kind: "sourceNotFound" | "unsupportedSource" | "passwordProtected" | "noImages" }
  | { kind: "unreadableSource" | "write" | "converter"; detail: string }
  | { kind: "unsupportedImage" | "corruptImage"; name: string };

export type Format = "mobi" | "azw3" | "epub";

export type SendToKindle = "accepted" | "tooLarge" | null;

export type CoreCommand =
  | { type: "restore" | "clearDone" }
  | { type: "add"; sources: string[] }
  | { type: "remove"; id: number }
  | { type: "locate"; id: number; sources: string[] }
  | { type: "convertQueue"; format: Format }
  | { type: "loadSettings" }
  | { type: "setFormat"; format: Format };

/** Os eventos de um Livro da Fila. */
export type BookEvent =
  | { type: "added" | "located"; id: number; source: string; title: string }
  | { type: "removed" | "started"; id: number }
  | { type: "progress"; id: number; done: number; total: number }
  | { type: "completed"; id: number; book: string; sendToKindle: SendToKindle }
  | { type: "failed"; id: number; error: CoreError };

export type CoreEvent =
  | BookEvent
  | { type: "savedDataDamaged" }
  | { type: "notSaved"; error: CoreError }
  | { type: "settings"; settings: { format: Format } }
  | { type: "settingsNotSaved"; error: CoreError };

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
