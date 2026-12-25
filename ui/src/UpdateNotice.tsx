import { useEffect, useState } from "react";

import { checkUpdate, type UpdateNotice as Notice } from "./core";
import { texts } from "./i18n/pt-BR";

/** O aviso discreto do rodapé. Sem versão nova, ou se algo falhar, não mostra nada. */
export function UpdateNotice() {
  const [notice, setNotice] = useState<Notice | null>(null);

  useEffect(() => {
    checkUpdate(setNotice).catch(() => {});
  }, []);

  return (
    <p aria-live="polite" className="text-xs text-muted empty:hidden">
      {notice && notice.type !== "failed" && texts.update[notice.type](notice.version)}
    </p>
  );
}
