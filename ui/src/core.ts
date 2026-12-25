/** Os comandos e eventos do núcleo, como passam pela casca do Tauri. */
import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreError =
  | { kind: "sourceNotFound" | "unsupportedSource" | "passwordProtected" | "noImages" }
  | { kind: "unreadableSource" | "write" | "converter"; detail: string }
  | { kind: "unsupportedImage" | "corruptImage"; name: string };

export type CoreCommand =
  | { type: "restore" | "clearDone" | "convertQueue" }
  | { type: "add"; sources: string[] }
  | { type: "remove"; id: number }
  | { type: "locate"; id: number; sources: string[] };

export type CoreEvent =
  | { type: "added" | "located"; id: number; source: string; title: string }
  | { type: "removed" | "started"; id: number }
  | { type: "progress"; id: number; done: number; total: number }
  | { type: "completed"; id: number; book: string }
  | { type: "failed"; id: number; error: CoreError }
  | { type: "savedDataDamaged" }
  | { type: "notSaved"; error: CoreError };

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
