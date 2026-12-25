import { ImageOff } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { thumbnail } from "./core";

type Props = {
  id: number;
  /** A chave da imagem; `null` é a Capa atual. */
  image: string | null;
  /** Muda quando a miniatura precisa ser pedida de novo. */
  version?: string;
  className: string;
};

/** A miniatura de uma imagem como ficaria de Capa, pedida só quando aparece. */
export function Cover({ id, image, version, className }: Props) {
  const box = useRef<HTMLSpanElement>(null);
  const [seen, setSeen] = useState(false);
  // `null` é uma imagem que não pôde ser lida; `undefined`, ainda não chegou.
  const [url, setUrl] = useState<string | null>();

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
    thumbnail(id, image).then(
      (found) => current && setUrl(found),
      () => current && setUrl(null),
    );
    return () => void (current = false);
  }, [seen, id, image, version]);

  return (
    <span
      ref={box}
      className={`flex shrink-0 items-center justify-center overflow-hidden rounded bg-line ${className}`}
    >
      {url && <img src={url} alt="" className="size-full object-contain" />}
      {url === null && <ImageOff aria-hidden className="size-4 text-muted" />}
    </span>
  );
}
