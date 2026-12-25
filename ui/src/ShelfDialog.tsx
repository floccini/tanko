import { Button } from "@base-ui/react/button";
import { Dialog } from "@base-ui/react/dialog";
import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import { ImageOff, LoaderCircle } from "lucide-react";
import { useState } from "react";

import { texts } from "./i18n/pt-BR";
import type { PendingShelf } from "./shelves";
import { primary, quiet } from "./styles";

/**
 * A pergunta sobre uma pasta com vários Livros, com a prévia de como cada
 * escolha fica na Fila. Esc vale como "Cancelar".
 */
export function ShelfDialog({
  shelf,
  onChoose,
}: {
  shelf: PendingShelf;
  onChoose: (join: boolean | null) => void;
}) {
  const [choice, setChoice] = useState<"separate" | "joined">("separate");
  const folder = shelf.folder.split(/[\\/]/).filter(Boolean).at(-1) ?? shelf.folder;
  const count = shelf.books.length;
  const [first] = shelf.joined.chapters;

  return (
    <Dialog.Root open onOpenChange={(open) => !open && onChoose(null)} disablePointerDismissal>
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 bg-black/50" />
        <Dialog.Popup className="fixed top-1/2 left-1/2 flex max-h-[calc(100%-2rem)] w-[calc(100%-2rem)] max-w-xl -translate-x-1/2 -translate-y-1/2 flex-col gap-3 rounded-xl border border-line bg-surface p-5 text-ink shadow-lg">
          <Dialog.Title className="font-semibold break-words">
            {texts.shelf.title(folder, count)}
          </Dialog.Title>
          <RadioGroup
            aria-label={texts.shelf.question}
            className="flex gap-1 self-start rounded-lg border border-line p-1"
            value={choice}
            onValueChange={(value) => setChoice(value as typeof choice)}
          >
            {(["separate", "joined"] as const).map((option) => (
              <Radio.Root
                key={option}
                value={option}
                className="cursor-pointer rounded-md px-3 py-1 text-sm text-muted hover:text-ink data-[checked]:bg-raised data-[checked]:font-semibold data-[checked]:text-ink data-[checked]:shadow-sm"
              >
                {option === "joined" ? texts.shelf.joined : texts.shelf.separate(count)}
              </Radio.Root>
            ))}
          </RadioGroup>

          <div className="h-80 min-h-24 shrink overflow-auto rounded-lg border border-line p-3">
            {choice === "separate" ? (
              <ul className="grid grid-cols-[repeat(auto-fill,minmax(7rem,1fr))] gap-3">
                {shelf.books.map((name, book) => (
                  <li key={book} className="flex min-w-0 flex-col gap-1">
                    <Picture url={shelf.covers[book]} className="aspect-[3/4] w-full" />
                    <span className="line-clamp-2 text-xs break-words" title={name}>
                      {name}
                    </span>
                  </li>
                ))}
              </ul>
            ) : (
              <div className="flex items-start gap-4">
                <div className="sticky top-0 flex w-32 shrink-0 flex-col gap-1">
                  <Picture url={shelf.covers[first ?? 0]} className="aspect-[3/4] w-full" />
                  <span className="text-sm font-medium break-words">{shelf.joined.name}</span>
                </div>
                <div className="min-w-0 flex-1 text-sm">
                  <p className="text-muted">{texts.shelf.chapters(count)}</p>
                  <ol className="mt-1 list-inside list-decimal">
                    {shelf.joined.chapters.map((book) => (
                      <li key={book} className="truncate" title={shelf.books[book]}>
                        {shelf.books[book]}
                      </li>
                    ))}
                  </ol>
                </div>
              </div>
            )}
          </div>

          <p className="text-sm text-muted">{texts.shelf.online}</p>
          <div className="flex flex-wrap justify-end gap-2">
            <Button className={quiet} onClick={() => onChoose(null)}>
              {texts.shelf.cancel}
            </Button>
            <Button className={primary} onClick={() => onChoose(choice === "joined")}>
              {texts.shelf.confirm}
            </Button>
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

function Picture({ url, className }: { url: string | null | undefined; className: string }) {
  return (
    <span
      className={`flex items-center justify-center overflow-hidden rounded bg-line ${className}`}
    >
      {url && <img src={url} alt="" className="size-full object-contain" />}
      {url === null && <ImageOff aria-hidden className="size-4 text-muted" />}
      {url === undefined && <LoaderCircle aria-hidden className="size-5 animate-spin text-muted" />}
    </span>
  );
}
