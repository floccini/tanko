//! O preview antes de converter: cada imagem da Fonte ao lado das Páginas que
//! a conversão gravaria. Nada é gravado.

use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicU64, Ordering},
};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use image::ImageFormat;

use crate::{
    BookId, Core, Error, Event, Format, PagesKey,
    adjust::Histogram,
    book, page, preview,
    source::{Pages, Source},
};

/// O preview aberto. A Fonte fica aberta e o Livro medido, para folhear sem
/// refazer isso a cada imagem.
#[derive(Default)]
pub struct Previews {
    open: Mutex<Option<Open>>,
    /// O maior preview já fechado.
    closed: AtomicU64,
}

/// A imagem da Fonte e as Páginas dela, prontas para o [`Event::Preview`].
struct Shown {
    original: String,
    mime: &'static str,
    pages: Vec<String>,
    keep_whole: Option<bool>,
}

struct Open {
    session: u64,
    key: PagesKey,
    pages: Pages,
    treatment: book::Treatment,
}

impl Previews {
    pub fn close(&self, session: u64) {
        // Quem está medindo vê e desiste.
        self.closed.fetch_max(session, Ordering::Relaxed);
        // Sem esperar: quem está com a trava solta a Fonte ao terminar, e o
        // fechamento pode vir de dentro de quem recebe os eventos dele.
        if let Ok(mut open) = self.open.try_lock()
            && open.as_ref().is_some_and(|open| open.session <= session)
        {
            *open = None;
        }
    }

    fn is_closed(&self, session: u64) -> bool {
        session <= self.closed.load(Ordering::Relaxed)
    }
}

impl Core {
    pub(crate) fn preview_image(
        &self,
        id: BookId,
        image: String,
        session: u64,
        on_event: &mut dyn FnMut(Event),
    ) {
        let Some(source) = self.queue().get(id).map(|e| e.source.clone()) else {
            return;
        };
        let event = match preview(|| self.show(id, source, &image, session, on_event)) {
            Ok(Some(Shown {
                original,
                mime,
                pages,
                keep_whole,
            })) => Event::Preview {
                id,
                image,
                original,
                mime,
                pages,
                keep_whole,
            },
            // O preview foi fechado: não há a quem responder.
            Ok(None) => return,
            Err(error) => Event::ImagePreviewFailed { id, image, error },
        };
        on_event(event);
    }

    /// `None` se o preview foi fechado.
    fn show(
        &self,
        id: BookId,
        source: Source,
        image: &str,
        session: u64,
        on_event: &mut dyn FnMut(Event),
    ) -> Result<Option<Shown>, Error> {
        let previews = &self.previews;
        let mut open = previews.open.lock().unwrap_or_else(PoisonError::into_inner);
        if previews.is_closed(session) {
            return Ok(None);
        }
        let (profile, key) = self.pages_key(source);
        // Retirado enquanto é usado: um pânico não deixa uma Fonte pela metade.
        let kept = open.take().filter(|o| o.session == session && o.key == key);
        let mut current = match kept {
            Some(current) => current,
            None => {
                let options = book::Options {
                    profile,
                    adjustments: key.adjustments,
                    // O Formato não muda as Páginas.
                    format: Format::default(),
                    direction: key.direction,
                    double_pages: key.double_pages,
                    skip_corrupt: true,
                };
                let mut pages = Pages::open(&key.source)?;
                let mut tones = Histogram::default();
                let total = if book::Treatment::measures(&options) {
                    pages.len()
                } else {
                    0
                };
                for index in 0..total {
                    // O que não puder ser lido fica fora, como na conversão.
                    if let Ok((_, data)) = pages.read(index) {
                        page::measure(&data, options.profile, &options.adjustments, &mut tones);
                    }
                    on_event(Event::Measuring {
                        id,
                        done: index + 1,
                        total,
                    });
                    if previews.is_closed(session) {
                        return Ok(None);
                    }
                }
                let treatment = book::Treatment::new(&mut pages, &options, &tones);
                Open {
                    session,
                    key,
                    pages,
                    treatment,
                }
            }
        };
        // Lido a cada imagem: a marca muda sem medir o Livro de novo.
        let marked = (self.queue().get(id)).is_some_and(|e| e.whole.contains(image));
        let shown = current.render(image, marked);
        *open = (!previews.is_closed(session)).then_some(current);
        shown.map(Some)
    }
}

impl Open {
    fn render(&mut self, image: &str, marked: bool) -> Result<Shown, Error> {
        let index = (0..self.pages.len())
            .find(|&i| self.pages.key(i).0 == image)
            .ok_or(Error::SourceNotFound)?;
        let (name, data) = self.pages.read(index)?;
        let original = BASE64.encode(&data);
        let mime = image::guess_format(&data)
            .map_or("application/octet-stream", |f: ImageFormat| {
                f.to_mime_type()
            });
        let keep_whole = self.treatment.may_keep_whole(&data).then_some(marked);
        let pages = self
            .treatment
            .pages(&name, data, keep_whole == Some(true))?;
        Ok(Shown {
            original,
            mime,
            pages: pages.iter().map(|page| BASE64.encode(&page.jpeg)).collect(),
            keep_whole,
        })
    }
}
