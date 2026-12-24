//! A Fila: os Livros à espera de conversão, na ordem em que entraram.

use std::path::{Path, PathBuf};

use crate::BookId;

struct Entry {
    id: BookId,
    source: PathBuf,
    done: bool,
}

#[derive(Default)]
pub struct Queue {
    entries: Vec<Entry>,
    last_id: BookId,
    /// O Livro sendo convertido agora.
    current: Option<BookId>,
    /// Há uma conversão da Fila em andamento.
    pub running: bool,
}

impl Queue {
    /// Uma Fonte que já espera na Fila não entra de novo: devolve o Livro dela.
    pub fn add(&mut self, source: &Path) -> BookId {
        if let Some(entry) = self.entries.iter().find(|e| !e.done && e.source == source) {
            return entry.id;
        }
        self.last_id += 1;
        self.entries.push(Entry {
            id: self.last_id,
            source: source.to_path_buf(),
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

    /// Os Livros que ainda não ficaram prontos, inclusive os que falharam.
    pub fn pending(&self) -> Vec<BookId> {
        self.entries
            .iter()
            .filter(|e| !e.done)
            .map(|e| e.id)
            .collect()
    }

    /// Começa um Livro e devolve a sua Fonte; `None` se ele saiu da Fila.
    pub fn start(&mut self, id: BookId) -> Option<PathBuf> {
        let source = self.entries.iter().find(|e| e.id == id)?.source.clone();
        self.current = Some(id);
        Some(source)
    }

    pub fn finish(&mut self, id: BookId, done: bool) {
        self.current = None;
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.done = done;
        }
    }
}
