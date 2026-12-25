import type { CoreError } from "./core";
import { texts } from "./i18n/pt-BR";

export function errorText(error: CoreError) {
  if ("name" in error) return texts.errors[error.kind](error.name);
  if ("folder" in error) return texts.errors[error.kind](error.folder);
  return texts.errors[error.kind]();
}
