/** As pastas que esperam o usuário dizer se junta, na ordem em que chegaram. */
import { useCallback, useState } from "react";

import type { CoreEvent, Shelf } from "./core";

export type PendingShelf = Shelf & {
  /** A imagem de cada Livro: `undefined` enquanto não chega, `null` se não há. */
  covers: (string | null | undefined)[];
};

type ShelfEvent = Extract<CoreEvent, { type: "inspected" | "shelfCover" }>;

export function useShelves() {
  const [pending, setPending] = useState<PendingShelf[]>([]);

  const receive = useCallback((event: ShelfEvent) => {
    if (event.type === "inspected") {
      const found = event.folders.map((shelf) => ({
        ...shelf,
        covers: shelf.books.map(() => undefined),
      }));
      // A mesma pasta solta outra vez não pergunta duas vezes.
      setPending((all) => [
        ...all,
        ...found.filter((shelf) => !all.some((other) => other.folder === shelf.folder)),
      ]);
      return;
    }
    const url = event.jpeg === null ? null : `data:image/jpeg;base64,${event.jpeg}`;
    setPending((all) =>
      all.map((shelf) =>
        shelf.folder === event.folder
          ? { ...shelf, covers: shelf.covers.with(event.book, url) }
          : shelf,
      ),
    );
  }, []);

  const drop = useCallback((folder: string) => {
    setPending((all) => all.filter((shelf) => shelf.folder !== folder));
  }, []);

  return { pending, receive, drop };
}
