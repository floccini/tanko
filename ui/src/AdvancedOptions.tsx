import { Button } from "@base-ui/react/button";
import { Checkbox } from "@base-ui/react/checkbox";
import { Popover } from "@base-ui/react/popover";
import { Check, SlidersHorizontal } from "lucide-react";
import { useId } from "react";

import type { Adjustments, DoublePages, ReadingDirection } from "./core";
import { texts } from "./i18n/pt-BR";
import { quiet } from "./styles";

export type Choices = {
  readingDirection: ReadingDirection;
  doublePages: DoublePages;
  adjustments: Adjustments;
  skipAuthorSearch: boolean;
  calibreFolder: string | null;
};

type Props = {
  choices: Choices;
  /** O Perfil "Original" não altera as imagens. */
  keepsImages: boolean;
  disabled: boolean;
  onDirection: (direction: ReadingDirection) => void;
  onDoublePages: (doublePages: DoublePages) => void;
  onAdjustments: (adjustments: Adjustments) => void;
  onAuthorSearch: (enabled: boolean) => void;
  onChooseCalibre: () => void;
  onForgetCalibre: () => void;
};

/** O que quase ninguém precisa mudar, fora da tela principal. */
export function AdvancedOptions({
  choices,
  keepsImages,
  disabled,
  onDirection,
  onDoublePages,
  onAdjustments,
  onAuthorSearch,
  onChooseCalibre,
  onForgetCalibre,
}: Props) {
  const { adjustments } = choices;
  const toggle = (key: keyof Adjustments, blocked = false) => (
    <Toggle
      {...texts.adjustments[key]}
      checked={adjustments[key]}
      disabled={keepsImages || blocked}
      onChange={(checked) => onAdjustments({ ...adjustments, [key]: checked })}
    />
  );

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
              value={choices.readingDirection}
              options={texts.readingDirections}
              onChange={onDirection}
            />
            <Choice
              label={texts.doublePages}
              value={choices.doublePages}
              options={texts.doublePagesOptions}
              disabled={keepsImages}
              note={keepsImages ? texts.doublePagesOriginal : undefined}
              onChange={onDoublePages}
            />
            {toggle("cropMargins")}
            {toggle("cropPageNumbers", !adjustments.cropMargins)}
            {toggle("contrast")}
            <Toggle
              {...texts.authorSearch}
              checked={!choices.skipAuthorSearch}
              disabled={false}
              onChange={onAuthorSearch}
            />
            <div className="flex flex-col gap-1 border-t border-line pt-4 text-sm">
              <p className="font-medium">{texts.calibre.name}</p>
              <p className="text-muted">{texts.calibre.help}</p>
              <p className="text-muted">{texts.calibre.warning}</p>
              {choices.calibreFolder && (
                <p className="break-all select-text">{choices.calibreFolder}</p>
              )}
              <div className="mt-1 flex flex-wrap gap-2">
                <Button className={quiet} onClick={onChooseCalibre}>
                  {choices.calibreFolder ? texts.calibre.change : texts.calibre.choose}
                </Button>
                {choices.calibreFolder && (
                  <Button className={quiet} onClick={onForgetCalibre}>
                    {texts.calibre.forget}
                  </Button>
                )}
              </div>
            </div>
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

type ToggleProps = {
  name: string;
  help: string;
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
};

function Toggle({ name, help, checked, disabled, onChange }: ToggleProps) {
  const id = useId();
  return (
    <div className="flex items-start gap-2">
      <Checkbox.Root
        aria-labelledby={`${id}-name`}
        aria-describedby={`${id}-help`}
        checked={checked}
        disabled={disabled}
        onCheckedChange={onChange}
        className="mt-0.5 flex size-4 shrink-0 cursor-pointer items-center justify-center rounded border border-muted bg-raised data-[disabled]:cursor-default data-[disabled]:opacity-50"
      >
        <Checkbox.Indicator>
          <Check aria-hidden className="size-3" />
        </Checkbox.Indicator>
      </Checkbox.Root>
      <div className="text-sm">
        <p id={`${id}-name`} className="font-medium">
          {name}
        </p>
        <p id={`${id}-help`} className="text-muted">
          {help}
        </p>
      </div>
    </div>
  );
}
