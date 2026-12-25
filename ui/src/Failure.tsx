import { Button } from "@base-ui/react/button";

import { texts } from "./i18n/pt-BR";
import { quiet } from "./styles";

/** A janela inteira falhou: diz o que houve e recarrega a tela. */
export function WindowFailure({ error }: { error: Error }) {
  return (
    <main
      role="alert"
      className="flex h-full flex-col items-center justify-center gap-3 overflow-auto p-6 text-center"
    >
      <h1 className="text-lg font-semibold">{texts.failure.window}</h1>
      <p className="text-sm text-muted">{texts.failure.windowHint}</p>
      <p className="max-w-full text-sm break-words text-muted select-text">{error.message}</p>
      <Button className={quiet} onClick={() => window.location.reload()}>
        {texts.failure.reload}
      </Button>
    </main>
  );
}

/** Só um painel falhou: o resto da tela continua valendo. */
export function PanelFailure({ text, onRetry }: { text: string; onRetry: () => void }) {
  return (
    <div role="alert" className="flex items-center gap-3 text-sm">
      <span className="text-danger">{text}</span>
      <Button className={quiet} onClick={onRetry}>
        {texts.failure.retry}
      </Button>
    </div>
  );
}
