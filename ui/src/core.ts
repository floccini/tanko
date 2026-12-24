/** Os eventos do núcleo, como chegam pela casca do Tauri. */
import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreError =
  | { kind: "sourceNotFound" | "unsupportedSource" | "passwordProtected" | "noImages" }
  | { kind: "unreadableSource" | "write" | "converter" | "unexpected"; detail: string }
  | { kind: "unsupportedImage" | "corruptImage"; name: string };

export type CoreEvent =
  | { type: "started"; title: string }
  | { type: "progress"; done: number; total: number }
  | { type: "completed"; book: string }
  | { type: "failed"; error: CoreError };

/** A Fonte é montada pelo núcleo; a tela só a devolve para converter. */
export type FoundSource = { title: string; folder: boolean; source: Source };

export type Source = { kind: "path"; path: string } | { kind: "images"; paths: string[] };

/** Separa em Fontes o que foi solto ou escolhido de uma vez. */
export function groupSources(paths: string[]) {
  return invoke<FoundSource[]>("group_sources", { paths });
}

export async function convert(source: Source, onEvent: (event: CoreEvent) => void) {
  const channel = new Channel<CoreEvent>();
  channel.onmessage = onEvent;
  try {
    await invoke("convert", { source, onEvent: channel });
  } catch (error) {
    onEvent({ type: "failed", error: { kind: "unexpected", detail: String(error) } });
  }
}
