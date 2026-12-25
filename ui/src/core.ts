/** Os comandos e eventos do núcleo, como passam pela casca do Tauri. */
import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreError =
  | { kind: "sourceNotFound" | "unsupportedSource" | "passwordProtected" | "noImages" }
  | { kind: "unreadableSource" | "write" | "converter"; detail: string }
  | { kind: "unsupportedImage"; name: string }
  | { kind: "corruptImages" | "noReadableImages"; names: string[] };

export type CoreCommand =
  | { type: "add"; sources: string[] }
  | { type: "remove" | "convertAnyway"; id: number }
  | { type: "convertQueue" };

export type CoreEvent =
  | { type: "added"; id: number; source: string; title: string }
  | { type: "removed" | "waiting" | "started"; id: number }
  | { type: "progress"; id: number; done: number; total: number }
  | { type: "completed"; id: number; book: string; missing: string[] }
  | { type: "failed"; id: number; error: CoreError };

/** Rejeita só quando o próprio comando não roda; a falha de um Livro é um evento. */
export async function execute(command: CoreCommand, onEvent: (event: CoreEvent) => void) {
  const channel = new Channel<CoreEvent>();
  channel.onmessage = onEvent;
  await invoke("execute", { command, onEvent: channel });
}
