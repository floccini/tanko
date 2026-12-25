import { Button } from "@base-ui/react/button";
import { Checkbox } from "@base-ui/react/checkbox";
import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { BookOpen, Check, Minus, Trash2, Usb } from "lucide-react";
import { useCallback, useEffect, useReducer, useRef, useState } from "react";

import { AdvancedOptions, type Choices } from "./AdvancedOptions";
import { AppVersion } from "./AppVersion";
import { BookRow } from "./BookRow";
import { useCable } from "./cable";
import { useCalibre } from "./calibre";
import { ConflictDialog } from "./ConflictDialog";
import {
  execute,
  goesByCable,
  notify,
  type Adjustments,
  showBook,
  type Choice,
  type CoreCommand,
  type CoreEvent,
  type CoverChoice,
  type Details,
  type Format,
} from "./core";
import { DoneBooks } from "./DoneBooks";
import { EditPanel } from "./EditPanel";
import { ErrorBoundary } from "./ErrorBoundary";
import { errorText } from "./errors";
import { PanelFailure } from "./Failure";
import { Preview } from "./Preview";
import { ProfileSelect, type Profiles } from "./ProfileSelect";
import { ProgressBar } from "./ProgressBar";
import { texts } from "./i18n/pt-BR";
import { queueReducer, type QueuedBook } from "./queue";
import { ShelfDialog } from "./ShelfDialog";
import { useShelves } from "./shelves";
import { checkbox, primary, quiet } from "./styles";
import { UpdateNotice } from "./UpdateNotice";

const formats: Format[] = ["mobi", "azw3", "epub"];
/** Onde a tela lembra se o usuário recolheu os Concluídos. */
const doneCollapsed = "tanko.doneCollapsed";

export function App() {
  const [books, dispatch] = useReducer(queueReducer, []);
  // Pedidos de conversão sem resposta: "Converter mesmo assim" pode entrar no
  // meio de outra.
  const [runs, setRuns] = useState(0);
  const converting = runs > 0;
  // Só chega quando a conversão tem mais de um Livro.
  const [overall, setOverall] = useState<number | null>(null);
  const [broken, setBroken] = useState<string | null>(null);
  const [notices, setNotices] = useState<string[]>([]);
  const [summary, setSummary] = useState({ done: 0, failed: 0, skipped: 0 });
  const [dragging, setDragging] = useState(false);
  // O aviso de fechamento é assinado uma vez; a referência diz se há conversão.
  const running = useRef(0);
  const copying = useRef(false);
  const [profiles, setProfiles] = useState<Profiles | null>(null);
  // Converter espera a escolha ser gravada, para não sair no Perfil anterior.
  const [saving, setSaving] = useState(false);
  // Vazio até o núcleo dizer qual foi a última escolha.
  const [format, setChosenFormat] = useState<Format | null>(null);
  const [formatNotSaved, setFormatNotSaved] = useState(false);

  const [choices, setChoices] = useState<Choices | null>(null);
  const [conflict, setConflict] = useState<{ id: number; book: string; device: boolean } | null>(
    null,
  );
  const cable = useCable();
  const calibre = useCalibre();
  const [destination, setDestination] = useState<{ folder: string; custom: boolean } | null>(null);

  const [editing, setEditing] = useState<number | null>(null);
  const [previewing, setPreviewing] = useState<number | null>(null);
  const [selection, setSelection] = useState<number[]>([]);
  const shelves = useShelves();

  // Ao fim de uma conversão, os Concluídos aparecem mesmo que ainda haja uma
  // Fila comprida acima deles.
  const doneList = useRef<HTMLDivElement>(null);
  const [doneOpen, setDoneOpen] = useState(() => localStorage.getItem(doneCollapsed) === null);
  useEffect(() => {
    if (!converting && summary.done > 0) {
      doneList.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
    }
  }, [converting, summary.done]);

  // Um aviso só, quando tudo o que foi pedido termina. Só com pulados, não há o
  // que avisar: quem pulou foi o usuário.
  useEffect(() => {
    const { done, failed, skipped } = summary;
    if (converting || done + failed === 0) return;
    const title = done > 0 ? texts.finished : texts.finishedWithFailure;
    notify(title, texts.summary(done, failed, skipped)).catch(console.error);
  }, [converting, summary]);

  const notice = useCallback((text: string) => {
    setNotices((all) => (all.includes(text) ? all : [...all, text]));
  }, []);

  const receive = useCallback(
    (event: CoreEvent) => {
      switch (event.type) {
        case "notSaved":
          notice(texts.notSaved);
          break;
        case "savedDataDamaged":
          notice(texts.damaged);
          break;
        case "overall":
          setOverall(event.percent);
          break;
        case "conflict":
        case "deviceConflict":
          setConflict({ ...event, device: event.type === "deviceConflict" });
          break;
        case "sending":
        case "sent":
        case "sendSkipped":
        case "sendFailed":
        case "sendFinished":
          cable.receive(event);
          break;
        case "calibreSent":
        case "calibreFailed":
        case "calibreFinished":
          calibre.receive(event);
          break;
        case "settings":
          setChosenFormat(event.settings.format);
          setChoices(event.settings);
          setFormatNotSaved(false);
          setDestination({ folder: event.folder, custom: event.settings.destination !== null });
          break;
        case "settingsNotSaved":
          setFormatNotSaved(true);
          break;
        case "profiles":
          setProfiles({ list: event.profiles, selected: event.selected });
          break;
        case "rejected":
          setBroken(errorText(event.error));
          break;
        // Respostas de quem as pediu, em `core.ts`.
        case "images":
        case "thumbnail":
        case "previewFailed":
        case "epubEstimate":
        case "preview":
        case "imagePreviewFailed":
        case "measuring":
        case "measured":
        case "kindle":
          break;
        case "inspected":
        case "shelfCover":
          shelves.receive(event);
          break;
        default:
          dispatch(event);
      }
    },
    [notice, cable.receive, calibre.receive, shelves.receive],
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
        setBroken(`${texts.errors.unexpected()} ${String(error)}`);
      }
    },
    [receive],
  );

  useEffect(() => {
    void send({ type: "restore" });
  }, [send]);

  useEffect(() => {
    const unlisten = getCurrentWindow().onCloseRequested(async (event) => {
      if (running.current === 0 && !copying.current) return;
      const question = copying.current ? texts.cable.closeQuestion : texts.closeQuestion;
      const close = await ask(question, {
        title: texts.closeTitle,
        kind: "warning",
        okLabel: texts.closeConfirm,
        cancelLabel: copying.current ? texts.cable.closeCancel : texts.closeCancel,
      });
      if (!close) event.preventDefault();
    });
    return () => void unlisten.then((stop) => stop());
  }, []);

  // Pastas com vários Livros perguntam antes; o resto entra direto.
  const add = useCallback(
    (sources: string[]) => {
      if (sources.length === 0) return;
      let answered = false;
      const enter = (paths: string[]) => {
        answered = true;
        if (paths.length > 0) void send({ type: "add", sources: paths });
      };
      void send({ type: "inspect", sources }, (event) => {
        if (event.type !== "inspected") return;
        const asked = new Set(event.folders.map((shelf) => shelf.folder));
        enter(sources.filter((source) => !asked.has(source)));
      }).then(() => {
        // Sem resposta do núcleo, a adição não se perde.
        if (!answered) enter(sources);
      });
    },
    [send],
  );

  function answerShelf(join: boolean | null) {
    const [shelf] = shelves.pending;
    if (!shelf) return;
    shelves.drop(shelf.folder);
    if (join !== null) void send({ type: "add", sources: [shelf.folder], join });
  }

  useEffect(() => {
    const unlisten = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setDragging(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop") add(payload.paths);
    });
    return () => void unlisten.then((stop) => stop());
  }, [add]);

  const fileFilters = [
    { name: texts.dialogFilter, extensions: ["cbz", "zip", "epub", "cbr", "rar", "cb7", "7z", "pdf", "jpg", "jpeg", "png", "webp"] },
  ];

  useEffect(() => {
    void send({ type: "loadSettings" });
    void send({ type: "listProfiles" });
  }, [send]);

  function chooseFormat(chosen: Format) {
    setChosenFormat(chosen);
    void send({ type: "setFormat", format: chosen });
  }

  async function changeProfile(id: string) {
    // Mostra a escolha já; o núcleo responde com o que ficou gravado.
    setProfiles((current) => current && { ...current, selected: id });
    setSaving(true);
    await send({ type: "selectProfile", id });
    setSaving(false);
  }

  // A conversão lê estas escolhas do disco: se não gravar, a tela volta à anterior.
  async function changeChoices(command: CoreCommand, change: Partial<Choices>) {
    setChoices((current) => current && { ...current, ...change });
    setSaving(true);
    let refused = false;
    await execute(command, (event) => {
      if (event.type === "rejected") refused = true;
      else receive(event);
    }).catch(() => (refused = true));
    if (refused) await send({ type: "loadSettings" });
    setBroken(refused ? texts.choiceNotSaved : null);
    setSaving(false);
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

  async function chooseDestination() {
    const folder = await open({ title: texts.destinationDialogTitle, directory: true });
    if (folder) await send({ type: "setDestination", folder });
  }

  async function chooseCalibreFolder() {
    const folder = await open({ title: texts.calibre.dialogTitle, directory: true });
    if (!folder) return;
    calibre.clear();
    await send({ type: "setCalibreFolder", folder });
  }

  function forgetCalibreFolder() {
    calibre.clear();
    void send({ type: "setCalibreFolder", folder: null });
  }

  async function sendToCalibre(ids: number[]) {
    calibre.start(ids);
    await send({ type: "sendToCalibre", ids });
    calibre.end();
  }

  function resolve(choice: Choice, applyToAll: boolean) {
    if (!conflict) return;
    setConflict(null);
    void send({ type: "resolveConflict", id: conflict.id, choice, applyToAll });
  }

  async function convert(command: CoreCommand) {
    // "Converter mesmo assim" pode entrar no meio de outra conversão: o resumo
    // só recomeça quando não há nenhuma.
    if (running.current === 0) {
      setSummary({ done: 0, failed: 0, skipped: 0 });
      setOverall(null);
    }
    running.current += 1;
    setRuns((n) => n + 1);
    await send(command, (event) => {
      const step = { completed: "done", failed: "failed", skipped: "skipped" } as const;
      if (event.type === "completed" || event.type === "failed" || event.type === "skipped") {
        const key = step[event.type];
        setSummary((s) => ({ ...s, [key]: s[key] + 1 }));
        // Recolhidos ou não, o que acabou de ficar pronto aparece. A escolha
        // guardada é só a que o usuário fez.
        if (event.type === "completed") setDoneOpen(true);
      }
    });
    running.current -= 1;
    setRuns((n) => n - 1);
  }

  async function sendByCable(ids: number[]) {
    copying.current = true;
    cable.start(ids);
    await send({ type: "sendByCable", ids });
    copying.current = false;
    cable.end();
  }

  // Abre os dados da Junção, para conferir o título sugerido e a ordem.
  function join(ids: number[]) {
    setSelection([]);
    void send({ type: "join", ids }, (event) => {
      if (event.type === "joined") setEditing(event.id);
    });
  }

  // Só tira da Fila: nenhum arquivo é apagado.
  async function removeChosen(ids: number[]) {
    setSelection([]);
    for (const id of ids) await send({ type: "remove", id });
  }

  async function save(
    id: number,
    details: Details | null,
    order: number[] | null,
    cover: CoverChoice | null,
  ) {
    setEditing(null);
    // Converter espera a correção ser gravada.
    setSaving(true);
    if (order) await send({ type: "reorder", id, parts: order });
    if (cover) await send({ type: "setCover", id, cover });
    // Por último: outra série ou volume faz o núcleo procurar outra capa.
    if (details) await send({ type: "edit", id, details });
    setSaving(false);
  }

  async function locate({ id, name }: QueuedBook, directory: boolean) {
    const chosen = await open({
      title: texts.locateTitle(name),
      directory,
      multiple: !directory,
      filters: directory ? undefined : fileFilters,
    });
    if (chosen) await send({ type: "locate", id, sources: [chosen].flat() });
  }

  // O que muda o tamanho do EPUB. Vazio quando não há o que estimar; espera a
  // escolha ser gravada, porque o núcleo a lê do disco.
  const estimateVersion =
    format === "epub" && !saving && profiles && choices
      ? JSON.stringify([
          profiles.selected,
          choices.readingDirection,
          choices.doublePages,
          choices.adjustments,
        ])
      : "";

  const row = (book: QueuedBook) => (
    <BookRow
      key={book.id}
      book={book}
      version={choices?.readingDirection ?? ""}
      estimateVersion={estimateVersion}
      selected={joinable.includes(book) ? selection.includes(book.id) : undefined}
      onSelect={(selected) =>
        setSelection((ids) =>
          selected ? [...ids, book.id] : ids.filter((id) => id !== book.id),
        )
      }
      onUnjoin={() => void send({ type: "unjoin", id: book.id })}
      onEdit={() => setEditing(book.id)}
      onPreview={() => setPreviewing(book.id)}
      onRemove={() => void send({ type: "remove", id: book.id })}
      onConvertAnyway={() =>
        format && !saving && void convert({ type: "convertAnyway", id: book.id, format })
      }
      onLocate={(folder) => void locate(book, folder)}
      cable={cable.states[book.id]}
      onSend={cable.connected && !cable.sending ? () => void sendByCable([book.id]) : undefined}
      calibre={calibre.states[book.id]}
      onSendCalibre={
        choices?.calibreFolder && !calibre.sending
          ? () => void sendToCalibre([book.id])
          : undefined
      }
      onShow={() => {
        if (book.state.step !== "done") return;
        showBook(book.state.book).catch(() => notice(texts.showFailed));
      }}
    />
  );

  // Os que falharam ou foram pulados ficam na Fila e podem ser tentados de novo.
  const pending = books.filter((b) => b.state.step !== "done");
  // O que acabou de ficar pronto vem primeiro.
  const finished = books.filter((b) => b.state.step === "done").reverse();
  const sendable = finished.filter(
    (b) => b.state.step === "done" && goesByCable(b.state.book),
  );
  // Com um Livro só não há o que juntar. Os que sumiram ou estão sendo
  // convertidos ficam de fora.
  const candidates = pending.filter(
    (b) =>
      b.state.step !== "converting" &&
      !(b.state.step === "failed" && b.state.error.kind === "sourceNotFound"),
  );
  const joinable = candidates.length > 1 ? candidates : [];
  const chosen = joinable.filter((b) => selection.includes(b.id)).map((b) => b.id);
  // O painel fecha se o Livro sair da Fila ou começar a ser convertido.
  const edited = pending.find((b) => b.id === editing && b.state.step !== "converting");
  const previewed = pending.find((b) => b.id === previewing && b.state.step !== "converting");

  return (
    <main className="flex h-full flex-col gap-4 overflow-auto p-6">
      <section
        className={`flex min-h-72 flex-1 shrink-0 flex-col gap-3 rounded-xl border-2 border-dashed p-3 ${
          dragging ? "border-accent" : "border-line"
        }`}
      >
        {books.length === 0 ? (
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
              <h1 className="font-semibold">{pending.length > 0 ? texts.queue(pending.length) : texts.emptyQueue}</h1>
              <div className="flex flex-wrap gap-2">
                {chosen.length > 1 && (
                  <Button className={quiet} onClick={() => join(chosen)}>
                    {texts.join.button(chosen.length)}
                  </Button>
                )}
                <Button className={quiet} onClick={chooseFiles}>
                  {texts.addFiles}
                </Button>
                <Button className={quiet} onClick={chooseFolder}>
                  {texts.addFolder}
                </Button>
              </div>
            </div>
            {joinable.length > 0 && (
              <div className="-mb-1 flex min-h-8 flex-wrap items-center justify-between gap-x-3">
                {/* O recuo alinha esta caixinha com as das linhas. */}
                <label className="flex w-fit cursor-pointer items-center gap-3 pl-[13px] text-sm">
                  <Checkbox.Root
                    checked={chosen.length === joinable.length}
                    indeterminate={chosen.length > 0 && chosen.length < joinable.length}
                    onCheckedChange={(all) => setSelection(all ? joinable.map((b) => b.id) : [])}
                    className={checkbox}
                  >
                    <Checkbox.Indicator>
                      {chosen.length === joinable.length ? (
                        <Check aria-hidden className="size-4" />
                      ) : (
                        <Minus aria-hidden className="size-4" />
                      )}
                    </Checkbox.Indicator>
                  </Checkbox.Root>
                  {texts.join.selectAll}
                </label>
                {chosen.length > 0 && (
                  <Button
                    className="flex cursor-pointer items-center gap-1.5 rounded-md px-2 py-1 text-sm font-medium text-danger hover:bg-line"
                    onClick={() => void removeChosen(chosen)}
                  >
                    <Trash2 aria-hidden className="size-4" />
                    {texts.join.remove(chosen.length)}
                  </Button>
                )}
              </div>
            )}
            {chosen.length === 1 && <p className="text-sm text-muted">{texts.join.hint}</p>}
            <div className="relative flex min-h-0 flex-1 basis-0 flex-col gap-4 overflow-auto">
              {pending.length > 0 && <ul className="flex flex-col gap-2">{pending.map(row)}</ul>}
              {finished.length > 0 && (
                <DoneBooks
                  ref={doneList}
                  count={finished.length}
                  open={doneOpen}
                  onOpenChange={(open) => {
                    setDoneOpen(open);
                    if (open) localStorage.removeItem(doneCollapsed);
                    else localStorage.setItem(doneCollapsed, "1");
                  }}
                  onClear={() => void send({ type: "clearDone" })}
                  onSendAll={
                    cable.connected && sendable.length > 0
                      ? () => void sendByCable(sendable.map((b) => b.id))
                      : undefined
                  }
                  sending={cable.sending}
                  onSendAllCalibre={
                    choices?.calibreFolder
                      ? () => void sendToCalibre(finished.map((b) => b.id))
                      : undefined
                  }
                  sendingCalibre={calibre.sending}
                >
                  {finished.map(row)}
                </DoneBooks>
              )}
            </div>
          </>
        )}
      </section>

      {converting && overall !== null && (
        <div>
          <p className="text-sm font-medium">{texts.overall}</p>
          <ProgressBar label={texts.overall} percent={overall} />
        </div>
      )}

      <div aria-live="polite" className="text-sm empty:hidden">
        {broken !== null && <p className="break-words text-danger select-text">{broken}</p>}
        {notices.map((text) => (
          <p key={text} className="text-danger">
            {text}
          </p>
        ))}
        {cable.connected && (
          <p className="flex items-center gap-1.5 text-muted">
            <Usb aria-hidden className="size-4 shrink-0" />
            {cable.sending
              ? texts.cable.sending
              : cable.finished !== null
                ? texts.cable.safe(cable.finished)
                : texts.cable.connected}
          </p>
        )}
        {!converting && summary.done + summary.failed + summary.skipped > 0 && (
          <p>{texts.summary(summary.done, summary.failed, summary.skipped)}</p>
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

      <footer className="flex flex-col gap-3">
        {destination && (
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
            <p className="min-w-0 flex-1 truncate text-muted" title={destination.folder}>
              {texts.destination} <span className="select-text">{destination.folder}</span>
            </p>
            {destination.custom && (
              <Button
                className={quiet}
                disabled={converting}
                onClick={() => void send({ type: "setDestination", folder: null })}
              >
                {texts.defaultFolder}
              </Button>
            )}
            <Button className={quiet} disabled={converting} onClick={chooseDestination}>
              {texts.changeFolder}
            </Button>
          </div>
        )}
        <div className="flex flex-wrap items-end justify-between gap-4">
          {profiles && (
            <ProfileSelect profiles={profiles} disabled={converting} onChange={changeProfile} />
          )}
          {choices && (
            <ErrorBoundary
              fallback={(_, reset) => (
                <PanelFailure text={texts.failure.advanced} onRetry={reset} />
              )}
            >
              <AdvancedOptions
                choices={choices}
                keepsImages={profiles?.selected === "original"}
                disabled={converting}
                onDirection={(direction) =>
                  void changeChoices(
                    { type: "setReadingDirection", direction },
                    { readingDirection: direction },
                  )
                }
                onAdjustments={(adjustments: Adjustments) =>
                  void changeChoices({ type: "setAdjustments", adjustments }, { adjustments })
                }
                onAuthorSearch={(enabled) =>
                  void changeChoices(
                    { type: "setAuthorSearch", enabled },
                    { skipAuthorSearch: !enabled },
                  )
                }
                onChooseCalibre={() => void chooseCalibreFolder()}
                onForgetCalibre={forgetCalibreFolder}
                onDoublePages={(doublePages) =>
                  void changeChoices({ type: "setDoublePages", doublePages }, { doublePages })
                }
              />
            </ErrorBoundary>
          )}
          <Button
            className={`${primary} ml-auto`}
            disabled={!format || pending.length === 0 || converting || saving}
            // Com Livros marcados, só eles; sem nenhum, a Fila inteira.
            onClick={() =>
              format &&
              void convert(
                chosen.length > 0
                  ? { type: "convertSelected", ids: chosen, format }
                  : { type: "convertQueue", format },
              )
            }
          >
            {converting
              ? texts.converting
              : chosen.length > 0
                ? texts.join.convert(chosen.length)
                : texts.convert}
          </Button>
        </div>
        <div className="flex items-end gap-4">
          <UpdateNotice />
          <AppVersion />
        </div>
      </footer>
      {edited && (
        <ErrorBoundary
          key={edited.id}
          fallback={() => (
            <PanelFailure text={texts.failure.edit} onRetry={() => setEditing(null)} />
          )}
        >
          <EditPanel
            book={edited}
            version={choices?.readingDirection ?? ""}
            onSave={(details, order, cover) => void save(edited.id, details, order, cover)}
            onClose={() => setEditing(null)}
          />
        </ErrorBoundary>
      )}
      {shelves.pending[0] && !conflict && (
        <ShelfDialog
          key={shelves.pending[0].folder}
          shelf={shelves.pending[0]}
          onChoose={answerShelf}
        />
      )}
      {previewed && choices && (
        <ErrorBoundary
          key={previewed.id}
          fallback={() => (
            <PanelFailure text={texts.failure.preview} onRetry={() => setPreviewing(null)} />
          )}
        >
          <Preview
            book={previewed}
            direction={choices.readingDirection}
            onKeepWhole={(image, keepWhole) =>
              send({ type: "setKeepWhole", id: previewed.id, image, keepWhole })
            }
            onClose={() => setPreviewing(null)}
          />
        </ErrorBoundary>
      )}
      {conflict && (
        <ConflictDialog
          key={conflict.id}
          book={conflict.book}
          title={conflict.device ? texts.cable.conflictTitle : texts.conflict.title}
          onChoose={resolve}
        />
      )}
    </main>
  );
}
