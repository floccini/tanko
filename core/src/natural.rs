//! Ordem natural: "2" vem antes de "10", sem diferenciar maiúsculas.

use std::cmp::Ordering;

/// Compara caminhos de um arquivo compactado, pasta por pasta.
pub fn compare_paths(a: &str, b: &str) -> Ordering {
    a.split(['/', '\\'])
        .map(key)
        .cmp(b.split(['/', '\\']).map(key))
        .then_with(|| a.cmp(b))
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub enum Chunk {
    /// Tamanho e dígitos, sem zeros à esquerda: compara pelo valor sem estourar.
    Number(usize, String),
    Text(String),
}

/// Ordena um nome, sem separar em pastas.
pub fn key(part: &str) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    let mut rest = part;
    while let Some(first) = rest.chars().next() {
        let digits = first.is_ascii_digit();
        let end = rest
            .find(|c: char| c.is_ascii_digit() != digits)
            .unwrap_or(rest.len());
        let (head, tail) = rest.split_at(end);
        chunks.push(if digits {
            let value = head.trim_start_matches('0');
            Chunk::Number(value.len(), value.to_string())
        } else {
            Chunk::Text(head.to_lowercase())
        });
        rest = tail;
    }
    chunks
}
