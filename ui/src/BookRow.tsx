import { Button } from "@base-ui/react/button";
import { Checkbox } from "@base-ui/react/checkbox";
import {
  Check,
  CircleAlert,
  CircleCheck,
  CircleSlash,
  Clock,
  ExternalLink,
  Eye,
  LoaderCircle,
  Pencil,
  TriangleAlert,
  X,
} from "lucide-react";
import { useState } from "react";

import type { CableState } from "./cable";
import type { CalibreState } from "./calibre";
import { goesByCable, openSendToKindle, type SendToKindle, type Stage } from "./core";
import { Cover } from "./Cover";
import { calibreErrorText, errorText } from "./errors";
import { SizeWarning } from "./SizeWarning";
import { texts } from "./i18n/pt-BR";
import { ProgressBar } from "./ProgressBar";
import type { QueuedBook } from "./queue";
import { checkbox } from "./styles";

const icons = {
  waiting: <Clock aria-hidden className="size-4 shrink-0 text-muted" />,
  converting: (
    <LoaderCircle aria-hidden className="size-4 shrink-0 text-accent motion-safe:animate-spin" />
  ),
  done: <CircleCheck aria-hidden className="size-4 shrink-0 text-accent" />,
  skipped: <CircleSlash aria-hidden className="size-4 shrink-0 text-muted" />,
  failed: <CircleAlert aria-hidden className="size-4 shrink-0 text-danger" />,
};

function stageText(stage: Stage) {
  switch (stage.name) {
    case "unpacking":
      return texts.stages.unpacking(stage.source);
    case "converting":
      return texts.stages.converting;
    case "writing":
      return texts.stages.writing(texts.formats[stage.format].name);
  }
}

const action =
  "cursor-pointer rounded-md border border-line px-3 py-1 text-sm font-medium text-ink hover:border-muted";

/** Todas as imagens, roláveis quando são muitas. */
function ImageList({ names }: { names: string[] }) {
  return (
    <ul
      aria-label={texts.images}
      tabIndex={0}
      className="mt-1 max-h-24 overflow-auto text-sm break-all text-muted select-text"
    >
      {names.map((name, index) => (
        <li key={index}>{name}</li>
      ))}
    </ul>
  );
}

/** O que se faz com um Livro pronto, lado a lado. */
function DoneActions({
  verdict,
  onSend,
  onSendCalibre,
  onShow,
}: {
  verdict: SendToKindle;
  /** Ausente quando o Livro não pode ir por cabo agora. */
  onSend?: () => void;
  /** Ausente sem a pasta do Calibre ou com uma entrega em andamento. */
  onSendCalibre?: () => void;
  onShow: () => void;
}) {
  const [failed, setFailed] = useState(false);

  return (
    <div className="mt-2 text-sm">
      {verdict === "tooLarge" && <p className="mb-2 text-danger">{texts.sendToKindleTooLarge}</p>}
      <div className="flex flex-wrap gap-2">
        {onSend && (
          <Button className={action} onClick={onSend}>
            {texts.cable.send}
          </Button>
        )}
        {verdict && (
          <Button
            className={`${action} inline-flex items-center gap-2`}
            onClick={() =>
              openSendToKindle().then(
                () => setFailed(false),
                () => setFailed(true),
              )
            }
          >
            {texts.sendToKindle}
            <ExternalLink aria-hidden className="size-4" />
          </Button>
        )}
        {onSendCalibre && (
          <Button className={action} onClick={onSendCalibre}>
            {texts.calibre.send}
          </Button>
        )}
        <Button className={action} onClick={onShow}>
          {texts.showBook}
        </Button>
      </div>
      {failed && <p className="mt-1 text-danger select-text">{texts.sendToKindleFailed}</p>}
    </div>
  );
}

/** Em que pé está a cópia deste Livro para o Kindle. */
function CableStatus({ state, name }: { state: CableState; name: string }) {
  if (state.step === "sending") {
    return (
      <ProgressBar
        label={texts.cable.progressLabel(name)}
        percent={Math.floor((state.done * 100) / (state.total || 1))}
      />
    );
  }
  return (
    <p className={`mt-1 text-sm ${state.step === "failed" ? "text-danger" : "text-muted"}`}>
      {state.step === "failed"
        ? errorText(state.error)
        : state.step === "sent"
          ? state.cover
            ? texts.cable.sent
            : texts.cable.sentWithoutThumbnail
          : texts.cable[state.step]}
    </p>
  );
}

function CalibreStatus({ state }: { state: CalibreState }) {
  return (
    <p className={`mt-1 text-sm ${state.step === "failed" ? "text-danger" : "text-muted"}`}>
      {state.step === "failed" ? calibreErrorText(state.error) : texts.calibre[state.step]}
    </p>
  );
}

const iconButton = "size-8 shrink-0 cursor-pointer rounded-md text-muted hover:bg-line hover:text-ink";

type Props = {
  book: QueuedBook;
  /** Muda quando a Capa precisa ser pedida de novo. */
  version: string;
  /** Muda quando o tamanho do EPUB precisa ser estimado de novo; vazio se não vai sair um. */
  estimateVersion: string;
  /** Ausente quando o Livro não pode entrar em uma Junção. */
  selected?: boolean;
  onSelect: (selected: boolean) => void;
  onUnjoin: () => void;
  onEdit: () => void;
  onPreview: () => void;
  onRemove: () => void;
  onLocate: (folder: boolean) => void;
  onShow: () => void;
  cable?: CableState;
  /** Ausente sem Kindle ligado ou com um envio em andamento. */
  onSend?: () => void;
  calibre?: CalibreState;
  onSendCalibre?: () => void;
  onConvertAnyway: () => void;
};

export function BookRow({
  book,
  version,
  estimateVersion,
  selected,
  onSelect,
  onUnjoin,
  onEdit,
  onPreview,
  onRemove,
  onLocate,
  onShow,
  cable,
  onSend,
  calibre,
  onSendCalibre,
  onConvertAnyway,
}: Props) {
  const { state } = book;
  const incomplete = state.step === "done" && state.missing.length > 0;
  const missing = state.step === "failed" && state.error.kind === "sourceNotFound";
  const removeLabel = state.step === "done" ? texts.clear(book.name) : texts.remove(book.name);
  const joined = book.parts.length > 0;
  const editable = state.step !== "done" && state.step !== "converting" && !missing;
  const series = [book.series, book.volume !== null && texts.volume(book.volume)]
    .filter(Boolean)
    .join(" · ");

  return (
    <li className="flex gap-3 rounded-lg border border-line bg-raised p-3">
      {selected !== undefined && (
        <Checkbox.Root
          aria-label={texts.join.select(book.name)}
          checked={selected}
          onCheckedChange={onSelect}
          className={`${checkbox} mt-1`}
        >
          <Checkbox.Indicator>
            <Check aria-hidden className="size-4" />
          </Checkbox.Indicator>
        </Checkbox.Root>
      )}
      <Cover
        key={book.source}
        id={book.id}
        choice={null}
        // Uma escolha do usuário não muda com o que a busca trouxer.
        busy={book.searching && book.cover === null && book.ownCover === null}
        version={`${book.cover} ${book.ownCover} ${book.webCover} ${book.parts.map((part) => part.id).join()} ${version}`}
        className="h-16 w-12"
      />
      <div className="min-w-0 flex-1">
        <p className="font-semibold break-all select-text" title={book.source}>
          {book.name}
        </p>
        {series && <p className="text-sm break-all text-muted">{series}</p>}
        {joined && <p className="text-sm text-muted">{texts.join.label(book.parts.length)}</p>}
        {/* Durante a conversão, a etapa se separa dos dados do Livro. */}
        <p
          className={`flex items-center gap-1.5 text-sm text-muted ${state.step === "converting" ? "mt-2" : ""}`}
        >
          {incomplete ? (
            <TriangleAlert aria-hidden className="size-4 shrink-0 text-danger" />
          ) : (
            icons[state.step]
          )}
          {missing
            ? texts.sourceMissing
            : incomplete
              ? texts.incomplete(state.missing.length)
              : state.step === "converting" && state.stage
                ? stageText(state.stage)
                : texts.states[state.step]}
        </p>
        {estimateVersion && state.step !== "done" && state.step !== "converting" && !missing && (
          <SizeWarning
            key={`${estimateVersion} ${book.source} ${book.parts.map((part) => part.id).join()}`}
            id={book.id}
          />
        )}
        {state.step === "converting" && (
          <ProgressBar label={texts.progressLabel(book.name)} percent={state.percent} />
        )}
        {state.step === "done" && (
          <p className="truncate text-sm text-muted select-text" title={state.book}>
            {state.book}
          </p>
        )}
        {state.step === "done" && state.bookParts.length > 1 && (
          <p className="text-sm text-muted">{texts.bookParts(state.bookParts.length)}</p>
        )}
        {incomplete && <ImageList names={state.missing} />}
        {state.step === "done" && cable && <CableStatus state={cable} name={book.name} />}
        {state.step === "done" && calibre && <CalibreStatus state={calibre} />}
        {state.step === "done" && (
          <DoneActions
            verdict={state.sendToKindle}
            onSend={goesByCable(state.book) ? onSend : undefined}
            onSendCalibre={onSendCalibre}
            onShow={onShow}
          />
        )}
        {joined && state.step !== "done" && state.step !== "converting" && (
          <Button className={`${action} mt-2`} onClick={onUnjoin}>
            {texts.join.undo}
          </Button>
        )}
        {missing && !joined && (
          <>
            <p className="text-sm break-all text-muted select-text">{book.source}</p>
            <div className="mt-2 flex flex-wrap gap-2">
              <Button className={action} onClick={() => onLocate(false)}>
                {texts.locateFile}
              </Button>
              <Button className={action} onClick={() => onLocate(true)}>
                {texts.locateFolder}
              </Button>
              <Button className={action} onClick={onRemove}>
                {texts.removeMissing}
              </Button>
            </div>
          </>
        )}
        {state.step === "failed" && !missing && (
          <div className="mt-1 text-sm text-danger">
            <p className="font-medium break-words">{errorText(state.error)}</p>
            {"names" in state.error && <ImageList names={state.error.names} />}
            {state.error.kind === "corruptImages" && (
              <Button
                className="mt-2 cursor-pointer rounded-md border border-line bg-raised px-3 py-1.5 font-medium text-ink hover:border-muted"
                onClick={onConvertAnyway}
              >
                {texts.convertAnyway}
              </Button>
            )}
            {"detail" in state.error && (
              <details className="mt-1 text-muted">
                <summary className="cursor-pointer">{texts.detail}</summary>
                <p className="max-h-20 overflow-auto break-all select-text">{state.error.detail}</p>
              </details>
            )}
          </div>
        )}
      </div>
      {editable && (
        <Button
          className={iconButton}
          aria-label={texts.preview.open(book.name)}
          title={texts.preview.open(book.name)}
          onClick={onPreview}
        >
          <Eye aria-hidden className="mx-auto size-4" />
        </Button>
      )}
      {editable && (
        <Button
          className={iconButton}
          aria-label={texts.edit.open(book.name)}
          title={texts.edit.open(book.name)}
          onClick={onEdit}
        >
          <Pencil aria-hidden className="mx-auto size-4" />
        </Button>
      )}
      {state.step !== "converting" && (
        <Button
          className={iconButton}
          aria-label={removeLabel}
          title={removeLabel}
          onClick={onRemove}
        >
          <X aria-hidden className="mx-auto size-4" />
        </Button>
      )}
    </li>
  );
}
