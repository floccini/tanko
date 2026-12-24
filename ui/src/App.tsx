import { Button } from "@base-ui/react/button";
import { Progress } from "@base-ui/react/progress";
import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { BookOpen, CircleAlert, CircleCheck, ExternalLink, FileArchive } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";

import {
  convert,
  loadSettings,
  openSendToKindle,
  setFormat,
  type CoreError,
  type CoreEvent,
  type Format,
} from "./core";
import { texts } from "./i18n/pt-BR";

type Status =
  | { step: "ready" }
  | { step: "converting"; done: number; total: number | null }
  | { step: "done"; book: string; sendToKindle: "accepted" | "tooLarge" | null }
  | { step: "failed"; error: CoreError };

const button =
  "rounded-md px-4 py-2 text-sm font-medium cursor-pointer data-[disabled]:cursor-default data-[disabled]:opacity-50";
const primary = `${button} bg-accent text-on-accent hover:brightness-110`;
const quiet = `${button} border border-line bg-raised hover:border-muted`;
const formats: Format[] = ["mobi", "azw3", "epub"];

function fileName(path: string) {
  return path.split(/[\\/]/).pop() ?? path;
}

function errorText(error: CoreError) {
  return "name" in error ? texts.errors[error.kind](error.name) : texts.errors[error.kind]();
}

export function App() {
  const [source, setSource] = useState<string | null>(null);
  const [status, setStatus] = useState<Status>({ step: "ready" });
  const [extraIgnored, setExtraIgnored] = useState(false);
  const [dragging, setDragging] = useState(false);
  // Vazio até o núcleo dizer qual foi a última escolha.
  const [format, setChosenFormat] = useState<Format | null>(null);
  const [formatNotSaved, setFormatNotSaved] = useState(false);
  const [browserFailed, setBrowserFailed] = useState(false);
  // Os eventos de arraste são assinados uma vez; a referência diz se há conversão.
  const busy = useRef(false);

  const take = useCallback((paths: string[]) => {
    if (busy.current || paths.length === 0) return;
    setSource(paths[0]);
    setExtraIgnored(paths.length > 1);
    setStatus({ step: "ready" });
  }, []);

  useEffect(() => {
    const unlisten = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setDragging(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop") take(payload.paths);
    });
    return () => void unlisten.then((stop) => stop());
  }, [take]);

  useEffect(() => {
    loadSettings().then(
      (settings) => setChosenFormat(settings.format),
      () => setChosenFormat("mobi"),
    );
  }, []);

  function chooseFormat(chosen: Format) {
    setChosenFormat(chosen);
    setFormat(chosen).then(
      () => setFormatNotSaved(false),
      () => setFormatNotSaved(true),
    );
  }

  async function choose() {
    const path = await open({
      title: texts.dialogTitle,
      filters: [{ name: texts.dialogFilter, extensions: ["cbz"] }],
    });
    if (path) take([path]);
  }

  async function start() {
    if (!source || !format || busy.current) return;
    setBrowserFailed(false);
    busy.current = true;
    setStatus({ step: "converting", done: 0, total: null });
    await convert(source, format, (event: CoreEvent) => {
      if (event.type === "progress") {
        setStatus({ step: "converting", done: event.done, total: event.total });
      } else if (event.type === "completed") {
        setStatus({ step: "done", book: event.book, sendToKindle: event.sendToKindle });
      } else if (event.type === "failed") {
        setStatus({ step: "failed", error: event.error });
      }
    });
    busy.current = false;
  }

  const converting = status.step === "converting";

  return (
    <main className="flex h-full flex-col gap-4 p-6">
      <section
        className={`flex min-h-0 flex-1 flex-col items-center justify-center gap-3 overflow-auto rounded-xl border-2 border-dashed p-6 text-center ${
          dragging && !converting ? "border-accent bg-raised" : "border-line"
        }`}
      >
        {source ? (
          <>
            <FileArchive aria-hidden className="size-10 shrink-0 text-muted" />
            <p className="max-w-full text-lg font-semibold break-all select-text">
              {fileName(source)}
            </p>
            {extraIgnored && <p className="text-sm text-muted">{texts.onlyOne}</p>}
          </>
        ) : (
          <>
            <BookOpen aria-hidden className="size-10 shrink-0 text-muted" />
            <h1 className="text-lg font-semibold">{texts.dropTitle}</h1>
            <p className="text-sm text-muted">{texts.dropHint}</p>
          </>
        )}
        <Button className={quiet} disabled={converting} onClick={choose}>
          {source ? texts.chooseOther : texts.choose}
        </Button>
      </section>

      <div aria-live="polite">
        {status.step === "done" && (
          <div className="flex gap-3">
            <CircleCheck aria-hidden className="size-5 shrink-0 text-accent" />
            <div className="min-w-0">
              <p className="font-semibold">{texts.done}</p>
              <p className="text-sm break-all text-muted select-text">{status.book}</p>
              {status.sendToKindle === "tooLarge" && (
                <p className="mt-1 text-sm text-danger">{texts.sendToKindleTooLarge}</p>
              )}
              {status.sendToKindle && (
                <Button
                  className={`${quiet} mt-2 inline-flex items-center gap-2`}
                  onClick={() =>
                    openSendToKindle().then(
                      () => setBrowserFailed(false),
                      () => setBrowserFailed(true),
                    )
                  }
                >
                  {texts.sendToKindle}
                  <ExternalLink aria-hidden className="size-4" />
                </Button>
              )}
              {browserFailed && status.sendToKindle && (
                <p className="mt-1 text-sm text-danger select-text">{texts.sendToKindleFailed}</p>
              )}
            </div>
          </div>
        )}
        {status.step === "failed" && (
          <div className="flex gap-3 text-danger">
            <CircleAlert aria-hidden className="size-5 shrink-0" />
            <div className="min-w-0 text-sm">
              <p className="font-medium">{errorText(status.error)}</p>
              {"detail" in status.error && (
                <details className="mt-1 text-muted">
                  <summary className="cursor-pointer">{texts.detail}</summary>
                  <p className="max-h-20 overflow-auto break-all select-text">
                    {status.error.detail}
                  </p>
                </details>
              )}
            </div>
          </div>
        )}
      </div>

      {status.step === "converting" && (
        <Progress.Root
          aria-label={texts.progressLabel}
          value={status.total === null ? null : status.done}
          max={status.total ?? 100}
        >
          <Progress.Track className="h-2 overflow-hidden rounded-full bg-line">
            <Progress.Indicator className="h-full bg-accent transition-[width]" />
          </Progress.Track>
        </Progress.Root>
      )}

      {format && (
        <div>
          <div className="flex items-center gap-3">
            <span id="format-label" className="text-sm font-medium">
              {texts.formatLabel}
            </span>
            <RadioGroup
              aria-labelledby="format-label"
              aria-describedby="format-help"
              className="flex gap-1 rounded-lg border border-line p-1"
              value={format}
              onValueChange={(value) => chooseFormat(value as Format)}
              disabled={converting}
            >
              {formats.map((option) => (
                <Radio.Root
                  key={option}
                  value={option}
                  className="cursor-pointer rounded-md px-3 py-1 text-sm text-muted hover:text-ink data-[checked]:bg-raised data-[checked]:font-semibold data-[checked]:text-ink data-[checked]:shadow-sm data-[disabled]:cursor-default data-[disabled]:opacity-50"
                >
                  {texts.formats[option].name}
                </Radio.Root>
              ))}
            </RadioGroup>
          </div>
          <p id="format-help" className="mt-1 text-sm text-muted">
            {texts.formats[format].help}
          </p>
          {formatNotSaved && <p className="text-sm text-danger">{texts.formatNotSaved}</p>}
        </div>
      )}

      <footer className="flex items-center justify-between gap-4">
        <p className="text-sm text-muted">{texts.destination}</p>
        <Button className={primary} disabled={!source || !format || converting} onClick={start}>
          {converting ? texts.converting : texts.convert}
        </Button>
      </footer>
    </main>
  );
}
