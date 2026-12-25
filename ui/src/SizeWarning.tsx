import { TriangleAlert } from "lucide-react";
import { useEffect, useState } from "react";

import { estimateEpub, type Estimate } from "./core";
import { texts } from "./i18n/pt-BR";

/** Avisa antes da conversão que o EPUB pode não passar no Send to Kindle. Não a impede. */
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
      {estimate && estimate.verdict !== "fits" && (
        <p className="mt-1 flex items-start gap-1.5 text-sm text-danger">
          <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0" />
          {texts.estimate[estimate.verdict](Math.round(estimate.bytes / 1_000_000))}
        </p>
      )}
    </div>
  );
}
