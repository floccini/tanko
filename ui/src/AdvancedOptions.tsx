import { Popover } from "@base-ui/react/popover";
import { SlidersHorizontal } from "lucide-react";
import { useId } from "react";

import type { DoublePages, ReadingDirection } from "./core";
import { texts } from "./i18n/pt-BR";

export type Reading = { readingDirection: ReadingDirection; doublePages: DoublePages };

type Props = {
  reading: Reading;
  /** O Perfil "Original" não divide nem gira. */
  keepsImages: boolean;
  disabled: boolean;
  onDirection: (direction: ReadingDirection) => void;
  onDoublePages: (doublePages: DoublePages) => void;
};

/** O que quase ninguém precisa mudar, fora da tela principal. */
export function AdvancedOptions({
  reading,
  keepsImages,
  disabled,
  onDirection,
  onDoublePages,
}: Props) {
  return (
    <Popover.Root>
      <Popover.Trigger
        disabled={disabled}
        className="flex cursor-pointer items-center gap-2 rounded-md border border-line bg-raised px-3 py-2 text-sm hover:border-muted data-[disabled]:cursor-default data-[disabled]:opacity-50"
      >
        <SlidersHorizontal aria-hidden className="size-4" />
        {texts.advanced}
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Positioner side="top" align="start" sideOffset={8} collisionPadding={12}>
          <Popover.Popup className="flex max-h-(--available-height) w-80 flex-col gap-4 overflow-auto rounded-xl border border-line bg-raised p-4 text-ink shadow-lg">
            <Popover.Title className="font-semibold">{texts.advanced}</Popover.Title>
            <Choice
              label={texts.readingDirection}
              value={reading.readingDirection}
              options={texts.readingDirections}
              onChange={onDirection}
            />
            <Choice
              label={texts.doublePages}
              value={reading.doublePages}
              options={texts.doublePagesOptions}
              disabled={keepsImages}
              note={keepsImages ? texts.doublePagesOriginal : undefined}
              onChange={onDoublePages}
            />
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}

type ChoiceProps<Value extends string> = {
  label: string;
  value: Value;
  options: Record<Value, { name: string; help: string }>;
  disabled?: boolean;
  /** Substitui a ajuda da opção escolhida. */
  note?: string;
  onChange: (value: Value) => void;
};

function Choice<Value extends string>(props: ChoiceProps<Value>) {
  const id = useId();
  const help = `${id}-help`;

  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-sm font-medium">
        {props.label}
      </label>
      <select
        id={id}
        aria-describedby={help}
        className="cursor-pointer rounded-md border border-line bg-raised px-3 py-2 text-sm text-ink hover:border-muted disabled:cursor-default disabled:opacity-50"
        value={props.value}
        disabled={props.disabled}
        onChange={(event) => props.onChange(event.target.value as Value)}
      >
        {(Object.keys(props.options) as Value[]).map((option) => (
          <option key={option} value={option}>
            {props.options[option].name}
          </option>
        ))}
      </select>
      <p id={help} className="text-sm text-muted">
        {props.note ?? props.options[props.value].help}
      </p>
    </div>
  );
}
