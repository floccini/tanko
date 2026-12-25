import { AlertDialog } from "@base-ui/react/alert-dialog";
import { Button } from "@base-ui/react/button";
import { Checkbox } from "@base-ui/react/checkbox";
import { Check } from "lucide-react";
import { useRef, useState } from "react";

import type { Choice } from "./core";
import { texts } from "./i18n/pt-BR";
import { quiet } from "./styles";

/** A pergunta sobre um arquivo que já existe. Esc vale como "Pular". */
export function ConflictDialog({
  book,
  title,
  onChoose,
}: {
  book: string;
  title: string;
  onChoose: (choice: Choice, applyToAll: boolean) => void;
}) {
  const [applyToAll, setApplyToAll] = useState(false);
  // O foco começa na escolha que não apaga nem perde nada.
  const safest = useRef<HTMLButtonElement>(null);
  const choose = (choice: Choice) => () => onChoose(choice, applyToAll);

  return (
    <AlertDialog.Root open onOpenChange={(open) => !open && onChoose("skip", false)}>
      <AlertDialog.Portal>
        <AlertDialog.Backdrop className="fixed inset-0 bg-black/50" />
        <AlertDialog.Popup
          initialFocus={safest}
          className="fixed top-1/2 left-1/2 flex max-h-[calc(100%-2rem)] w-[calc(100%-2rem)] max-w-md -translate-x-1/2 -translate-y-1/2 flex-col gap-3 overflow-auto rounded-xl border border-line bg-surface p-5 text-ink shadow-lg"
        >
          <AlertDialog.Title className="font-semibold">{title}</AlertDialog.Title>
          <AlertDialog.Description className="text-sm break-all text-muted select-text">
            {book}
          </AlertDialog.Description>
          <label className="flex cursor-pointer items-center gap-2 text-sm">
            <Checkbox.Root
              checked={applyToAll}
              onCheckedChange={setApplyToAll}
              className="flex size-4 shrink-0 items-center justify-center rounded border border-muted bg-raised data-[checked]:border-ink"
            >
              <Checkbox.Indicator>
                <Check aria-hidden className="size-3" />
              </Checkbox.Indicator>
            </Checkbox.Root>
            {texts.conflict.applyToAll}
          </label>
          <div className="flex flex-wrap justify-end gap-2">
            <Button className={`${quiet} text-danger`} onClick={choose("replace")}>
              {texts.conflict.replace}
            </Button>
            <Button className={quiet} onClick={choose("skip")}>
              {texts.conflict.skip}
            </Button>
            <Button ref={safest} className={quiet} onClick={choose("keepBoth")}>
              {texts.conflict.keepBoth}
            </Button>
          </div>
        </AlertDialog.Popup>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}
