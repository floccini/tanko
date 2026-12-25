import { Button } from "@base-ui/react/button";
import { Progress } from "@base-ui/react/progress";
import { CircleAlert, CircleCheck, Clock, LoaderCircle, X } from "lucide-react";

import type { CoreError } from "./core";
import { texts } from "./i18n/pt-BR";
import type { QueuedBook } from "./queue";

const icons = {
  waiting: <Clock aria-hidden className="size-5 shrink-0 text-muted" />,
  converting: (
    <LoaderCircle aria-hidden className="size-5 shrink-0 text-accent motion-safe:animate-spin" />
  ),
  done: <CircleCheck aria-hidden className="size-5 shrink-0 text-accent" />,
  failed: <CircleAlert aria-hidden className="size-5 shrink-0 text-danger" />,
};

export function errorText(error: CoreError) {
  return "name" in error ? texts.errors[error.kind](error.name) : texts.errors[error.kind]();
}

export function BookRow({ book, onRemove }: { book: QueuedBook; onRemove: () => void }) {
  const { state } = book;

  return (
    <li className="flex gap-3 rounded-lg border border-line bg-raised p-3">
      {icons[state.step]}
      <div className="min-w-0 flex-1">
        <p className="font-semibold break-all select-text" title={book.source}>
          {book.title}
        </p>
        <p className="text-sm text-muted">{texts.states[state.step]}</p>
        {state.step === "converting" && (
          <Progress.Root
            aria-label={texts.progressLabel(book.title)}
            value={state.total === null ? null : state.done}
            max={state.total ?? 100}
          >
            <Progress.Track className="mt-2 h-2 overflow-hidden rounded-full bg-line">
              <Progress.Indicator className="h-full bg-accent transition-[width]" />
            </Progress.Track>
          </Progress.Root>
        )}
        {state.step === "done" && (
          <p className="text-sm break-all text-muted select-text">{state.book}</p>
        )}
        {state.step === "failed" && (
          <div className="mt-1 text-sm text-danger">
            <p className="font-medium break-words">{errorText(state.error)}</p>
            {"detail" in state.error && (
              <details className="mt-1 text-muted">
                <summary className="cursor-pointer">{texts.detail}</summary>
                <p className="max-h-20 overflow-auto break-all select-text">{state.error.detail}</p>
              </details>
            )}
          </div>
        )}
      </div>
      {state.step !== "converting" && (
        <Button
          className="size-8 shrink-0 cursor-pointer rounded-md text-muted hover:bg-line hover:text-ink"
          aria-label={texts.remove(book.title)}
          title={texts.remove(book.title)}
          onClick={onRemove}
        >
          <X aria-hidden className="mx-auto size-4" />
        </Button>
      )}
    </li>
  );
}
