//! Quantos Livros são convertidos ao mesmo tempo: um por processador, menos um
//! para o resto do computador, enquanto a memória prevista couber.

use std::{fs, path::Path, thread};

use sysinfo::{MemoryRefreshKind, RefreshKind, System};

use crate::source::Source;

/// O que um Livro ocupa, por menor que seja, e quanto cresce com a Fonte. Com
/// 400 MB de Fonte, o conversor chegou a 230 MB no PW 2018 e a 430 MB no Perfil
/// "Original"; a conta sobra de propósito.
const BASE: u64 = 150 * 1024 * 1024;
const PER_SOURCE_BYTE: u64 = 2;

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

fn size(source: &Source) -> u64 {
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
