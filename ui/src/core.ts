/** Os eventos do núcleo, como chegam pela casca do Tauri. */
import { Channel, invoke } from "@tauri-apps/api/core";

export type CoreError =
  | { kind: "sourceNotFound" | "unsupportedSource" | "passwordProtected" | "noImages" }
  | { kind: "unreadableSource" | "write" | "converter" | "unexpected"; detail: string }
  | { kind: "unsupportedImage" | "corruptImage"; name: string };

export type Format = "mobi" | "azw3" | "epub";

export type Settings = { format: Format };

export type CoreEvent =
  | { type: "started"; title: string }
  | { type: "progress"; done: number; total: number }
  | { type: "completed"; book: string; sendToKindle: "accepted" | "tooLarge" | null }
  | { type: "failed"; error: CoreError };

export const loadSettings = () => invoke<Settings>("load_settings");

export const setFormat = (format: Format) => invoke<Settings>("set_format", { format });

export const openSendToKindle = () => invoke<void>("open_send_to_kindle");

export async function convert(
  source: string,
  format: Format,
  onEvent: (event: CoreEvent) => void,
) {
  const channel = new Channel<CoreEvent>();
  channel.onmessage = onEvent;
  try {
    await invoke("convert", { source, format, onEvent: channel });
  } catch (error) {
    onEvent({ type: "failed", error: { kind: "unexpected", detail: String(error) } });
  }
}
