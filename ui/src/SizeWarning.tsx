import { Files } from "lucide-react";
import { useEffect, useState } from "react";

import { estimateEpub, type Estimate } from "./core";
import { texts } from "./i18n/pt-BR";

/** Avisa antes da conversão em quantas Partes o EPUB deve sair. */
export function SizeWarning({ id }: { id: number }) {
  const [estimate, setEstimate] = useState<Estimate | null>(null);

  useEffect(() => {
    let current = true;
    // Sem estimativa não há aviso: o tamanho real é conferido depois.
    estimateEpub(id).then(
      (answer) => current && setEstimate(answer),
      () => {},
    );
    return () => {
      current = false;
    };
  }, [id]);

  return (
    <div aria-live="polite">
      {estimate && estimate.parts > 1 && (
        <p className="mt-1 flex items-start gap-1.5 text-sm text-ink">
          <Files aria-hidden className="mt-0.5 size-4 shrink-0 text-accent" />
          {texts.estimate(estimate.parts, Math.round(estimate.bytes / 1_000_000), estimate.unsure)}
        </p>
      )}
    </div>
  );
}
