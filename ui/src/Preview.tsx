import { Button } from "@base-ui/react/button";
import { Checkbox } from "@base-ui/react/checkbox";
import { Dialog } from "@base-ui/react/dialog";
import { Progress } from "@base-ui/react/progress";
import { Check, ChevronLeft, ChevronRight, LoaderCircle, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import {
  execute,
  listImages,
  type CoreError,
  type CoreEvent,
  type ImageRef,
  type ReadingDirection,
} from "./core";
import { errorText } from "./errors";
import { texts } from "./i18n/pt-BR";
import type { QueuedBook } from "./queue";
import { checkbox, quiet } from "./styles";

type Shown =
  | {
      image: string;
      original: string;
      pages: string[];
      keepWhole: boolean | null;
      /** Falso enquanto o Livro é medido: as Páginas ainda podem mudar um pouco. */
      exact: boolean;
    }
  | { image: string; error: CoreError };

/** Cresce a cada preview aberto, mesmo depois de a tela ser recarregada. */
let lastSession = 0;

/**
 * As imagens da Fonte e o que o núcleo prepara de cada uma. Há um pedido por
 * vez: folhear depressa só pede a imagem em que se parou. Enquanto isso, o
 * Livro inteiro é medido; no fim, a imagem na tela é pedida de novo.
 */
function usePreview(id: number, index: number) {
  // `null` é uma Fonte que não pôde ser lida.
  const [images, setImages] = useState<ImageRef[] | null>();
  const [shown, setShown] = useState<Shown>();
  const [measuring, setMeasuring] = useState<{ done: number; total: number } | null>(null);
  const wanted = useRef<string>(undefined);
  const load = useRef(() => {});
  const reload = useRef(() => {});

  wanted.current = images?.[index]?.key;

  useEffect(() => {
    lastSession = Math.max(lastSession + 1, Date.now());
    const session = lastSession;
    let open = true;
    let busy = false;
    let answered: string | undefined;
    // Uma marca mudou com um pedido em andamento: a resposta dele é velha.
    let outdated = false;
    let measured = false;
    // A imagem na tela veio antes de o Livro ser medido.
    let provisional = false;

    async function next() {
      const image = wanted.current;
      if (!open || busy || image === undefined || image === answered) return;
      busy = true;
      outdated = false;
      const after = measured;
      let answer: Shown | undefined;
      await execute({ type: "previewImage", id, image, session }, (event: CoreEvent) => {
        if (!open) return;
        if (event.type === "preview") {
          const jpeg = (data: string) => `data:image/jpeg;base64,${data}`;
          answer = {
            image,
            original: `data:${event.mime};base64,${event.original}`,
            pages: event.pages.map(jpeg),
            keepWhole: event.keepWhole,
            exact: event.exact,
          };
        }
        if (event.type === "imagePreviewFailed") answer = { image, error: event.error };
      }).catch((detail) => {
        answer = { image, error: { kind: "unreadableSource", detail: String(detail) } };
      });
      busy = false;
      provisional = !after && answer !== undefined && "exact" in answer && !answer.exact;
      // Sem resposta, o Livro saiu da Fila: não adianta pedir de novo.
      answered = outdated || (provisional && measured) ? undefined : image;
      if (!open) return;
      if (answer) setShown(answer);
      void next();
    }

    load.current = () => void next();
    reload.current = () => {
      answered = undefined;
      outdated = true;
      void next();
    };
    void execute({ type: "measurePreview", id, session }, (event: CoreEvent) => {
      if (open && event.type === "measuring") setMeasuring(event);
    })
      // A falha de uma Fonte aparece no pedido de cada imagem.
      .catch(() => {})
      .then(() => {
        if (!open) return;
        measured = true;
        setMeasuring(null);
        if (!provisional) return;
        answered = undefined;
        void next();
      });
    listImages(id).then(
      (found) => open && setImages(found),
      () => open && setImages(null),
    );
    return () => {
      open = false;
      void execute({ type: "closePreview", session }, () => {});
    };
  }, [id]);

  useEffect(() => load.current(), [images, index]);

  return { images, shown, measuring, reload };
}

type Props = {
  book: QueuedBook;
  direction: ReadingDirection;
  onKeepWhole: (image: string, keepWhole: boolean) => Promise<void>;
  onClose: () => void;
};

/** Cada imagem da Fonte ao lado das Páginas que vão sair dela. */
export function Preview({ book, direction, onKeepWhole, onClose }: Props) {
  const [index, setIndex] = useState(0);
  const { images, shown, measuring, reload } = usePreview(book.id, index);
  const count = images?.length ?? 0;
  const image = images?.[index];
  // Enquanto a imagem pedida não chega, a anterior fica na tela, apagada.
  const stale = shown?.image !== image?.key;
  const rtl = direction === "rtl";

  const go = (to: number) => setIndex(Math.max(0, Math.min(to, count - 1)));

  async function keepWhole(image: string, keep: boolean) {
    await onKeepWhole(image, keep);
    reload.current();
  }

  // As setas seguem o Sentido de leitura: no mangá, a próxima está à esquerda.
  function keys(event: React.KeyboardEvent) {
    const tag = (event.target as HTMLElement).tagName;
    if (tag === "INPUT" || tag === "SELECT") return;
    if (event.key === "ArrowLeft") go(index + (rtl ? 1 : -1));
    if (event.key === "ArrowRight") go(index + (rtl ? -1 : 1));
  }

  const step = (to: number, label: string, Icon: typeof ChevronLeft) => (
    <Button
      className={`${quiet} flex items-center`}
      aria-label={label}
      title={label}
      disabled={to < 0 || to >= count}
      focusableWhenDisabled
      onClick={() => go(to)}
    >
      <Icon aria-hidden className="size-4" />
    </Button>
  );
  const previous = step(index - 1, texts.preview.previous, rtl ? ChevronRight : ChevronLeft);
  const following = step(index + 1, texts.preview.next, rtl ? ChevronLeft : ChevronRight);

  return (
    <Dialog.Root open onOpenChange={(open) => !open && onClose()}>
      <Dialog.Portal>
        <Dialog.Popup
          className="fixed inset-0 flex flex-col gap-3 bg-surface p-4 text-ink"
          onKeyDown={keys}
        >
          <div className="flex items-center justify-between gap-3">
            <Dialog.Title className="min-w-0 truncate font-semibold" title={book.name}>
              {texts.preview.title(book.name)}
            </Dialog.Title>
            <Dialog.Close
              aria-label={texts.preview.close}
              title={texts.preview.close}
              className="size-8 shrink-0 cursor-pointer rounded-md text-muted hover:bg-line hover:text-ink"
            >
              <X aria-hidden className="mx-auto size-4" />
            </Dialog.Close>
          </div>

          {images === null ? (
            <p className="flex-1 text-sm text-danger">{texts.edit.noImages}</p>
          ) : !shown ? (
            <div role="status" className="flex flex-1 flex-col items-center justify-center gap-3">
              <LoaderCircle aria-hidden className="size-6 text-accent motion-safe:animate-spin" />
              <p className="text-sm text-muted">{texts.preview.loading}</p>
            </div>
          ) : "error" in shown ? (
            <p className="flex-1 break-all text-sm text-danger select-text">
              {errorText(shown.error)}
            </p>
          ) : (
            <div
              aria-busy={stale}
              className={`flex min-h-0 flex-1 gap-4 ${stale ? "opacity-40" : ""}`}
            >
              <Side label={texts.preview.source} grow={1}>
                <Picture src={shown.original} alt={texts.preview.sourceImage} />
              </Side>
              <div aria-hidden className="w-px shrink-0 bg-line" />
              <Side label={texts.preview.pages(shown.pages.length)} grow={shown.pages.length}>
                {/* A primeira Página fica do lado em que a leitura começa. */}
                <div dir={direction} className="flex min-h-0 flex-1 gap-2">
                  {shown.pages.map((page, number) => (
                    <figure key={number} className="flex min-w-0 flex-1 flex-col gap-1">
                      <Picture src={page} alt={texts.preview.page(number + 1)} />
                      {shown.pages.length > 1 && (
                        <figcaption className="text-center text-xs text-muted">
                          {number + 1}
                        </figcaption>
                      )}
                    </figure>
                  ))}
                </div>
                {shown.keepWhole !== null && (
                  <label className="flex cursor-pointer items-center justify-center gap-2 text-sm">
                    <Checkbox.Root
                      checked={shown.keepWhole}
                      disabled={stale}
                      onCheckedChange={(keep) => void keepWhole(shown.image, keep)}
                      className={checkbox}
                    >
                      <Checkbox.Indicator>
                        <Check aria-hidden className="size-4" />
                      </Checkbox.Indicator>
                    </Checkbox.Root>
                    {texts.preview.keepWhole}
                  </label>
                )}
              </Side>
            </div>
          )}

          {measuring && shown && "exact" in shown && !shown.exact && (
            <div className="flex flex-col gap-1">
              <p className="text-center text-xs text-muted">
                {texts.preview.measuring(measuring.done, measuring.total)}
              </p>
              <Progress.Root
                aria-label={texts.preview.measuringLabel}
                value={measuring.done}
                max={measuring.total}
              >
                <Progress.Track className="h-1 overflow-hidden rounded-full bg-line">
                  <Progress.Indicator className="h-full bg-accent transition-[width]" />
                </Progress.Track>
              </Progress.Root>
            </div>
          )}

          {image && (
            <div className="flex flex-col gap-2">
              <input
                type="range"
                aria-label={texts.preview.position}
                aria-valuetext={texts.preview.count(index + 1, count)}
                // No mangá a barra anda da direita para a esquerda.
                dir={direction}
                min={0}
                max={count - 1}
                value={index}
                onChange={(event) => go(Number(event.target.value))}
                className="w-full cursor-pointer accent-accent"
              />
              <div className="flex items-center gap-2">
                {rtl ? following : previous}
                <label className="flex min-w-0 flex-1 items-center justify-center gap-2 text-sm">
                  <span className="shrink-0 text-muted">
                    {texts.preview.count(index + 1, count)}
                  </span>
                  <select
                    aria-label={texts.preview.jump}
                    value={index}
                    onChange={(event) => go(Number(event.target.value))}
                    className="min-w-0 max-w-full rounded-md border border-line bg-raised px-2 py-1 text-ink"
                  >
                    {images.map((image, at) => (
                      <option key={image.key} value={at}>
                        {image.name}
                      </option>
                    ))}
                  </select>
                </label>
                {rtl ? previous : following}
              </div>
            </div>
          )}
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

type SideProps = { label: string; grow: number; children: React.ReactNode };

/** Um lado da comparação. Quem tem mais Páginas ganha mais largura. */
function Side({ label, grow, children }: SideProps) {
  return (
    <section
      aria-label={label}
      className="flex min-h-0 min-w-0 basis-0 flex-col gap-2"
      style={{ flexGrow: grow }}
    >
      <h2 className="text-center text-sm font-medium">{label}</h2>
      {children}
    </section>
  );
}

function Picture({ src, alt }: { src: string; alt: string }) {
  return (
    <div className="relative min-h-0 flex-1">
      <img src={src} alt={alt} className="absolute inset-0 size-full object-contain" />
    </div>
  );
}
