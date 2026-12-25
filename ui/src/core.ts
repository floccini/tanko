/** Os comandos e eventos do núcleo, como passam pela casca do Tauri. */
import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreError =
  | { kind: "sourceNotFound" | "unsupportedSource" | "passwordProtected" | "noImages" | "diskFull" }
  | { kind: "unreadableSource" | "write" | "converter"; detail: string }
  | { kind: "unsupportedImage" | "corruptImage"; name: string }
  | { kind: "folderNotFound" | "folderDenied"; folder: string };

export type CoreCommand =
  | { type: "add"; sources: string[] }
  | { type: "remove"; id: number }
  | { type: "convertQueue" }
  | { type: "loadSettings" }
  | { type: "setDestination"; folder: string | null }
  | { type: "resolveConflict"; id: number; choice: Choice; applyToAll: boolean };

export type Choice = "replace" | "skip" | "keepBoth";

export type CoreEvent =
  | { type: "added"; id: number; source: string; title: string }
  | { type: "removed" | "started"; id: number }
  | { type: "progress"; id: number; done: number; total: number }
  | { type: "completed"; id: number; book: string }
  | { type: "failed"; id: number; error: CoreError }
  | { type: "conflict"; id: number; book: string }
  | { type: "skipped"; id: number }
  | { type: "settings"; folder: string; custom: boolean }
  | { type: "rejected"; error: CoreError };

/** Rejeita só quando o próprio comando não roda; a falha de um Livro é um evento. */
export async function execute(command: CoreCommand, onEvent: (event: CoreEvent) => void) {
  const channel = new Channel<CoreEvent>();
  channel.onmessage = onEvent;
  await invoke("execute", { command, onEvent: channel });
}
