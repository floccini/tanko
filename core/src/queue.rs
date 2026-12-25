//! A Fila: os Livros à espera de conversão, na ordem em que entraram.

use std::collections::VecDeque;

use crate::{BookId, format::Format, source::Source};

struct Entry {
    id: BookId,
    source: Source,
    done: bool,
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
    /// Uma Fonte que já espera na Fila não entra de novo: devolve o Livro dela.
    pub fn add(&mut self, source: &Source) -> BookId {
        if let Some(entry) = self.entries.iter().find(|e| !e.done && e.source == *source) {
            return entry.id;
        }
        self.last_id += 1;
        self.entries.push(Entry {
            id: self.last_id,
            source: source.clone(),
            done: false,
        });
        self.last_id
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

    /// Se o Livro espera na Fila, inclusive depois de falhar.
    pub fn is_pending(&self, id: BookId) -> bool {
        self.current != Some(id) && self.entries.iter().any(|e| e.id == id && !e.done)
    }

    /// Abre uma conversão com tudo o que ainda não ficou pronto. `false` se já
    /// há uma em andamento.
    pub fn run_pending(&mut self, format: Format) -> bool {
        if self.run.is_some() {
            return false;
        }
        let pending = self.entries.iter().filter(|e| !e.done);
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
            if let Some(entry) = self.entries.iter().find(|e| e.id == job.id && !e.done) {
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

    pub fn finish(&mut self, id: BookId, done: bool) {
        self.current = None;
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.done = done;
        }
    }

    /// Abandona a conversão no meio.
    pub fn abort(&mut self) {
        self.current = None;
        self.run = None;
    }
}
