//! Onde cortar um EPUB grande demais em Partes.

/// O que cada Página leva no EPUB além da imagem: o XHTML, os cabeçalhos e as
/// linhas do índice. Folgado, para uma Parte nunca passar do limite.
pub const PAGE_OVERHEAD: u64 = 1024;
/// O que cada arquivo leva além das Páginas e da Capa.
const BOOK_OVERHEAD: u64 = 16 * 1024;

/// Quanto cabe de Páginas em uma Parte.
pub fn budget(limit: u64, cover: u64) -> u64 {
    limit.saturating_sub(BOOK_OVERHEAD + cover + PAGE_OVERHEAD)
}

/// Uma imagem da Fonte no Livro: o que ela ocupa, com todas as Páginas que saem
/// dela, e se abre um Capítulo.
pub struct Block {
    pub bytes: u64,
    pub opens_chapter: bool,
}

/// Onde cada Parte começa. O corte cai entre Capítulos; só um Capítulo que
/// sozinho não cabe é cortado, entre uma imagem e outra, e começa em uma Parte
/// nova.
pub fn plan(blocks: &[Block], budget: u64) -> Vec<usize> {
    let mut starts = vec![0];
    let mut used = 0;
    let mut from = 0;
    while from < blocks.len() {
        let to = (from + 1..blocks.len())
            .find(|&i| blocks[i].opens_chapter)
            .unwrap_or(blocks.len());
        let chapter: u64 = blocks[from..to].iter().map(|b| b.bytes).sum();
        if used + chapter <= budget {
            used += chapter;
        } else {
            if used > 0 {
                starts.push(from);
                used = 0;
            }
            for (i, block) in blocks.iter().enumerate().take(to).skip(from) {
                // Uma imagem que sozinha não cabe fica em uma Parte só dela.
                if used > 0 && used + block.bytes > budget {
                    starts.push(i);
                    used = 0;
                }
                used += block.bytes;
            }
        }
        from = to;
    }
    starts
}
