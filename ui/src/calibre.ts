/** A entrega ao Calibre como a tela a vê: em que pé está cada Livro. */
import { useCallback, useState } from "react";

import type { CalibreEvent, CoreError } from "./core";

export type CalibreState =
  | { step: "sending" }
  | { step: "sent" }
  | { step: "failed"; error: CoreError };

export function useCalibre() {
  const [states, setStates] = useState<Record<number, CalibreState>>({});
  const [sending, setSending] = useState(false);

  const start = useCallback((ids: number[]) => {
    setSending(true);
    setStates((all) => ({
      ...all,
      ...Object.fromEntries(ids.map((id) => [id, { step: "sending" }])),
    }));
  }, []);

  const receive = useCallback((event: CalibreEvent) => {
    if (event.type === "calibreFinished") return;
    const state: CalibreState =
      event.type === "calibreSent" ? { step: "sent" } : { step: "failed", error: event.error };
    setStates((all) => ({ ...all, [event.id]: state }));
  }, []);

  // Também depois de um envio recusado: quem não andou deixa de esperar.
  const end = useCallback(() => {
    setSending(false);
    setStates((all) =>
      Object.fromEntries(Object.entries(all).filter(([, state]) => state.step !== "sending")),
    );
  }, []);

  // O que se disse de uma pasta não vale para outra.
  const clear = useCallback(() => setStates({}), []);

  return { states, sending, start, receive, end, clear };
}
