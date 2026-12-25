//! A Fila e os Concluídos, na ordem em que os Livros entraram.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{BookId, Error, book};

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: BookId,
    pub source: PathBuf,
    /// Guardado para que as correções do usuário sobrevivam ao fechamento.
    pub title: String,
    /// O arquivo do Livro pronto; com ele, o Livro está nos Concluídos.
    #[serde(default)]
    pub book: Option<PathBuf>,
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
    /// Há uma conversão da Fila em andamento.
    pub running: bool,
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

    fn waiting(&self, source: &Path) -> Option<BookId> {
        self.entries
            .iter()
            .find(|e| e.book.is_none() && e.source == source)
            .map(|e| e.id)
    }

    /// Uma Fonte que já espera na Fila não entra de novo: devolve o Livro dela.
    pub fn add(&mut self, source: &Path) -> Entry {
        if let Some(id) = self.waiting(source)
            && let Some(entry) = self.entries.iter().find(|e| e.id == id)
        {
            return entry.clone();
        }
        self.last_id += 1;
        let entry = Entry {
            id: self.last_id,
            source: source.to_path_buf(),
            title: book::title(source),
            book: None,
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
    pub fn locate(&mut self, id: BookId, source: &Path) -> Option<Located> {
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
        entry.source = source.to_path_buf();
        entry.title = book::title(source);
        entry.error = None;
        Some(Located::Moved(entry.clone()))
    }

    /// Os Livros que ainda não ficaram prontos, inclusive os que falharam.
    pub fn pending(&self) -> Vec<BookId> {
        self.entries
            .iter()
            .filter(|e| e.book.is_none())
            .map(|e| e.id)
            .collect()
    }

    /// Começa um Livro; `None` se ele saiu da Fila.
    pub fn start(&mut self, id: BookId) -> Option<Entry> {
        let entry = self.entries.iter_mut().find(|e| e.id == id)?;
        entry.error = None;
        self.current = Some(id);
        Some(entry.clone())
    }

    pub fn finish(&mut self, id: BookId, result: &Result<PathBuf, Error>) {
        self.current = None;
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.book = result.as_ref().ok().cloned();
            entry.error = result.as_ref().err().cloned();
        }
    }
}

pub enum Located {
    Moved(Entry),
    Duplicate,
}
