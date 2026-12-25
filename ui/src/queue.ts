/** A Fila e os Concluídos como a tela os vê: montada só com os eventos do núcleo. */
import type { BookEvent, CoreError, SendToKindle } from "./core";

export type BookState =
  | { step: "waiting" }
  | { step: "converting"; done: number; total: number | null }
  | { step: "done"; book: string; sendToKindle: SendToKindle; missing: string[] }
  | { step: "skipped" }
  | { step: "failed"; error: CoreError };

export type QueuedBook = { id: number; source: string; title: string; state: BookState };

export function queueReducer(books: QueuedBook[], event: BookEvent): QueuedBook[] {
  const update = (state: BookState) =>
    books.map((book) => (book.id === event.id ? { ...book, state } : book));

  switch (event.type) {
    case "added": {
      if (books.some((book) => book.id === event.id)) return books;
      const { id, source, title } = event;
      return [...books, { id, source, title, state: { step: "waiting" } }];
    }
    case "located": {
      const { id, source, title } = event;
      return books.map((book) =>
        book.id === id ? { id, source, title, state: { step: "waiting" } } : book,
      );
    }
    case "removed":
      return books.filter((book) => book.id !== event.id);
    case "waiting":
      return update({ step: "waiting" });
    case "started":
      return update({ step: "converting", done: 0, total: null });
    case "progress":
      return update({ step: "converting", done: event.done, total: event.total });
    case "completed":
      return update({
        step: "done",
        book: event.book,
        sendToKindle: event.sendToKindle,
        missing: event.missing,
      });
    case "skipped":
      return update({ step: "skipped" });
    case "failed":
      return update({ step: "failed", error: event.error });
  }
}
