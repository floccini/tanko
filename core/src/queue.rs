//! A Fila e os Concluídos, na ordem em que os Livros entraram.

use std::{collections::VecDeque, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{BookId, Error, Format, SendToKindle, source::Source};

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: BookId,
    pub source: Source,
    /// Guardado para que as correções do usuário sobrevivam ao fechamento.
    pub title: String,
    /// O arquivo do Livro pronto; com ele, o Livro está nos Concluídos.
    #[serde(default)]
    pub book: Option<PathBuf>,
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

#[derive(Default)]
pub struct Queue {
    entries: Vec<Entry>,
    last_id: BookId,
    /// O Livro sendo convertido agora.
    current: Option<BookId>,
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

/// O próximo Livro a converter.
pub struct Next {
    pub id: BookId,
    pub source: Source,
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
            .find(|e| e.book.is_none() && e.source == *source)
            .map(|e| e.id)
    }

    /// Uma Fonte que já espera na Fila não entra de novo: devolve o Livro dela.
    pub fn add(&mut self, source: &Source) -> Entry {
        if let Some(id) = self.waiting(source)
            && let Some(entry) = self.entries.iter().find(|e| e.id == id)
        {
            return entry.clone();
        }
        self.last_id += 1;
        let entry = Entry {
            id: self.last_id,
            source: source.clone(),
            title: source.title(),
            book: None,
            missing: Vec::new(),
            send_to_kindle: None,
            error: None,
        };
        self.entries.push(entry.clone());
        entry
    }

    /// O Livro sendo convertido não sai.
    pub fn remove(&mut self, id: BookId) -> bool {
        if self.current == Some(id) {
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
    pub fn locate(&mut self, id: BookId, source: &Source) -> Option<Located> {
        if self.current == Some(id) {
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
        entry.title = source.title();
        entry.error = None;
        Some(Located::Moved(entry.clone()))
    }

    /// Se o Livro espera na Fila, inclusive depois de falhar.
    pub fn is_pending(&self, id: BookId) -> bool {
        self.current != Some(id) && self.entries.iter().any(|e| e.id == id && e.book.is_none())
    }

    /// Abre uma conversão com tudo o que ainda não ficou pronto. `false` se já
    /// há uma em andamento.
    pub fn run_pending(&mut self, format: Format) -> bool {
        if self.run.is_some() {
            return false;
        }
        let pending = self.entries.iter().filter(|e| e.book.is_none());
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

    /// Começa o próximo Livro, pulando os que saíram da Fila. Sem mais nenhum,
    /// encerra a conversão.
    pub fn next(&mut self) -> Option<Next> {
        while let Some(job) = self.run.as_mut().and_then(VecDeque::pop_front) {
            let waiting = self
                .entries
                .iter_mut()
                .find(|e| e.id == job.id && e.book.is_none());
            if let Some(entry) = waiting {
                entry.error = None;
                let source = entry.source.clone();
                self.current = Some(job.id);
                return Some(Next {
                    id: job.id,
                    source,
                    format: job.format,
                    skip_corrupt: job.skip_corrupt,
                });
            }
        }
        self.run = None;
        None
    }

    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    pub fn finish(&mut self, id: BookId, result: &Result<Option<Done>, Error>) {
        self.current = None;
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            // Pulado não fica pronto nem falha: continua esperando.
            let done = result.as_ref().ok().and_then(Option::as_ref);
            entry.book = done.map(|done| done.book.clone());
            entry.missing = done.map_or_else(Vec::new, |done| done.missing.clone());
            entry.send_to_kindle = done.and_then(|done| done.send_to_kindle);
            entry.error = result.as_ref().err().cloned();
        }
    }

    /// Abandona a conversão no meio.
    pub fn abort(&mut self) {
        self.current = None;
        self.run = None;
    }
}

/// O que fica de um Livro convertido.
pub struct Done {
    pub book: PathBuf,
    pub missing: Vec<String>,
    pub send_to_kindle: Option<SendToKindle>,
}

pub enum Located {
    Moved(Entry),
    Duplicate,
}
