import { Button } from "@base-ui/react/button";
import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { BookOpen } from "lucide-react";
import { useCallback, useEffect, useReducer, useRef, useState } from "react";

import { BookRow } from "./BookRow";
import { execute, showBook, type CoreCommand, type CoreEvent, type Format } from "./core";
import { DoneBooks } from "./DoneBooks";
import { texts } from "./i18n/pt-BR";
import { queueReducer, type QueuedBook } from "./queue";

const button =
  "rounded-md px-4 py-2 text-sm font-medium cursor-pointer data-[disabled]:cursor-default data-[disabled]:opacity-50";
const primary = `${button} bg-accent text-on-accent hover:brightness-110`;
const quiet = `${button} border border-line bg-raised hover:border-muted`;
const formats: Format[] = ["mobi", "azw3", "epub"];

export function App() {
  const [books, dispatch] = useReducer(queueReducer, []);
  const [converting, setConverting] = useState(false);
  const [broken, setBroken] = useState<string | null>(null);
  const [notices, setNotices] = useState<string[]>([]);
  const [summary, setSummary] = useState({ done: 0, failed: 0 });
  const [dragging, setDragging] = useState(false);
  // O aviso de fechamento é assinado uma vez; a referência diz se há conversão.
  const busy = useRef(false);
  // Vazio até o núcleo dizer qual foi a última escolha.
  const [format, setChosenFormat] = useState<Format | null>(null);
  const [formatNotSaved, setFormatNotSaved] = useState(false);

  const notice = useCallback((text: string) => {
    setNotices((all) => (all.includes(text) ? all : [...all, text]));
  }, []);

  const receive = useCallback(
    (event: CoreEvent) => {
      if (event.type === "settings") {
        setChosenFormat(event.settings.format);
        setFormatNotSaved(false);
      } else if (event.type === "settingsNotSaved") {
        setFormatNotSaved(true);
      } else if (event.type === "notSaved") {
        notice(texts.notSaved);
      } else if (event.type === "savedDataDamaged") {
        notice(texts.damaged);
      } else {
        dispatch(event);
      }
    },
    [notice],
  );

  const send = useCallback(
    async (command: CoreCommand, watch?: (event: CoreEvent) => void) => {
      setBroken(null);
      try {
        await execute(command, (event) => {
          watch?.(event);
          receive(event);
        });
      } catch (error) {
        setBroken(String(error));
      }
    },
    [receive],
  );

  useEffect(() => {
    void send({ type: "restore" });
  }, [send]);

  useEffect(() => {
    const unlisten = getCurrentWindow().onCloseRequested(async (event) => {
      if (!busy.current) return;
      const close = await ask(texts.closeQuestion, {
        title: texts.closeTitle,
        kind: "warning",
        okLabel: texts.closeConfirm,
        cancelLabel: texts.closeCancel,
      });
      if (!close) event.preventDefault();
    });
    return () => void unlisten.then((stop) => stop());
  }, []);

  const add = useCallback(
    (sources: string[]) => {
      if (sources.length > 0) void send({ type: "add", sources });
    },
    [send],
  );

  useEffect(() => {
    const unlisten = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setDragging(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop") add(payload.paths);
    });
    return () => void unlisten.then((stop) => stop());
  }, [add]);

  const fileFilters = [
    { name: texts.dialogFilter, extensions: ["cbz", "zip", "jpg", "jpeg", "png", "webp"] },
  ];

  useEffect(() => {
    void send({ type: "loadSettings" });
  }, [send]);

  function chooseFormat(chosen: Format) {
    setChosenFormat(chosen);
    void send({ type: "setFormat", format: chosen });
  }

  // A janela do Windows escolhe arquivos ou pastas, nunca os dois.
  async function chooseFiles() {
    const paths = await open({
      title: texts.filesDialogTitle,
      multiple: true,
      filters: fileFilters,
    });
    if (paths) add(paths);
  }

  async function chooseFolder() {
    const path = await open({ title: texts.folderDialogTitle, directory: true });
    if (path) add([path]);
  }

  async function start() {
    if (!format) return;
    const run = { done: 0, failed: 0 };
    busy.current = true;
    setConverting(true);
    setSummary(run);
    await send({ type: "convertQueue", format }, (event) => {
      if (event.type === "completed") run.done += 1;
      if (event.type === "failed") run.failed += 1;
    });
    busy.current = false;
    setConverting(false);
    setSummary({ ...run });
  }

  async function locate({ id, title }: QueuedBook, directory: boolean) {
    const chosen = await open({
      title: texts.locateTitle(title),
      directory,
      multiple: !directory,
      filters: directory ? undefined : fileFilters,
    });
    if (chosen) await send({ type: "locate", id, sources: [chosen].flat() });
  }

  const row = (book: QueuedBook) => (
    <BookRow
      key={book.id}
      book={book}
      onRemove={() => void send({ type: "remove", id: book.id })}
      onLocate={(folder) => void locate(book, folder)}
      onShow={() => {
        if (book.state.step !== "done") return;
        showBook(book.state.book).catch(() => notice(texts.showFailed));
      }}
    />
  );

  // Os que falharam ficam na Fila e podem ser tentados de novo.
  const pending = books.filter((b) => b.state.step !== "done");
  const finished = books.filter((b) => b.state.step === "done");

  return (
    <main className="flex h-full flex-col gap-4 p-6">
      <section
        className={`flex min-h-44 flex-1 flex-col gap-3 rounded-xl border-2 border-dashed p-3 ${
          dragging ? "border-accent" : "border-line"
        }`}
      >
        {pending.length === 0 ? (
          <div className="flex flex-1 flex-col items-center justify-center gap-3 overflow-auto text-center">
            <BookOpen aria-hidden className="size-10 shrink-0 text-muted" />
            <h1 className="text-lg font-semibold">{texts.dropTitle}</h1>
            <p className="text-sm text-muted">{texts.dropHint}</p>
            <div className="flex flex-wrap justify-center gap-2">
              <Button className={quiet} onClick={chooseFiles}>
                {texts.chooseFiles}
              </Button>
              <Button className={quiet} onClick={chooseFolder}>
                {texts.chooseFolder}
              </Button>
            </div>
          </div>
        ) : (
          <>
            <div className="flex flex-wrap items-center justify-between gap-3">
              <h1 className="font-semibold">{texts.queue(pending.length)}</h1>
              <div className="flex flex-wrap gap-2">
                <Button className={quiet} onClick={chooseFiles}>
                  {texts.addFiles}
                </Button>
                <Button className={quiet} onClick={chooseFolder}>
                  {texts.addFolder}
                </Button>
              </div>
            </div>
            <ul className="flex min-h-0 flex-col gap-2 overflow-auto">
              {pending.map(row)}
            </ul>
          </>
        )}
      </section>

      {finished.length > 0 && (
        <div className="flex max-h-1/2 min-h-7 flex-col">
          <DoneBooks count={finished.length} onClear={() => void send({ type: "clearDone" })}>
            {finished.map(row)}
          </DoneBooks>
        </div>
      )}

      <div aria-live="polite" className="text-sm empty:hidden">
        {broken !== null && (
          <p className="text-danger select-text">
            {texts.errors.unexpected()} {broken}
          </p>
        )}
        {notices.map((text) => (
          <p key={text} className="text-danger">
            {text}
          </p>
        ))}
        {!converting && summary.done + summary.failed > 0 && (
          <p>{texts.summary(summary.done, summary.failed)}</p>
        )}
      </div>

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
        <Button
          className={primary}
          disabled={!format || pending.length === 0 || converting}
          onClick={start}
        >
          {converting ? texts.converting : texts.convert}
        </Button>
      </footer>
    </main>
  );
}
