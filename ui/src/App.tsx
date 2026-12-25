import { Button } from "@base-ui/react/button";
import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { BookOpen } from "lucide-react";
import { useCallback, useEffect, useReducer, useState } from "react";

import { AdvancedOptions, type Reading } from "./AdvancedOptions";
import { BookRow, errorText } from "./BookRow";
import { execute, type CoreCommand, type CoreEvent, type Format } from "./core";
import { ProfileSelect, type Profiles } from "./ProfileSelect";
import { texts } from "./i18n/pt-BR";
import { queueReducer } from "./queue";

const button =
  "rounded-md px-4 py-2 text-sm font-medium cursor-pointer data-[disabled]:cursor-default data-[disabled]:opacity-50";
const primary = `${button} bg-accent text-on-accent hover:brightness-110`;
const quiet = `${button} border border-line bg-raised hover:border-muted`;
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

  const [reading, setReading] = useState<Reading | null>(null);

  const receive = useCallback((event: CoreEvent) => {
    if (event.type === "settings") {
      setChosenFormat(event.settings.format);
      setReading(event.settings);
      setFormatNotSaved(false);
    } else if (event.type === "settingsNotSaved") {
      setFormatNotSaved(true);
    } else if (event.type === "profiles") {
      setProfiles({ list: event.profiles, selected: event.selected });
    } else if (event.type === "rejected") {
      setBroken(errorText(event.error));
    } else {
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

  // A conversão lê estas escolhas do disco: se não gravar, a tela volta à anterior.
  async function changeReading(command: CoreCommand, change: Partial<Reading>) {
    setReading((current) => current && { ...current, ...change });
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

  async function start() {
    if (!format) return;
    setConverting(true);
    await send({ type: "convertQueue", format });
    setConverting(false);
  }

  const count = (step: "done" | "failed") => books.filter((b) => b.state.step === step).length;
  const done = count("done");
  const failed = count("failed");
  // Os que falharam podem ser tentados de novo.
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
        {broken !== null && (
          <p className="text-danger select-text">{broken}</p>
        )}
        {!converting && done + failed > 0 && <p>{texts.summary(done, failed)}</p>}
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
        <p className="text-sm text-muted">{texts.destination}</p>
        <div className="flex flex-wrap items-end justify-between gap-4">
          {profiles && (
            <ProfileSelect profiles={profiles} disabled={converting} onChange={changeProfile} />
          )}
          {reading && (
            <AdvancedOptions
              reading={reading}
              keepsImages={profiles?.selected === "original"}
              disabled={converting}
              onDirection={(direction) =>
                void changeReading(
                  { type: "setReadingDirection", direction },
                  { readingDirection: direction },
                )
              }
              onDoublePages={(doublePages) =>
                void changeReading({ type: "setDoublePages", doublePages }, { doublePages })
              }
            />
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
    </main>
  );
}
