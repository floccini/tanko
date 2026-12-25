/** Os comandos e eventos do núcleo, como passam pela casca do Tauri. */
import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreError =
  | { kind: "sourceNotFound" | "unsupportedSource" | "passwordProtected" | "noImages" }
  | { kind: "unreadableSource" | "write" | "converter"; detail: string }
  | { kind: "unsupportedImage"; name: string }
  | { kind: "corruptImages" | "noReadableImages"; names: string[] };

export type Format = "mobi" | "azw3" | "epub";

export type SendToKindle = "accepted" | "tooLarge" | null;

export type CoreCommand =
  | { type: "add"; sources: string[] }
  | { type: "remove"; id: number }
  | { type: "convertAnyway"; id: number; format: Format }
  | { type: "convertQueue"; format: Format }
  | { type: "loadSettings" }
  | { type: "setFormat"; format: Format };

/** Os eventos de um Livro da Fila. */
export type BookEvent =
  | { type: "added"; id: number; source: string; title: string }
  | { type: "removed" | "waiting" | "started"; id: number }
  | { type: "progress"; id: number; done: number; total: number }
  | {
      type: "completed";
      id: number;
      book: string;
      sendToKindle: SendToKindle;
      missing: string[];
    }
  | { type: "failed"; id: number; error: CoreError };

export type CoreEvent =
  | BookEvent
  | { type: "settings"; settings: { format: Format } }
  | { type: "settingsNotSaved"; error: CoreError };

export const openSendToKindle = () => invoke<void>("open_send_to_kindle");

/** Rejeita só quando o próprio comando não roda; a falha de um Livro é um evento. */
export async function execute(command: CoreCommand, onEvent: (event: CoreEvent) => void) {
  const channel = new Channel<CoreEvent>();
  channel.onmessage = onEvent;
  await invoke("execute", { command, onEvent: channel });
}
