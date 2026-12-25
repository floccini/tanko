import { Button } from "@base-ui/react/button";
import { Collapsible } from "@base-ui/react/collapsible";
import { ChevronRight } from "lucide-react";
import type { ReactNode } from "react";

import { texts } from "./i18n/pt-BR";

type Props = { count: number; onClear: () => void; children: ReactNode };

/** Os Concluídos: uma seção que começa fechada toda vez que o app abre. */
export function DoneBooks({ count, onClear, children }: Props) {
  return (
    <Collapsible.Root className="flex min-h-0 flex-col gap-2">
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
      <Collapsible.Panel className="min-h-0 overflow-auto">
        <ul className="flex flex-col gap-2">{children}</ul>
      </Collapsible.Panel>
    </Collapsible.Root>
  );
}
