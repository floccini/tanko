import { Button } from "@base-ui/react/button";
import { Progress } from "@base-ui/react/progress";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { BookOpen, CircleAlert, CircleCheck, FileArchive } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";

import {
  convert,
  listProfiles,
  selectProfile,
  type CoreError,
  type CoreEvent,
} from "./core";
import { ProfileSelect, type Profiles } from "./ProfileSelect";
import { texts } from "./i18n/pt-BR";

type Status =
  | { step: "ready" }
  | { step: "converting"; done: number; total: number | null }
  | { step: "done"; book: string }
  | { step: "failed"; error: CoreError };

const button =
  "rounded-md px-4 py-2 text-sm font-medium cursor-pointer data-[disabled]:cursor-default data-[disabled]:opacity-50";
const primary = `${button} bg-accent text-on-accent hover:brightness-110`;
const quiet = `${button} border border-line bg-raised hover:border-muted`;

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
  const [profiles, setProfiles] = useState<Profiles | null>(null);
  // Converter espera a escolha ser gravada, para não sair no Perfil anterior.
  const [saving, setSaving] = useState(false);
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

  const onProfiles = useCallback((event: CoreEvent) => {
    if (event.type === "profiles") {
      setProfiles({ list: event.profiles, selected: event.selected });
    } else if (event.type === "failed") {
      setStatus({ step: "failed", error: event.error });
    }
  }, []);

  useEffect(() => void listProfiles(onProfiles), [onProfiles]);

  async function changeProfile(id: string) {
    // Mostra a escolha já; o núcleo responde com o que ficou gravado.
    setProfiles((current) => current && { ...current, selected: id });
    setSaving(true);
    await selectProfile(id, onProfiles);
    await listProfiles(onProfiles);
    setSaving(false);
  }

  async function choose() {
    const path = await open({
      title: texts.dialogTitle,
      filters: [{ name: texts.dialogFilter, extensions: ["cbz"] }],
    });
    if (path) take([path]);
  }

  async function start() {
    if (!source || busy.current) return;
    busy.current = true;
    setStatus({ step: "converting", done: 0, total: null });
    await convert(source, (event: CoreEvent) => {
      if (event.type === "progress") {
        setStatus({ step: "converting", done: event.done, total: event.total });
      } else if (event.type === "completed") {
        setStatus({ step: "done", book: event.book });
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

      <footer className="flex flex-col gap-3">
        <p className="text-sm text-muted">{texts.destination}</p>
        <div className="flex flex-wrap items-end justify-between gap-4">
          {profiles && (
            <ProfileSelect profiles={profiles} disabled={converting} onChange={changeProfile} />
          )}
          <Button
            className={`${primary} ml-auto`}
            disabled={!source || converting || saving}
            onClick={start}
          >
            {converting ? texts.converting : texts.convert}
          </Button>
        </div>
      </footer>
    </main>
  );
}
