//! Quantos Livros são convertidos ao mesmo tempo: um por processador, menos um
//! para o resto do computador, enquanto a memória prevista couber.

use std::{
    fs,
    path::Path,
    sync::{Condvar, Mutex, PoisonError},
    thread,
};

use sysinfo::{MemoryRefreshKind, RefreshKind, System};

use crate::source::Source;

/// O que um Livro ocupa, por menor que seja, e quanto cresce com a Fonte. Com
/// 400 MB de Fonte, o conversor chegou a 230 MB no PW 2018 e a 430 MB no Perfil
/// "Original"; a conta sobra de propósito.
const BASE: u64 = 150 * 1024 * 1024;
const PER_SOURCE_BYTE: u64 = 2;
/// O que uma estimativa ocupa: ela abre uma imagem por vez, então não cresce
/// com a Fonte.
const PER_ESTIMATE: u64 = BASE;

pub fn books() -> usize {
    let processors = thread::available_parallelism().map_or(1, |n| n.get());
    processors.saturating_sub(1).max(1)
}

/// Metade do que está livre quando a conversão começa. Sem saber, um Livro de
/// cada vez.
pub fn memory_budget() -> u64 {
    let memory = RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram());
    System::new_with_specifics(memory).map_or(0, |system| system.available_memory() / 2)
}

/// A memória que se espera que a conversão da Fonte ocupe.
pub fn memory(source: &Source) -> u64 {
    BASE.saturating_add(size(source).saturating_mul(PER_SOURCE_BYTE))
}

pub fn size(source: &Source) -> u64 {
    match source {
        Source::Path(path) => size_at(path),
        Source::Images(paths) => paths.iter().map(|path| size_at(path)).sum(),
        Source::Joined(parts) => parts.iter().map(|part| size(&part.source)).sum(),
    }
}

/// Como a leitura da Fonte, não segue atalhos para pastas.
fn size_at(path: &Path) -> u64 {
    if !path.is_dir() {
        return path.metadata().map_or(0, |m| m.len());
    }
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_symlink() && entry.path().is_dir() => 0,
            _ => size_at(&entry.path()),
        })
        .sum()
}

/// A vez de estimar: várias ao mesmo tempo, dentro do mesmo limite de
/// processador e de memória da conversão. Quem tem a maior Fonte entra
/// primeiro, por ser quem mais provavelmente precisa do aviso.
#[derive(Default)]
pub struct Turns {
    state: Mutex<State>,
    freed: Condvar,
}

#[derive(Default)]
struct State {
    active: u64,
    /// Lida quando a primeira de uma leva entra.
    budget: u64,
    /// O tamanho da Fonte e a ordem de chegada de quem espera.
    waiting: Vec<(u64, u64)>,
    arrived: u64,
}

impl State {
    fn next(&self) -> Option<(u64, u64)> {
        let first = |&&(size, ticket): &&(u64, u64)| (size, u64::MAX - ticket);
        self.waiting.iter().max_by_key(first).copied()
    }
}

/// A vaga de uma estimativa, devolvida ao sair de escopo.
pub struct Turn<'a>(&'a Turns);

impl Turns {
    pub fn wait(&self, size: u64, limit: usize) -> Turn<'_> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.arrived += 1;
        let me = (size, state.arrived);
        state.waiting.push(me);
        let mut state = self
            .freed
            .wait_while(state, |state| {
                // Uma sozinha sempre cabe.
                let fits = state.active == 0
                    || (state.active < limit as u64
                        && (state.active + 1).saturating_mul(PER_ESTIMATE) <= state.budget);
                !fits || state.next() != Some(me)
            })
            .unwrap_or_else(PoisonError::into_inner);
        if state.active == 0 {
            state.budget = memory_budget();
        }
        state.active += 1;
        state.waiting.retain(|other| *other != me);
        drop(state);
        // Pode haver vaga para o próximo da fila também.
        self.freed.notify_all();
        Turn(self)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let mut state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.active -= 1;
        drop(state);
        self.0.freed.notify_all();
    }
}
