import { Progress } from "@base-ui/react/progress";

import { texts } from "./i18n/pt-BR";

/** A barra, com a porcentagem ao lado. */
export function ProgressBar({ label, percent }: { label: string; percent: number }) {
  return (
    <Progress.Root aria-label={label} value={percent} className="mt-2 flex items-center gap-2">
      <Progress.Track className="h-2 flex-1 overflow-hidden rounded-full bg-line">
        <Progress.Indicator className="h-full bg-accent transition-[width]" />
      </Progress.Track>
      {/* Largura fixa, para a barra não mudar de tamanho com o número. */}
      <span aria-hidden className="w-10 text-right text-sm text-muted tabular-nums">
        {texts.percent(percent)}
      </span>
    </Progress.Root>
  );
}
