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

export type CoreCommand =
  | { type: "add"; sources: string[] }
  | { type: "remove"; id: number }
  | { type: "convertQueue" }
  | { type: "listProfiles" }
  | { type: "selectProfile"; id: string };

/** Os eventos de um Livro na Fila. */
export type BookEvent =
  | { type: "added"; id: number; source: string; title: string }
  | { type: "removed" | "started"; id: number }
  | { type: "progress"; id: number; done: number; total: number }
  | { type: "completed"; id: number; book: string }
  | { type: "failed"; id: number; error: CoreError };

export type CoreEvent =
  | BookEvent
  | { type: "profiles"; profiles: Profile[]; selected: string }
  | { type: "rejected"; error: CoreError };

/** Rejeita só quando o próprio comando não roda; a falha de um Livro é um evento. */
export async function execute(command: CoreCommand, onEvent: (event: CoreEvent) => void) {
  const channel = new Channel<CoreEvent>();
  channel.onmessage = onEvent;
  await invoke("execute", { command, onEvent: channel });
}
