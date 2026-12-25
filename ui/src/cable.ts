/** O envio por cabo como a tela o vê: se há Kindle e em que pé está cada Livro. */
import { useCallback, useEffect, useState } from "react";

import { detectKindle, type CableEvent, type CoreError } from "./core";

export type CableState =
  | { step: "queued" }
  | { step: "sending"; done: number; total: number }
  | { step: "sent"; cover: boolean }
  | { step: "skipped" }
  | { step: "failed"; error: CoreError };

/** De quanto em quanto tempo o cabo é procurado. */
const POLL = 2000;

export function useCable() {
  const [connected, setConnected] = useState(false);
  const [states, setStates] = useState<Record<number, CableState>>({});
  const [sending, setSending] = useState(false);
  /** Quantos foram no último envio, enquanto o Kindle segue ligado. */
  const [finished, setFinished] = useState<number | null>(null);

  useEffect(() => {
    let timer: number;
    let stopped = false;
    async function look() {
      const found = await detectKindle().catch(() => false);
      if (stopped) return;
      setConnected(found);
      timer = window.setTimeout(look, POLL);
    }
    void look();
    return () => {
      stopped = true;
      window.clearTimeout(timer);
    };
  }, []);

  // O que se disse de um Kindle não vale para o próximo.
  useEffect(() => {
    if (!connected && !sending) {
      setFinished(null);
      setStates((all) =>
        Object.fromEntries(Object.entries(all).filter(([, state]) => state.step === "failed")),
      );
    }
  }, [connected, sending]);

  const start = useCallback((ids: number[]) => {
    setSending(true);
    setFinished(null);
    setStates((all) => ({
      ...all,
      ...Object.fromEntries(ids.map((id) => [id, { step: "queued" }])),
    }));
  }, []);

  const receive = useCallback((event: CableEvent) => {
    if (event.type === "sendFinished") {
      setConnected(event.connected);
      setFinished(event.connected ? event.sent : null);
      return;
    }
    const state: CableState =
      event.type === "sending"
        ? { step: "sending", done: event.done, total: event.total }
        : event.type === "sent"
          ? { step: "sent", cover: event.cover }
          : event.type === "sendSkipped"
            ? { step: "skipped" }
            : { step: "failed", error: event.error };
    setStates((all) => ({ ...all, [event.id]: state }));
  }, []);

  // Também depois de um envio recusado: quem não andou deixa de esperar.
  const end = useCallback(() => {
    setSending(false);
    setStates((all) =>
      Object.fromEntries(Object.entries(all).filter(([, state]) => state.step !== "queued")),
    );
  }, []);

  return { connected, states, sending, finished, start, receive, end };
}
