import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState } from "react";

import { texts } from "./i18n/pt-BR";

/** A versão do app em execução, no canto da janela. */
export function AppVersion() {
  const [version, setVersion] = useState<string | null>(null);

  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch(() => {});
  }, []);

  return version && <p className="ml-auto text-xs text-muted">{texts.version(version)}</p>;
}
