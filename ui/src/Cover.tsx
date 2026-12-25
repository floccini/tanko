import { ImageOff, LoaderCircle } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { thumbnail, type CoverChoice } from "./core";
import { texts } from "./i18n/pt-BR";

type Props = {
  id: number;
  /** A opção de Capa; `null` é a atual. */
  choice: CoverChoice | null;
  /** Muda quando a miniatura precisa ser pedida de novo. */
  version?: string;
  /** A Capa ainda pode mudar: a internet está sendo consultada. */
  busy?: boolean;
  className: string;
};

/** A miniatura de uma imagem como ficaria de Capa, pedida só quando aparece. */
export function Cover({ id, choice, version, busy = false, className }: Props) {
  // O objeto muda a cada desenho; o que ele diz, não.
  const asked = JSON.stringify(choice);
  const box = useRef<HTMLSpanElement>(null);
  const [seen, setSeen] = useState(false);
  // `null` é uma imagem que não pôde ser lida; `undefined`, ainda não chegou.
  const [url, setUrl] = useState<string | null>();
  // De que pedido é a imagem na tela.
  const request = `${asked} ${version}`;
  const [shown, setShown] = useState<string>();
  // Depois de uma busca, o loader só sai quando a miniatura nova chega.
  const [searched, setSearched] = useState(busy);
  if (busy && !searched) setSearched(true);
  if (!busy && searched && shown === request) setSearched(false);
  const loading = busy || searched;

  useEffect(() => {
    const observer = new IntersectionObserver(
      (entries) => entries.some((entry) => entry.isIntersecting) && setSeen(true),
      { rootMargin: "100px" },
    );
    if (box.current) observer.observe(box.current);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!seen) return;
    let current = true;
    const show = (found: string | null) => {
      if (!current) return;
      setUrl(found);
      setShown(`${asked} ${version}`);
    };
    thumbnail(id, JSON.parse(asked) as CoverChoice | null).then(show, () => show(null));
    return () => void (current = false);
  }, [seen, id, asked, version]);

  return (
    <span
      ref={box}
      className={`relative flex shrink-0 items-center justify-center overflow-hidden rounded bg-line ${className}`}
    >
      {url && <img src={url} alt="" className="size-full object-contain" />}
      {url === null && !loading && <ImageOff aria-hidden className="size-4 text-muted" />}
      {loading && (
        <span
          role="status"
          aria-label={texts.searchingCover}
          className="absolute inset-0 flex items-center justify-center bg-surface/75"
        >
          <LoaderCircle aria-hidden className="size-5 animate-spin text-ink" />
        </span>
      )}
    </span>
  );
}
