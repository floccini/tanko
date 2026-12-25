/** Os comandos e eventos do núcleo, como passam pela casca do Tauri. */
import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreError =
  | { kind: "sourceNotFound" | "unsupportedSource" | "passwordProtected" | "noImages" }
  | { kind: "unreadableSource" | "write" | "converter"; detail: string }
  | { kind: "unsupportedImage" | "corruptImage" | "unknownProfile"; name: string };

export type Profile = {
  id: string;
  name: string;
  /** Largura e altura; `null` no Perfil "Original". */
  screen: [number, number] | null;
  color: boolean;
  tested: boolean;
};

export type Format = "mobi" | "azw3" | "epub";

export type ReadingDirection = "rtl" | "ltr";

export type DoublePages = "split" | "rotate" | "splitAndRotate";

export type Settings = {
  format: Format;
  readingDirection: ReadingDirection;
  doublePages: DoublePages;
};

export type SendToKindle = "accepted" | "tooLarge" | null;

export type CoreCommand =
  | { type: "add"; sources: string[] }
  | { type: "remove"; id: number }
  | { type: "convertQueue"; format: Format }
  | { type: "loadSettings" }
  | { type: "setFormat"; format: Format }
  | { type: "setReadingDirection"; direction: ReadingDirection }
  | { type: "setDoublePages"; doublePages: DoublePages }
  | { type: "listProfiles" }
  | { type: "selectProfile"; id: string };

/** Os eventos de um Livro na Fila. */
export type BookEvent =
  | { type: "added"; id: number; source: string; title: string }
  | { type: "removed" | "started"; id: number }
  | { type: "progress"; id: number; done: number; total: number }
  | { type: "completed"; id: number; book: string; sendToKindle: SendToKindle }
  | { type: "failed"; id: number; error: CoreError };

export type CoreEvent =
  | BookEvent
  | { type: "settings"; settings: Settings }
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
