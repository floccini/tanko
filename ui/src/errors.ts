import type { CoreError } from "./core";
import { texts } from "./i18n/pt-BR";

export function errorText(error: CoreError) {
  if (error.kind === "pageNotImage") return texts.errors.pageNotImage(error.page);
  if ("names" in error) return texts.errors[error.kind](error.names.length);
  if ("name" in error) return texts.errors[error.kind](error.name);
  if ("folder" in error) return texts.errors[error.kind](error.folder);
  return texts.errors[error.kind]();
}
