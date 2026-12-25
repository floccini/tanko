import type { CoreError } from "./core";
import { texts } from "./i18n/pt-BR";

/** Na entrega ao Calibre, a pasta que falta não é a dos Livros. */
export function calibreErrorText(error: CoreError) {
  if (error.kind === "folderNotFound") return texts.calibre.folderNotFound(error.folder);
  if (error.kind === "folderDenied") return texts.calibre.folderDenied(error.folder);
  return errorText(error);
}

export function errorText(error: CoreError) {
  if (error.kind === "pageNotImage") return texts.errors.pageNotImage(error.page);
  if ("names" in error) return texts.errors[error.kind](error.names.length);
  if ("name" in error) return texts.errors[error.kind](error.name);
  if ("folder" in error) return texts.errors[error.kind](error.folder);
  return texts.errors[error.kind]();
}
