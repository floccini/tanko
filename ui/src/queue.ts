/** A Fila e os Concluídos como a tela os vê: montada só com os eventos do núcleo. */
import type { BookEvent, CoreError, Info, SendToKindle, Stage } from "./core";

export type BookState =
  | { step: "waiting" }
  | { step: "converting"; stage: Stage | null; percent: number }
  | { step: "done"; book: string; bookParts: string[]; sendToKindle: SendToKindle; missing: string[] }
  | { step: "skipped" }
  | { step: "failed"; error: CoreError };

export type QueuedBook = Info & {
  id: number;
  source: string;
  state: BookState;
  /** A Capa da internet ainda está sendo procurada. */
  searching?: boolean;
};

export function queueReducer(books: QueuedBook[], event: BookEvent): QueuedBook[] {
  const update = (state: BookState) =>
    books.map((book) => (book.id === event.id ? { ...book, state } : book));

  switch (event.type) {
    case "added": {
      if (books.some((book) => book.id === event.id)) return books;
      const { type: _, ...added } = event;
      return [...books, { ...added, state: { step: "waiting" } }];
    }
    case "located": {
      const { type: _, ...located } = event;
      return books.map((book) =>
        book.id === located.id ? { ...located, state: { step: "waiting" } } : book,
      );
    }
    case "edited": {
      const { type: _, ...info } = event;
      return books.map((book) => (book.id === info.id ? { ...book, ...info } : book));
    }
    case "joined": {
      const { type: _, replaces, ...joined } = event;
      // A Junção fica no lugar do primeiro Livro reunido; se nenhum estava na
      // tela (a pasta já entrou junta), no fim.
      const at = books.findIndex((book) => replaces.includes(book.id));
      const rest = books.filter((book) => !replaces.includes(book.id));
      return rest.toSpliced(at < 0 ? rest.length : at, 0, { ...joined, state: { step: "waiting" } });
    }
    case "unjoined": {
      const back: QueuedBook[] = event.books.map((book) => ({
        ...book,
        state: { step: "waiting" },
      }));
      return books.flatMap((book) => (book.id === event.id ? back : [book]));
    }
    case "coverSearch":
      return books.map((book) =>
        book.id === event.id ? { ...book, searching: event.active } : book,
      );
    case "removed":
      return books.filter((book) => book.id !== event.id);
    case "waiting":
      return update({ step: "waiting" });
    case "started":
      return update({ step: "converting", stage: null, percent: 0 });
    case "progress":
      return update({ step: "converting", stage: event.stage, percent: event.percent });
    case "completed": {
      const state: BookState = {
        step: "done",
        book: event.book,
        bookParts: event.bookParts,
        sendToKindle: event.sendToKindle,
        missing: event.missing,
      };
      // Vai para o fim: os Concluídos ficam na ordem em que ficaram prontos.
      const done = books.find((book) => book.id === event.id);
      if (!done) return books;
      return [...books.filter((book) => book !== done), { ...done, state }];
    }
    case "skipped":
      return update({ step: "skipped" });
    case "failed":
      return update({ step: "failed", error: event.error });
  }
}
