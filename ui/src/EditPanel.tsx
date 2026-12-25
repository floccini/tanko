import { Button } from "@base-ui/react/button";
import { Dialog } from "@base-ui/react/dialog";
import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import { open } from "@tauri-apps/plugin-dialog";
import { X } from "lucide-react";
import { useEffect, useId, useState } from "react";

import { listImages, type CoverChoice, type Details, type ImageRef } from "./core";
import { Cover } from "./Cover";
import { PartList } from "./PartList";
import { texts } from "./i18n/pt-BR";
import type { QueuedBook } from "./queue";
import { quiet } from "./styles";

type Props = {
  book: QueuedBook;
  /** Muda quando as miniaturas precisam ser pedidas de novo. */
  version: string;
  onSave: (
    details: Details | null,
    order: number[] | null,
    cover: CoverChoice | null,
  ) => void;
  onClose: () => void;
};

const input = "w-full rounded-md border border-line bg-raised px-3 py-2 text-sm text-ink";

/** Os dados e a Capa de um Livro, ao lado da Fila. */
export function EditPanel({ book, version, onSave, onClose }: Props) {
  const [title, setTitle] = useState(book.title);
  const [series, setSeries] = useState(book.series);
  const [volume, setVolume] = useState(book.volume?.toString() ?? "");
  // `undefined` enquanto não for digitado: a busca pode preenchê-lo com o painel aberto.
  const [typedAuthor, setAuthor] = useState<string>();
  const author = typedAuthor ?? book.author;
  // `undefined` enquanto não for escolhida: a capa da internet pode chegar com
  // o painel aberto.
  const [picked, setPicked] = useState<CoverChoice>();
  // O arquivo escolhido neste painel, que ainda não foi salvo.
  const [file, setFile] = useState<CoverChoice | null>(null);
  // `null` é uma Fonte que não pôde ser lida.
  const [images, setImages] = useState<ImageRef[] | null>();
  const [parts, setParts] = useState(book.parts);
  const coverLabel = useId();

  useEffect(() => {
    let current = true;
    listImages(book.id).then(
      (found) => current && setImages(found),
      () => current && setImages(null),
    );
    return () => void (current = false);
  }, [book.id]);

  function save(event: React.FormEvent) {
    event.preventDefault();
    const details = { title, series, volume: volume === "" ? null : Number(volume), author };
    const changed =
      title !== book.title ||
      series !== book.series ||
      details.volume !== book.volume ||
      author !== book.author;
    const reordered = parts.some((part, index) => part.id !== book.parts[index]?.id);
    onSave(
      changed ? details : null,
      reordered ? parts.map((part) => part.id) : null,
      chosen && JSON.stringify(chosen) !== JSON.stringify(current) ? chosen : null,
    );
  }

  // Em uma Junção, as imagens seguem a ordem que está na tela. A chave de cada
  // uma começa pelo número da Fonte dela.
  const position = (key: string) => parts.findIndex((part) => key.startsWith(`${part.id}/`));
  const ordered = images?.toSorted((a, b) => position(a.key) - position(b.key));

  // A opção marcada. Uma imagem que saiu da Fonte vale como a primeira, igual à
  // conversão.
  const inSource = (key: string) => ordered?.find((image) => image.key === key)?.key;
  const fallback = book.webCover !== null ? "web" : ordered && `page:${ordered[0]?.key}`;
  const current: CoverChoice | undefined =
    book.ownCover !== null
      ? { from: "file", path: "" }
      : book.cover !== null && inSource(book.cover)
        ? { from: "page", image: book.cover }
        : { from: "automatic" };
  // Sem capa da internet, a primeira imagem é o padrão, e não uma escolha.
  const chosen: CoverChoice | undefined =
    picked?.from === "page" && book.webCover === null && picked.image === ordered?.[0]?.key
      ? { from: "automatic" }
      : picked;
  const shown = chosen ?? current;
  const selected =
    shown.from === "file"
      ? "file"
      : shown.from === "page"
        ? `page:${shown.image}`
        : fallback;
  function pick(value: string) {
    if (value === "web") setPicked({ from: "automatic" });
    else if (value === "file") setPicked(file ?? undefined);
    else setPicked({ from: "page", image: value.slice("page:".length) });
  }

  // Em uma Junção, a grade mostra só a primeira imagem de cada Capítulo: com
  // todas elas, a tela trava. Uma Capa já escolhida que não é a primeira de um
  // Capítulo continua à vista.
  const firsts = parts.map((part) => ordered?.find((image) => image.key.startsWith(`${part.id}/`)));
  const offered =
    parts.length === 0
      ? ordered
      : ordered?.filter(
          (image) =>
            firsts.includes(image) || (current.from === "page" && current.image === image.key),
        );

  async function chooseImage() {
    const path = await open({
      title: texts.edit.imageDialogTitle,
      filters: [{ name: texts.edit.images, extensions: ["jpg", "jpeg", "png", "webp"] }],
    });
    if (!path) return;
    const found: CoverChoice = { from: "file", path };
    setFile(found);
    setPicked(found);
  }

  return (
    <Dialog.Root open modal={false} disablePointerDismissal onOpenChange={(open) => !open && onClose()}>
      <Dialog.Portal>
        <Dialog.Popup className="fixed inset-y-0 right-0 flex w-80 max-w-full flex-col border-l border-line bg-surface text-ink shadow-lg">
          <div className="flex items-center justify-between gap-3 p-4 pb-2">
            <Dialog.Title className="font-semibold">{texts.edit.title}</Dialog.Title>
            <Dialog.Close
              aria-label={texts.edit.close}
              title={texts.edit.close}
              className="size-8 shrink-0 cursor-pointer rounded-md text-muted hover:bg-line hover:text-ink"
            >
              <X aria-hidden className="mx-auto size-4" />
            </Dialog.Close>
          </div>
          <form className="flex min-h-0 flex-1 flex-col" onSubmit={save}>
            <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto px-4 pb-4">
              <Field label={texts.edit.name}>
                {(id) => (
                  <input
                    id={id}
                    className={input}
                    value={title}
                    onChange={(event) => setTitle(event.target.value)}
                  />
                )}
              </Field>
              <div className="flex gap-2">
                <div className="min-w-0 flex-1">
                  <Field label={texts.edit.series}>
                    {(id) => (
                      <input
                        id={id}
                        className={input}
                        value={series}
                        onChange={(event) => setSeries(event.target.value)}
                      />
                    )}
                  </Field>
                </div>
                <div className="w-20 shrink-0">
                  <Field label={texts.edit.volume}>
                    {(id) => (
                      <input
                        id={id}
                        className={input}
                        inputMode="numeric"
                        value={volume}
                        onChange={(event) =>
                          setVolume(event.target.value.replace(/\D/g, "").slice(0, 3))
                        }
                      />
                    )}
                  </Field>
                </div>
              </div>
              <p className="text-sm text-muted">{texts.edit.help}</p>
              <Field label={texts.edit.author}>
                {(id) => (
                  <input
                    id={id}
                    className={input}
                    value={author}
                    placeholder="Tankō"
                    onChange={(event) => setAuthor(event.target.value)}
                  />
                )}
              </Field>
              {parts.length > 0 && <PartList parts={parts} onChange={setParts} />}
              <span id={coverLabel} className="text-sm font-medium">
                {texts.edit.cover}
              </span>
              {images === null && (
                <p className="text-sm text-danger">{texts.edit.noImages}</p>
              )}
              {images === undefined && <p className="text-sm text-muted">{texts.edit.loading}</p>}
              {parts.length > 0 && <p className="text-sm text-muted">{texts.edit.joinedCover}</p>}
              <Button className={`${quiet} self-start`} onClick={chooseImage}>
                {texts.edit.chooseImage}
              </Button>
              <RadioGroup
                aria-labelledby={coverLabel}
                className="grid grid-cols-3 gap-2"
                value={selected ?? null}
                onValueChange={(value) => pick(String(value))}
              >
                {book.webCover !== null && (
                  <Option value="web" label={texts.edit.webCover} caption={texts.edit.web}>
                    <Cover
                      id={book.id}
                      choice={{ from: "automatic" }}
                      version={book.webCover}
                      className="aspect-[3/4] w-full"
                    />
                  </Option>
                )}
                {(file || book.ownCover !== null) && (
                  <Option value="file" label={texts.edit.ownCover} caption={texts.edit.own}>
                    <Cover
                      id={book.id}
                      // Sem arquivo novo, é a Capa atual.
                      choice={file}
                      version={book.ownCover ?? ""}
                      className="aspect-[3/4] w-full"
                    />
                  </Option>
                )}
                {offered?.map((image) => {
                  const index = ordered?.indexOf(image) ?? 0;
                  const chapter = firsts.indexOf(image);
                  return (
                    <Option
                      key={image.key}
                      value={`page:${image.key}`}
                      label={texts.edit.image(index + 1, image.name)}
                      title={image.name}
                      caption={
                        parts.length === 0
                          ? index + 1
                          : chapter < 0
                            ? texts.edit.current
                            : chapter + 1
                      }
                    >
                      <Cover
                        id={book.id}
                        choice={{ from: "page", image: image.key }}
                        version={version}
                        className="aspect-[3/4] w-full"
                      />
                    </Option>
                  );
                })}
              </RadioGroup>
              {book.webCover !== null && (
                <p className="text-sm text-muted">{texts.edit.webCredit}</p>
              )}
            </div>
            <div className="flex justify-end gap-2 border-t border-line p-3">
              <Button className={quiet} onClick={onClose}>
                {texts.edit.cancel}
              </Button>
              <Button type="submit" className={quiet}>
                {texts.edit.save}
              </Button>
            </div>
          </form>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

type OptionProps = {
  value: string;
  label: string;
  title?: string;
  caption: React.ReactNode;
  children: React.ReactNode;
};

/** Uma opção de Capa: a miniatura e o que ela é. */
function Option({ value, label, title, caption, children }: OptionProps) {
  return (
    <Radio.Root
      value={value}
      aria-label={label}
      title={title ?? label}
      className="flex cursor-pointer flex-col items-center gap-1 rounded-md border-2 border-transparent p-1 text-xs text-muted hover:border-line data-[checked]:border-accent data-[checked]:font-semibold data-[checked]:text-ink"
    >
      {children}
      {caption}
    </Radio.Root>
  );
}

function Field({ label, children }: { label: string; children: (id: string) => React.ReactNode }) {
  const id = useId();
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-sm font-medium">
        {label}
      </label>
      {children(id)}
    </div>
  );
}
