import { Button } from "@base-ui/react/button";
import { Collapsible } from "@base-ui/react/collapsible";
import { ChevronRight } from "lucide-react";
import type { ReactNode, Ref } from "react";

import { texts } from "./i18n/pt-BR";

type Props = {
  count: number;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onClear: () => void;
  ref: Ref<HTMLDivElement>;
  children: ReactNode;
};

/** Os Concluídos, na mesma rolagem da Fila, o mais recente primeiro. */
export function DoneBooks({ count, open, onOpenChange, onClear, ref, children }: Props) {
  return (
    <Collapsible.Root
      ref={ref}
      open={open}
      onOpenChange={onOpenChange}
      className="flex flex-col gap-2"
    >
      <div className="flex items-center justify-between gap-3">
        <Collapsible.Trigger className="group flex cursor-pointer items-center gap-1 rounded-md font-semibold">
          <ChevronRight
            aria-hidden
            className="size-4 shrink-0 transition-transform group-data-[panel-open]:rotate-90"
          />
          {texts.done(count)}
        </Collapsible.Trigger>
        <Button
          className="cursor-pointer rounded-md px-2 py-1 text-sm text-muted hover:bg-line hover:text-ink"
          onClick={onClear}
        >
          {texts.clearAll}
        </Button>
      </div>
      <Collapsible.Panel>
        <ul className="flex flex-col gap-2">{children}</ul>
      </Collapsible.Panel>
    </Collapsible.Root>
  );
}
