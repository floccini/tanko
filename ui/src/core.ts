/** Os eventos do núcleo, como chegam pela casca do Tauri. */
import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreError =
  | { kind: "sourceNotFound" | "unsupportedSource" | "passwordProtected" | "noImages" }
  | { kind: "unreadableSource" | "write" | "converter" | "unexpected"; detail: string }
  | { kind: "unsupportedImage" | "corruptImage" | "unknownProfile"; name: string };

export type Profile = {
  id: string;
  name: string;
  /** Largura e altura; `null` no Perfil "Original". */
  screen: [number, number] | null;
  color: boolean;
  tested: boolean;
};

export type CoreEvent =
  | { type: "started"; title: string }
  | { type: "progress"; done: number; total: number }
  | { type: "completed"; book: string }
  | { type: "failed"; error: CoreError }
  | { type: "profiles"; profiles: Profile[]; selected: string };

async function run(command: string, args: object, onEvent: (event: CoreEvent) => void) {
  const channel = new Channel<CoreEvent>();
  channel.onmessage = onEvent;
  try {
    await invoke(command, { ...args, onEvent: channel });
  } catch (error) {
    onEvent({ type: "failed", error: { kind: "unexpected", detail: String(error) } });
  }
}

export const convert = (source: string, onEvent: (event: CoreEvent) => void) =>
  run("convert", { source }, onEvent);

export const listProfiles = (onEvent: (event: CoreEvent) => void) =>
  run("list_profiles", {}, onEvent);

export const selectProfile = (id: string, onEvent: (event: CoreEvent) => void) =>
  run("select_profile", { id }, onEvent);
