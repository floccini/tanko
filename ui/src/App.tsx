import { Button } from "@base-ui/react/button";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { BookOpen } from "lucide-react";
import { useCallback, useEffect, useReducer, useState } from "react";

import { BookRow, errorText } from "./BookRow";
import { execute, type CoreCommand, type CoreEvent } from "./core";
import { ProfileSelect, type Profiles } from "./ProfileSelect";
import { texts } from "./i18n/pt-BR";
import { queueReducer } from "./queue";

const button =
  "rounded-md px-4 py-2 text-sm font-medium cursor-pointer data-[disabled]:cursor-default data-[disabled]:opacity-50";
const primary = `${button} bg-accent text-on-accent hover:brightness-110`;
const quiet = `${button} border border-line bg-raised hover:border-muted`;

export function App() {
  const [books, dispatch] = useReducer(queueReducer, []);
  const [converting, setConverting] = useState(false);
  const [broken, setBroken] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);
  const [profiles, setProfiles] = useState<Profiles | null>(null);
  // Converter espera a escolha ser gravada, para não sair no Perfil anterior.
  const [saving, setSaving] = useState(false);

  const receive = useCallback((event: CoreEvent) => {
    if (event.type === "profiles") {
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

  useEffect(() => void send({ type: "listProfiles" }), [send]);

  async function changeProfile(id: string) {
    // Mostra a escolha já; o núcleo responde com o que ficou gravado.
    setProfiles((current) => current && { ...current, selected: id });
    setSaving(true);
    await send({ type: "selectProfile", id });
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
    setConverting(true);
    await send({ type: "convertQueue" });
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

      <footer className="flex flex-col gap-3">
        <p className="text-sm text-muted">{texts.destination}</p>
        <div className="flex flex-wrap items-end justify-between gap-4">
          {profiles && (
            <ProfileSelect profiles={profiles} disabled={converting} onChange={changeProfile} />
          )}
          <Button
            className={`${primary} ml-auto`}
            disabled={pending === 0 || converting || saving}
            onClick={start}
          >
            {converting ? texts.converting : texts.convert}
          </Button>
        </div>
      </footer>
    </main>
  );
}
