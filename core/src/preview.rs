//! O preview antes de converter: cada imagem da Fonte ao lado das Páginas que
//! a conversão gravaria. Nada é gravado.

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    thread,
};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use image::ImageFormat;

use crate::{
    BookId, Core, Error, Event, Format, PagesKey,
    adjust::Histogram,
    book, page, preview,
    profile::Profile,
    source::{Pages, Source},
};

/// Quantas imagens a primeira resposta olha, antes de o Livro ser medido.
const SAMPLES: usize = 16;
/// De quantas em quantas imagens a medição avisa onde está.
const BATCH: usize = 15;

/// O preview aberto. A Fonte fica aberta, para folhear sem abri-la a cada
/// imagem.
#[derive(Default)]
pub struct Previews {
    open: Mutex<Option<Open>>,
    /// O Livro inteiro já medido. Separado de `open`, para as imagens serem
    /// pedidas enquanto a medição anda.
    measured: Mutex<Option<Measured>>,
    /// O maior preview já fechado.
    closed: AtomicU64,
}

/// A imagem da Fonte e as Páginas dela, prontas para o [`Event::Preview`].
struct Shown {
    original: String,
    mime: &'static str,
    pages: Vec<String>,
    keep_whole: Option<bool>,
    exact: bool,
}

struct Open {
    session: u64,
    key: PagesKey,
    pages: Pages,
    /// O que a amostra diz do Livro, usado até ele ser medido.
    sampled: Option<Arc<book::Treatment>>,
}

struct Measured {
    session: u64,
    key: PagesKey,
    treatment: Arc<book::Treatment>,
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
        let mut measured = self.measured();
        if measured.as_ref().is_some_and(|m| m.session <= session) {
            *measured = None;
        }
    }

    fn measured(&self) -> std::sync::MutexGuard<'_, Option<Measured>> {
        self.measured.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// O Livro medido deste preview, se as escolhas não mudaram desde então.
    fn treatment(&self, session: u64, key: &PagesKey) -> Option<Arc<book::Treatment>> {
        let measured = self.measured();
        let found = measured
            .as_ref()
            .filter(|m| m.session == session && m.key == *key);
        found.map(|m| Arc::clone(&m.treatment))
    }

    fn keep(&self, session: u64, key: PagesKey, treatment: Arc<book::Treatment>) {
        let mut measured = self.measured();
        if !self.is_closed(session) {
            *measured = Some(Measured {
                session,
                key,
                treatment,
            });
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
        let event = match preview(|| self.show(id, source, &image, session)) {
            Ok(Some(Shown {
                original,
                mime,
                pages,
                keep_whole,
                exact,
            })) => Event::Preview {
                id,
                image,
                original,
                mime,
                pages,
                keep_whole,
                exact,
            },
            // O preview foi fechado: não há a quem responder.
            Ok(None) => return,
            Err(error) => Event::ImagePreviewFailed { id, image, error },
        };
        on_event(event);
    }

    pub(crate) fn measure_preview(
        &self,
        id: BookId,
        session: u64,
        on_event: &mut dyn FnMut(Event),
    ) {
        let Some(source) = self.queue().get(id).map(|e| e.source.clone()) else {
            return;
        };
        // Uma Fonte que não abre é explicada no pedido de cada imagem.
        let measured = preview(|| self.measure_book(id, source, session, on_event));
        if measured.is_ok_and(|done| done) {
            on_event(Event::Measured { id });
        }
    }

    /// `false` se o preview foi fechado.
    fn measure_book(
        &self,
        id: BookId,
        source: Source,
        session: u64,
        on_event: &mut dyn FnMut(Event),
    ) -> Result<bool, Error> {
        let previews = &self.previews;
        let (profile, key) = self.pages_key(source);
        if previews.treatment(session, &key).is_none() {
            let options = options(profile, &key);
            // Outra leitura da Fonte, para não disputar a de quem folheia.
            let mut pages = Pages::open(&key.source)?;
            let all: Vec<usize> = (0..pages.len()).collect();
            let mut measure = Measure::default();
            for batch in all.chunks(BATCH) {
                if previews.is_closed(session) {
                    return Ok(false);
                }
                measure.add(&mut pages, batch, &options);
                on_event(Event::Measuring {
                    id,
                    done: measure.seen,
                    total: all.len(),
                });
            }
            previews.keep(session, key, Arc::new(measure.treatment(&options)));
        }
        Ok(!previews.is_closed(session))
    }

    /// `None` se o preview foi fechado.
    fn show(
        &self,
        id: BookId,
        source: Source,
        image: &str,
        session: u64,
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
            None => Open {
                session,
                pages: Pages::open(&key.source)?,
                key,
                sampled: None,
            },
        };
        let (treatment, exact) = match previews.treatment(session, &current.key) {
            Some(treatment) => (treatment, true),
            None => current.sample(&options(profile, &current.key)),
        };
        // Lido a cada imagem: a marca muda sem medir o Livro de novo.
        let marked = (self.queue().get(id)).is_some_and(|e| e.whole.contains(image));
        let shown = current.render(image, marked, &treatment, exact);
        *open = (!previews.is_closed(session)).then_some(current);
        shown.map(Some)
    }
}

/// Como o preview trata as imagens com o Perfil e as escolhas de `key`.
fn options(profile: &'static Profile, key: &PagesKey) -> book::Options {
    book::Options {
        profile,
        adjustments: key.adjustments,
        // O Formato não muda as Páginas.
        format: Format::default(),
        direction: key.direction,
        double_pages: key.double_pages,
        skip_corrupt: true,
    }
}

/// O que se mede das imagens antes de virarem Páginas.
#[derive(Default)]
struct Measure {
    tones: Histogram,
    seen: usize,
    landscape: usize,
}

impl Measure {
    /// Lê as imagens uma a uma e as mede em paralelo. O que não puder ser lido
    /// fica fora, como na conversão.
    fn add(&mut self, pages: &mut Pages, indices: &[usize], options: &book::Options) {
        let images: Vec<Vec<u8>> = indices
            .iter()
            .filter_map(|&index| pages.read(index).ok())
            .map(|(_, data)| data)
            .collect();
        let tones = book::Treatment::measures(options);
        // Um processador fica para quem está folheando.
        let workers = thread::available_parallelism().map_or(1, |n| n.get());
        let workers = workers.saturating_sub(1).max(1);
        thread::scope(|scope| {
            let measuring: Vec<_> = (0..workers.min(images.len()))
                .map(|first| {
                    let images = &images;
                    scope.spawn(move || {
                        let mut part = Measure::default();
                        for data in images.iter().skip(first).step_by(workers) {
                            if tones {
                                page::measure(
                                    data,
                                    options.profile,
                                    &options.adjustments,
                                    &mut part.tones,
                                );
                            }
                            part.landscape += usize::from(page::is_landscape(data));
                        }
                        part
                    })
                })
                .collect();
            for worker in measuring {
                // Um pânico aqui é falha da prévia, como no resto dela.
                let part = worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
                self.tones.merge(&part.tones);
                self.landscape += part.landscape;
            }
        });
        self.seen += indices.len();
    }

    fn treatment(&self, options: &book::Options) -> book::Treatment {
        book::Treatment::with(options, &self.tones, self.landscape * 2 > self.seen)
    }
}

impl Open {
    /// Como tratar as imagens antes de o Livro ser medido, e se isso já vale
    /// como o definitivo: num Livro pequeno, a amostra é o Livro inteiro.
    fn sample(&mut self, options: &book::Options) -> (Arc<book::Treatment>, bool) {
        let count = self.pages.len();
        let exact = count <= SAMPLES;
        if let Some(sampled) = &self.sampled {
            return (Arc::clone(sampled), exact);
        }
        let samples = count.min(SAMPLES);
        // Espalhadas pelo Livro. Num pacote que precisa ser descompactado,
        // chegar ao fim custaria o pacote inteiro: valem as primeiras.
        let picked: Vec<usize> = if self.pages.needs_unpacking() {
            (0..samples).collect()
        } else {
            (0..samples)
                .map(|i| (2 * i + 1) * count / (2 * samples))
                .collect()
        };
        let mut measure = Measure::default();
        measure.add(&mut self.pages, &picked, options);
        let sampled = Arc::new(measure.treatment(options));
        self.sampled = Some(Arc::clone(&sampled));
        (sampled, exact)
    }

    fn render(
        &mut self,
        image: &str,
        marked: bool,
        treatment: &book::Treatment,
        exact: bool,
    ) -> Result<Shown, Error> {
        let index = (0..self.pages.len())
            .find(|&i| self.pages.key(i).0 == image)
            .ok_or(Error::SourceNotFound)?;
        let (name, data) = self.pages.read(index)?;
        let original = BASE64.encode(&data);
        let mime = image::guess_format(&data)
            .map_or("application/octet-stream", |f: ImageFormat| {
                f.to_mime_type()
            });
        let keep_whole = treatment.may_keep_whole(&data).then_some(marked);
        let pages = treatment.pages(&name, data, keep_whole == Some(true))?;
        Ok(Shown {
            original,
            mime,
            pages: pages.iter().map(|page| BASE64.encode(&page.jpeg)).collect(),
            keep_whole,
            exact,
        })
    }
}
