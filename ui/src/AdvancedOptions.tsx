import { Checkbox } from "@base-ui/react/checkbox";
import { Collapsible } from "@base-ui/react/collapsible";
import { Check, ChevronRight } from "lucide-react";
import { useId } from "react";

import type { Adjustments } from "./core";
import { texts } from "./i18n/pt-BR";

type Props = {
  adjustments: Adjustments;
  /** O Perfil "Original" ignora os ajustes das imagens. */
  original: boolean;
  disabled: boolean;
  onChange: (adjustments: Adjustments) => void;
};

/** As opções que quase ninguém precisa mudar. Começa recolhida. */
export function AdvancedOptions({ adjustments, original, disabled, onChange }: Props) {
  const option = (key: keyof Adjustments, blocked = false) => (
    <Option
      {...texts.adjustments[key]}
      checked={adjustments[key]}
      disabled={disabled || original || blocked}
      onChange={(checked) => onChange({ ...adjustments, [key]: checked })}
    />
  );

  return (
    <Collapsible.Root>
      <Collapsible.Trigger className="flex cursor-pointer items-center gap-1 rounded-md text-sm text-muted hover:text-ink [&[data-panel-open]>svg]:rotate-90">
        <ChevronRight aria-hidden className="size-4" />
        {texts.advanced}
      </Collapsible.Trigger>
      <Collapsible.Panel className="mt-2 flex max-h-40 flex-col gap-2 overflow-auto p-1">
        {original && <p className="text-sm text-muted">{texts.originalIgnores}</p>}
        {option("cropMargins")}
        {option("cropPageNumbers", !adjustments.cropMargins)}
        {option("contrast")}
      </Collapsible.Panel>
    </Collapsible.Root>
  );
}

type OptionProps = {
  name: string;
  help: string;
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
};

function Option({ name, help, checked, disabled, onChange }: OptionProps) {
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
