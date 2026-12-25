import { Button } from "@base-ui/react/button";
import { ArrowDown, ArrowUp, GripVertical } from "lucide-react";
import { useId, useRef, useState } from "react";

import type { Part } from "./core";
import { texts } from "./i18n/pt-BR";

const iconButton =
  "size-7 shrink-0 cursor-pointer rounded-md text-muted hover:bg-line hover:text-ink data-[disabled]:cursor-default data-[disabled]:opacity-30";

type Props = { parts: Part[]; onChange: (parts: Part[]) => void };

/**
 * A ordem das Fontes de uma Junção. O arraste usa eventos de ponteiro porque,
 * no Windows, o arraste de arquivos do Tauri toma o lugar do arraste do HTML.
 */
export function PartList({ parts, onChange }: Props) {
  const label = useId();
  const list = useRef<HTMLOListElement>(null);
  const [dragged, setDragged] = useState<number | null>(null);
  const [moved, setMoved] = useState("");

  function move(from: number, to: number) {
    const part = parts[from];
    if (!part || from === to || to < 0 || to >= parts.length) return;
    onChange(parts.toSpliced(from, 1).toSpliced(to, 0, part));
    setMoved(texts.join.moved(part.name, to + 1));
  }

  function drag(event: React.PointerEvent) {
    if (dragged === null) return;
    const rows = [...(list.current?.children ?? [])];
    const to = rows.findIndex((row) => event.clientY < row.getBoundingClientRect().bottom);
    move(
      parts.findIndex((part) => part.id === dragged),
      to === -1 ? rows.length - 1 : to,
    );
  }

  return (
    <div className="flex flex-col gap-1">
      <span id={label} className="text-sm font-medium">
        {texts.join.chapters}
      </span>
      <p className="text-sm text-muted">{texts.join.help}</p>
      {/* A lista segura o ponteiro: as linhas mudam de lugar durante o arraste. */}
      <ol
        ref={list}
        aria-labelledby={label}
        className="flex max-h-60 shrink-0 flex-col gap-1 overflow-auto"
        onPointerMove={drag}
        onPointerUp={() => setDragged(null)}
        onPointerCancel={() => setDragged(null)}
        onLostPointerCapture={() => setDragged(null)}
      >
        {parts.map((part, index) => (
          <li
            key={part.id}
            className={`flex items-center gap-1 rounded-md border bg-raised p-1 text-sm ${
              dragged === part.id ? "border-accent" : "border-line"
            }`}
          >
            <span
              aria-hidden
              title={texts.join.drag(part.name)}
              className="cursor-grab touch-none p-1 text-muted"
              onPointerDown={(event) => {
                event.preventDefault();
                list.current?.setPointerCapture(event.pointerId);
                setDragged(part.id);
              }}
            >
              <GripVertical className="size-4" />
            </span>
            <span className="min-w-0 flex-1 break-all" title={part.source}>
              {part.name}
            </span>
            <Button
              className={iconButton}
              aria-label={texts.join.up(part.name)}
              title={texts.join.up(part.name)}
              disabled={index === 0}
              focusableWhenDisabled
              onClick={() => move(index, index - 1)}
            >
              <ArrowUp aria-hidden className="mx-auto size-4" />
            </Button>
            <Button
              className={iconButton}
              aria-label={texts.join.down(part.name)}
              title={texts.join.down(part.name)}
              disabled={index === parts.length - 1}
              focusableWhenDisabled
              onClick={() => move(index, index + 1)}
            >
              <ArrowDown aria-hidden className="mx-auto size-4" />
            </Button>
          </li>
        ))}
      </ol>
      <p aria-live="polite" className="sr-only">
        {moved}
      </p>
    </div>
  );
}
