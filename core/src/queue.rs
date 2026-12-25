//! A Fila, na ordem em que os Livros entraram, e os Concluídos, na ordem em que
//! ficaram prontos.

use std::{
    collections::{BTreeSet, HashSet, VecDeque},
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

use crate::{
    BookId, Details, Error, Format, Info, SendToKindle, destination, natural,
    source::{self, Source},
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: BookId,
    pub source: Source,
    /// Guardado para que as correções do usuário sobrevivam ao fechamento.
    #[serde(flatten)]
    pub details: Details,
    /// Se o usuário corrigiu os dados: eles não são mais relidos da Fonte.
    #[serde(default)]
    pub edited: bool,
    /// A imagem da Fonte escolhida para a Capa.
    #[serde(default)]
    pub cover: Option<String>,
    /// A cópia da imagem do usuário escolhida para a Capa.
    #[serde(default)]
    pub own_cover: Option<String>,
    /// A cópia da capa da internet. Vale se o usuário não escolheu outra; sem
    /// nenhuma, a Capa é a primeira imagem.
    #[serde(default)]
    pub web_cover: Option<String>,
    /// As imagens marcadas com "Não dividir", pela chave. Em uma Junção, as
    /// chaves levam o número da Fonte, como as da Capa.
    #[serde(default)]
    pub whole: BTreeSet<String>,
    /// O arquivo do Livro pronto; com ele, o Livro está nos Concluídos.
    #[serde(default)]
    pub book: Option<PathBuf>,
    /// Os arquivos do Livro pronto quando ele saiu em Partes; `book` é o
    /// primeiro.
    #[serde(default)]
    pub book_parts: Vec<PathBuf>,
    /// Imagens que ficaram de fora do Livro pronto.
    #[serde(default)]
    pub missing: Vec<String>,
    /// O que o Send to Kindle faz com o Livro pronto, se ele é um EPUB.
    #[serde(default)]
    pub send_to_kindle: Option<SendToKindle>,
    /// Por que a última tentativa não deu certo.
    #[serde(default)]
    pub error: Option<Error>,
}

impl Entry {
    pub fn info(&self) -> Info {
        Info {
            name: self.details.name(),
            details: self.details.clone(),
            cover: self.cover.clone(),
            own_cover: self.own_cover.clone(),
            web_cover: self.web_cover.clone(),
            parts: match &self.source {
                Source::Joined(parts) => parts
                    .iter()
                    .map(|part| crate::Part {
                        id: part.id,
                        name: part.details.name(),
                        source: part.source.path().to_path_buf(),
                    })
                    .collect(),
                _ => Vec::new(),
            },
        }
    }

    /// A cópia que serve de Capa no lugar de uma imagem da Fonte.
    pub fn external_cover(&self) -> Option<&str> {
        let web = self.web_cover.as_ref().filter(|_| self.cover.is_none());
        self.own_cover.as_ref().or(web).map(String::as_str)
    }

    /// Põe as Fontes de uma Junção na ordem pedida. Uma lista que não traz
    /// todas, uma vez cada, não vale.
    pub fn reorder(&mut self, order: &[BookId]) {
        let Source::Joined(parts) = &mut self.source else {
            return;
        };
        let complete =
            order.len() == parts.len() && parts.iter().all(|part| order.contains(&part.id));
        if complete {
            parts.sort_by_key(|part| order.iter().position(|&id| id == part.id));
        }
    }

    /// As Fontes que este Livro leva para uma Junção.
    pub(crate) fn parts(&self) -> Vec<source::Part> {
        match &self.source {
            Source::Joined(parts) => parts.clone(),
            source => vec![source::Part {
                id: self.id,
                source: source.clone(),
                details: self.details.clone(),
                edited: self.edited,
                cover: self.cover.clone(),
                own_cover: self.own_cover.clone(),
                web_cover: self.web_cover.clone(),
            }],
        }
    }

    pub(crate) fn waiting(id: BookId, source: Source, details: Details) -> Self {
        Self {
            id,
            source,
            details,
            edited: false,
            cover: None,
            own_cover: None,
            web_cover: None,
            whole: BTreeSet::new(),
            book: None,
            book_parts: Vec::new(),
            missing: Vec::new(),
            send_to_kindle: None,
            error: None,
        }
    }
}

#[derive(Default)]
pub struct Queue {
    entries: Vec<Entry>,
    last_id: BookId,
    /// Os Livros sendo convertidos agora.
    current: HashSet<BookId>,
    /// A conversão em andamento: os Livros que ainda faltam.
    run: Option<VecDeque<Job>>,
}

/// Como um Livro foi pedido na conversão em andamento.
#[derive(Clone, Copy)]
struct Job {
    id: BookId,
    format: Format,
    /// Sai mesmo com imagens corrompidas.
    skip_corrupt: bool,
}

/// O que a conversão pode fazer agora.
pub enum Pick {
    Book(BookId, Source),
    /// Há pedidos ou Livros em andamento, mas nenhum pode começar agora.
    Wait,
    Over,
}

/// O Livro que vai ser convertido.
pub struct Next {
    pub id: BookId,
    pub source: Source,
    pub details: Details,
    pub cover: Option<String>,
    pub whole: BTreeSet<String>,
    /// Ver [`Entry::external_cover`].
    pub external_cover: Option<String>,
    pub format: Format,
    pub skip_corrupt: bool,
}

impl Queue {
    /// A Fila guardada de uma sessão anterior.
    pub fn restored(entries: Vec<Entry>) -> Self {
        Self {
            last_id: entries.iter().map(|e| e.id).max().unwrap_or(0),
            entries,
            ..Self::default()
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    fn waiting(&self, source: &Source) -> Option<BookId> {
        self.entries
            .iter()
            .find(|e| e.book.is_none() && e.source.includes(source))
            .map(|e| e.id)
    }

    /// Uma Fonte que já espera na Fila não entra de novo: devolve o Livro dela.
    pub fn add(&mut self, source: &Source, details: Details) -> Entry {
        if let Some(id) = self.waiting(source)
            && let Some(entry) = self.entries.iter().find(|e| e.id == id)
        {
            return entry.clone();
        }
        self.last_id += 1;
        let entry = Entry::waiting(self.last_id, source.clone(), details);
        self.entries.push(entry.clone());
        entry
    }

    /// O Livro sendo convertido não sai.
    pub fn remove(&mut self, id: BookId) -> bool {
        if self.current.contains(&id) {
            return false;
        }
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() < before
    }

    /// Esvazia os Concluídos e devolve quem saiu.
    pub fn clear_done(&mut self) -> Vec<BookId> {
        let done = self.entries.iter().filter(|e| e.book.is_some());
        let ids = done.map(|e| e.id).collect();
        self.entries.retain(|e| e.book.is_none());
        ids
    }

    /// Troca a Fonte de um Livro que espera. Se ela já é de outro Livro da Fila,
    /// este sai, para não haver dois.
    pub fn locate(&mut self, id: BookId, source: &Source, details: Details) -> Option<Located> {
        // Uma Junção com uma Fonte sumida é desfeita antes de localizá-la.
        let joined = matches!(self.get(id)?.source, Source::Joined(_));
        if self.current.contains(&id) || joined {
            return None;
        }
        let other = self.waiting(source).is_some_and(|other| other != id);
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.id == id && e.book.is_none())?;
        if other {
            self.entries.retain(|e| e.id != id);
            return Some(Located::Duplicate);
        }
        entry.source = source.clone();
        entry.web_cover = None;
        if !entry.edited {
            entry.details = details;
        }
        entry.error = None;
        Some(Located::Moved(Box::new(entry.clone())))
    }

    /// Reúne os Livros pedidos que esperam na Fila e devolve a Junção e quem
    /// ela substituiu. Com menos de dois, nada muda.
    pub fn join(&mut self, ids: &[BookId]) -> Option<(Entry, Vec<BookId>)> {
        let joins =
            |e: &Entry| ids.contains(&e.id) && e.book.is_none() && !self.current.contains(&e.id);
        let at = self.entries.iter().position(joins)?;
        let mut chosen: Vec<&Entry> = self.entries.iter().filter(|e| joins(e)).collect();
        if chosen.len() < 2 {
            return None;
        }
        // Ordem natural dos nomes dos arquivos. Uma Junção entra inteira, para
        // não perder a ordem que o usuário deu.
        reading_order(&mut chosen, |e| match &e.source {
            Source::Joined(parts) => &parts[0].source,
            source => source,
        });
        // A Capa escolhida do primeiro Livro continua sendo a Capa.
        let first = chosen[0];
        let cover = first.cover.as_ref().map(|key| match first.source {
            Source::Joined(_) => key.clone(),
            _ => source::part_key(first.id, key),
        });
        let own_cover = first.own_cover.clone();
        let whole = chosen
            .iter()
            .flat_map(|e| {
                e.whole.iter().map(|key| match e.source {
                    Source::Joined(_) => key.clone(),
                    _ => source::part_key(e.id, key),
                })
            })
            .collect();
        let replaces: Vec<BookId> = chosen.iter().map(|e| e.id).collect();
        let parts: Vec<source::Part> = chosen.iter().flat_map(|e| e.parts()).collect();
        let details = Details::joined(&parts);
        self.last_id += 1;
        let entry = Entry {
            cover,
            own_cover,
            whole,
            ..Entry::waiting(self.last_id, Source::Joined(parts), details)
        };
        self.entries.retain(|e| !replaces.contains(&e.id));
        self.entries.insert(at, entry.clone());
        Some((entry, replaces))
    }

    /// Devolve os Livros de uma Junção que espera para o lugar dela.
    pub fn unjoin(&mut self, id: BookId) -> Option<Vec<Entry>> {
        if self.current.contains(&id) {
            return None;
        }
        let at = self
            .entries
            .iter()
            .position(|e| e.id == id && e.book.is_none())?;
        let Source::Joined(parts) = &self.entries[at].source else {
            return None;
        };
        // As marcas voltam cada uma para o Livro da imagem, também as feitas
        // depois da Junção.
        let whole = &self.entries[at].whole;
        let of = |id: BookId| {
            let prefix = source::part_key(id, "");
            let keys = whole.iter().filter_map(|key| key.strip_prefix(&prefix));
            keys.map(str::to_string).collect()
        };
        let books: Vec<Entry> = parts
            .iter()
            .cloned()
            .map(|part| Entry {
                edited: part.edited,
                cover: part.cover,
                own_cover: part.own_cover,
                web_cover: part.web_cover,
                whole: of(part.id),
                ..Entry::waiting(part.id, part.source, part.details)
            })
            .collect();
        self.entries.splice(at..=at, books.clone());
        Some(books)
    }

    pub fn get(&self, id: BookId) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Muda um Livro que espera. Os prontos e o que está sendo convertido não
    /// mudam mais.
    pub fn correct(&mut self, id: BookId, change: impl FnOnce(&mut Entry)) -> Option<Entry> {
        if self.current.contains(&id) {
            return None;
        }
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.id == id && e.book.is_none())?;
        change(entry);
        Some(entry.clone())
    }

    /// Se o Livro espera na Fila, inclusive depois de falhar.
    pub fn is_pending(&self, id: BookId) -> bool {
        !self.current.contains(&id) && self.entries.iter().any(|e| e.id == id && e.book.is_none())
    }

    /// Abre uma conversão com o que ainda não ficou pronto: tudo, ou só os
    /// Livros `only`. `false` se já há uma em andamento.
    pub fn run_pending(&mut self, format: Format, only: Option<&[BookId]>) -> bool {
        if self.run.is_some() {
            return false;
        }
        let pending = self
            .entries
            .iter()
            .filter(|e| e.book.is_none() && only.is_none_or(|ids| ids.contains(&e.id)));
        self.run = Some(
            pending
                .map(|e| Job {
                    id: e.id,
                    format,
                    skip_corrupt: false,
                })
                .collect(),
        );
        true
    }

    /// Põe o Livro na conversão, para sair mesmo com imagens corrompidas.
    /// `true` se não havia conversão e quem chamou deve fazê-la.
    pub fn run_anyway(&mut self, id: BookId, format: Format) -> bool {
        let job = Job {
            id,
            format,
            skip_corrupt: true,
        };
        let Some(run) = &mut self.run else {
            self.run = Some([job].into());
            return true;
        };
        match run.iter_mut().find(|other| other.id == id) {
            Some(other) => *other = job,
            None => run.push_back(job),
        }
        false
    }

    /// Os Livros que ainda esperam a vez na conversão em andamento.
    pub fn waiting_in_run(&self) -> Vec<BookId> {
        let pending = |id| self.entries.iter().any(|e| e.id == id && e.book.is_none());
        let jobs = self.run.iter().flatten();
        jobs.map(|job| job.id).filter(|&id| pending(id)).collect()
    }

    /// O próximo Livro que pode começar. Os que `held` segura ficam para
    /// depois, assim como os que dariam o mesmo arquivo de um em andamento:
    /// juntos, um não veria o arquivo do outro. `busy` são os que ainda não
    /// avisaram que acabaram; sem eles nem pedidos, a conversão se encerra.
    pub fn candidate(&mut self, held: impl Fn(BookId) -> bool, busy: &[BookId]) -> Pick {
        let Some(run) = &mut self.run else {
            return Pick::Over;
        };
        // Saem os pedidos de quem não está mais na Fila.
        run.retain(|job| {
            self.entries
                .iter()
                .any(|e| e.id == job.id && e.book.is_none())
        });
        if run.is_empty() && busy.is_empty() {
            self.run = None;
            return Pick::Over;
        }
        let entry = |id| self.entries.iter().find(|e| e.id == id);
        // Sem maiúsculas: no Windows são o mesmo arquivo.
        let name = |e: &Entry| destination::file_name(&e.details.name()).to_lowercase();
        let mut taken: HashSet<String> =
            busy.iter().filter_map(|&id| entry(id)).map(name).collect();
        for job in run.iter() {
            let Some(entry) = entry(job.id) else { continue };
            // Quem fica para depois guarda o nome, para sair antes do xará.
            if taken.insert(name(entry)) && !held(job.id) {
                return Pick::Book(job.id, entry.source.clone());
            }
        }
        Pick::Wait
    }

    /// Começa o Livro que [`Self::candidate`] indicou. `None` se ele saiu da
    /// Fila nesse meio-tempo.
    pub fn start(&mut self, id: BookId) -> Option<Next> {
        let run = self.run.as_mut()?;
        let at = run.iter().position(|job| job.id == id)?;
        let job = run.remove(at)?;
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.id == id && e.book.is_none())?;
        entry.error = None;
        self.current.insert(id);
        Some(Next {
            id,
            source: entry.source.clone(),
            details: entry.details.clone(),
            cover: entry.cover.clone(),
            whole: entry.whole.clone(),
            external_cover: entry.external_cover().map(str::to_string),
            format: job.format,
            skip_corrupt: job.skip_corrupt,
        })
    }

    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    pub fn finish(&mut self, id: BookId, result: &Result<Option<Done>, Error>) {
        self.current.remove(&id);
        if let Some(at) = self.entries.iter().position(|e| e.id == id) {
            let entry = &mut self.entries[at];
            // Pulado não fica pronto nem falha: continua esperando.
            let done = result.as_ref().ok().and_then(Option::as_ref);
            entry.book = done.map(|done| done.book.clone());
            entry.book_parts = done.map_or_else(Vec::new, |done| done.book_parts.clone());
            entry.missing = done.map_or_else(Vec::new, |done| done.missing.clone());
            entry.send_to_kindle = done.and_then(|done| done.send_to_kindle);
            entry.error = result.as_ref().err().cloned();
            // O pronto vai para o fim: os Concluídos saem na ordem em que
            // ficaram prontos.
            if done.is_some() {
                let entry = self.entries.remove(at);
                self.entries.push(entry);
            }
        }
    }

    /// Abandona a conversão no meio.
    pub fn abort(&mut self) {
        self.current.clear();
        self.run = None;
    }
}

/// O que fica de um Livro convertido.
pub struct Done {
    pub book: PathBuf,
    pub book_parts: Vec<PathBuf>,
    pub missing: Vec<String>,
    pub send_to_kindle: Option<SendToKindle>,
}

pub enum Located {
    Moved(Box<Entry>),
    Duplicate,
}

/// A ordem de leitura das Fontes de uma Junção: a natural dos nomes dos arquivos.
pub(crate) fn reading_order<T>(items: &mut [T], source: impl Fn(&T) -> &Source) {
    items.sort_by_cached_key(|item| natural::key(&source(item).title()));
}
