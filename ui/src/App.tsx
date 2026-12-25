import { Button } from "@base-ui/react/button";
import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { BookOpen } from "lucide-react";
import { useCallback, useEffect, useReducer, useState } from "react";

import { AdvancedOptions } from "./AdvancedOptions";
import { BookRow } from "./BookRow";
import { ConflictDialog } from "./ConflictDialog";
import {
  execute,
  type Adjustments,
  type Choice,
  type CoreCommand,
  type CoreEvent,
  type Format,
} from "./core";
import { errorText } from "./errors";
import { ProfileSelect, type Profiles } from "./ProfileSelect";
import { texts } from "./i18n/pt-BR";
import { queueReducer } from "./queue";
import { primary, quiet } from "./styles";

const formats: Format[] = ["mobi", "azw3", "epub"];

export function App() {
  const [books, dispatch] = useReducer(queueReducer, []);
  const [converting, setConverting] = useState(false);
  const [broken, setBroken] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);
  const [profiles, setProfiles] = useState<Profiles | null>(null);
  // Converter espera a escolha ser gravada, para não sair no Perfil anterior.
  const [saving, setSaving] = useState(false);

  // Vazio até o núcleo dizer qual foi a última escolha.
  const [format, setChosenFormat] = useState<Format | null>(null);
  const [formatNotSaved, setFormatNotSaved] = useState(false);

  const [adjustments, setAdjustments] = useState<Adjustments | null>(null);
  const [conflict, setConflict] = useState<{ id: number; book: string } | null>(null);
  const [destination, setDestination] = useState<{ folder: string; custom: boolean } | null>(null);

  const receive = useCallback((event: CoreEvent) => {
    switch (event.type) {
      case "conflict":
        setConflict(event);
        break;
      case "settings":
        setChosenFormat(event.settings.format);
        setAdjustments(event.settings.adjustments);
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
      default:
        dispatch(event);
    }
  }, []);

  const send = useCallback(
    async (command: CoreCommand) => {
      setBroken(null);
      try {
        await execute(command, receive);
      } catch (error) {
        setBroken(`${texts.errors.unexpected()} ${String(error)}`);
      }
    },
    [receive],
  );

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

  async function changeAdjustments(chosen: Adjustments) {
    setAdjustments(chosen);
    setSaving(true);
    await send({ type: "setAdjustments", adjustments: chosen });
    setSaving(false);
  }

  // A janela do Windows escolhe arquivos ou pastas, nunca os dois.
  async function chooseFiles() {
    const paths = await open({
      title: texts.filesDialogTitle,
      multiple: true,
      filters: [
        { name: texts.dialogFilter, extensions: ["cbz", "zip", "jpg", "jpeg", "png", "webp"] },
      ],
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

  function resolve(choice: Choice, applyToAll: boolean) {
    if (!conflict) return;
    setConflict(null);
    void send({ type: "resolveConflict", id: conflict.id, choice, applyToAll });
  }

  async function start() {
    if (!format) return;
    setConverting(true);
    await send({ type: "convertQueue", format });
    setConverting(false);
  }

  const count = (step: "done" | "failed" | "skipped") =>
    books.filter((b) => b.state.step === step).length;
  const done = count("done");
  const failed = count("failed");
  const skipped = count("skipped");
  // Os que falharam ou foram pulados podem ser tentados de novo.
  const pending = books.length - done;

  return (
    <main className="flex h-full flex-col gap-4 p-6">
      <section
        className={`flex min-h-0 flex-1 flex-col gap-3 rounded-xl border-2 border-dashed p-3 ${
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
              <h1 className="font-semibold">{texts.queue(books.length)}</h1>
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
              {books.map((book) => (
                <BookRow
                  key={book.id}
                  book={book}
                  onRemove={() => void send({ type: "remove", id: book.id })}
                />
              ))}
            </ul>
          </>
        )}
      </section>

      <div aria-live="polite" className="text-sm empty:hidden">
        {broken !== null && <p className="break-words text-danger select-text">{broken}</p>}
        {!converting && done + failed + skipped > 0 && (
          <p>{texts.summary(done, failed, skipped)}</p>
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

      {adjustments && (
        <AdvancedOptions
          adjustments={adjustments}
          original={profiles?.selected === "original"}
          disabled={converting}
          onChange={changeAdjustments}
        />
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
          <Button
            className={`${primary} ml-auto`}
            disabled={!format || pending === 0 || converting || saving}
            onClick={start}
          >
            {converting ? texts.converting : texts.convert}
          </Button>
        </div>
      </footer>
      {conflict && <ConflictDialog key={conflict.id} book={conflict.book} onChoose={resolve} />}
    </main>
  );
}
