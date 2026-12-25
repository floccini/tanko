//! Os ajustes automáticos das Páginas: corte das bordas vazias e contraste.

use image::{DynamicImage, GrayImage};
use serde::{Deserialize, Serialize};

/// O que o usuário pode mudar em "Avançado". O Perfil "Original" ignora tudo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Adjustments {
    pub crop_margins: bool,
    /// Só vale junto do corte das bordas.
    pub crop_page_numbers: bool,
    pub contrast: bool,
}

impl Default for Adjustments {
    fn default() -> Self {
        Self {
            crop_margins: true,
            crop_page_numbers: false,
            contrast: true,
        }
    }
}

/// Tom a partir do qual um pixel de borda conta como branco, e até o qual
/// conta como preto.
const WHITE_EDGE: u8 = 220;
const BLACK_EDGE: u8 = 40;
/// Abaixo desta diferença entre o tom mais claro e o mais escuro, a imagem é
/// lisa: não há o que cortar nem o que medir.
const FLAT_RANGE: u8 = 32;

#[derive(Clone, Copy)]
enum Shade {
    White,
    Black,
}

impl Shade {
    fn matches(self, tone: u8) -> bool {
        match self {
            Shade::White => tone >= WHITE_EDGE,
            Shade::Black => tone <= BLACK_EDGE,
        }
    }

    /// Uma linha é vazia se quase toda ela tem este tom; a sobra tolera poeira.
    fn fills(self, line: impl ExactSizeIterator<Item = u8>) -> bool {
        let tolerated = line.len() / 400;
        line.filter(|&tone| !self.matches(tone)).count() <= tolerated
    }

    /// O tom da borda cuja linha mais externa é esta, se ela é vazia.
    fn of(line: impl ExactSizeIterator<Item = u8> + Clone) -> Option<Self> {
        [Shade::White, Shade::Black]
            .into_iter()
            .find(|shade| shade.fills(line.clone()))
    }
}

/// Parte de uma imagem: canto superior esquerdo, largura e altura.
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

fn is_flat(gray: &GrayImage) -> bool {
    let (min, max) = gray
        .as_raw()
        .iter()
        .fold((u8::MAX, 0), |(min, max), &t| (min.min(t), max.max(t)));
    max.saturating_sub(min) < FLAT_RANGE
}

/// O que sobra da imagem sem as bordas vazias. Cada lado perde no máximo um
/// quinto, para que um desenho pequeno no meio não vire um zoom.
pub fn content(gray: &GrayImage, page_numbers: bool) -> Area {
    let (width, height) = gray.dimensions();
    let whole = Area {
        x: 0,
        y: 0,
        width,
        height,
    };
    if is_flat(gray) {
        return whole;
    }
    let row = |y: u32| (0..width).map(move |x| gray.get_pixel(x, y)[0]);
    let top = margin(height, row, page_numbers);
    let bottom = margin(height, |y| row(height - 1 - y), page_numbers);
    // As laterais olham só as linhas que ficaram.
    let column = |x: u32| (top..height - bottom).map(move |y| gray.get_pixel(x, y)[0]);
    // Há mangás com o número na lateral.
    let left = margin(width, column, page_numbers);
    let right = margin(width, |x| column(width - 1 - x), page_numbers);
    Area {
        x: left,
        y: top,
        width: width - left - right,
        height: height - top - bottom,
    }
}

/// Quantas linhas cortar de um lado. `line(0)` é a linha mais externa.
fn margin<L>(length: u32, line: impl Fn(u32) -> L, page_numbers: bool) -> u32
where
    L: ExactSizeIterator<Item = u8> + Clone,
{
    let limit = length / 5;
    let Some(shade) = Shade::of(line(0)) else {
        return 0;
    };
    let empty = |i: u32| shade.fills(line(i));
    let blank = (0..limit).take_while(|&i| empty(i)).count() as u32;
    if !page_numbers {
        return blank;
    }
    // Um número de página é um bloco baixo e estreito, solto do desenho.
    let block = (blank..limit).take_while(|&i| !empty(i)).count() as u32;
    let end = blank + block;
    let gap = (end..length).take_while(|&i| empty(i)).count() as u32;
    if block == 0 || block > length / 20 || end >= limit || gap < (length / 125).max(3) {
        return blank;
    }
    let mut inked = vec![false; line(0).len()];
    for i in blank..end {
        for (inked, tone) in inked.iter_mut().zip(line(i)) {
            *inked |= !shade.matches(tone);
        }
    }
    if inked.iter().filter(|&&i| i).count() * 100 > inked.len() * 15 {
        return blank;
    }
    (end + gap).min(limit)
}

/// Os tons de um Livro inteiro, somados imagem a imagem.
pub struct Histogram([u64; 256]);

impl Default for Histogram {
    fn default() -> Self {
        Self([0; 256])
    }
}

impl Histogram {
    /// Imagens lisas, como uma Página em branco, não dizem nada sobre o scan.
    pub fn add(&mut self, gray: &GrayImage) {
        if is_flat(gray) {
            return;
        }
        for &tone in gray.as_raw() {
            self.0[usize::from(tone)] += 1;
        }
    }

    /// Junta os tons medidos à parte. A ordem não muda o resultado.
    pub fn merge(&mut self, other: &Self) {
        for (total, &count) in self.0.iter_mut().zip(&other.0) {
            *total += count;
        }
    }

    /// Estica o preto e o branco do Livro até os extremos, de leve: o preto
    /// nunca sobe mais que o tom 64, nem o branco desce abaixo de 192.
    pub fn levels(&self) -> Option<Levels> {
        let total: u64 = self.0.iter().sum();
        if total == 0 {
            return None;
        }
        let tone_at = |share: u64| {
            let mut seen = 0;
            (0..=255u8)
                .find(|&tone| {
                    seen += self.0[usize::from(tone)];
                    seen * 1000 > total * share
                })
                .unwrap_or(255)
        };
        let black = f32::from(tone_at(5).min(64));
        let white = f32::from(tone_at(990).max(192));
        Some(Levels(std::array::from_fn(|tone| {
            ((tone as f32 - black) * 255.0 / (white - black))
                .round()
                .clamp(0.0, 255.0) as u8
        })))
    }
}

/// A correção de contraste de um Livro: o novo valor de cada tom.
pub struct Levels([u8; 256]);

impl Levels {
    /// A imagem é cinza ou RGB de 8 bits.
    pub fn apply(&self, image: &mut DynamicImage) {
        let samples: &mut [u8] = match image {
            DynamicImage::ImageLuma8(gray) => gray,
            DynamicImage::ImageRgb8(rgb) => rgb,
            _ => return,
        };
        for sample in samples {
            *sample = self.0[usize::from(*sample)];
        }
    }
}
