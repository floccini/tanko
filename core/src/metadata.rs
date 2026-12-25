//! Título, série e volume de um Livro: de onde vêm e como viram o nome dele.

use serde::{Deserialize, Serialize};

use crate::source::{Pages, Source};

/// Acima disto é um ano, que o `ComicInfo.xml` de HQs às vezes guarda no volume.
const FIRST_YEAR: u32 = 1900;
const MAX_CHARS: usize = 200;

/// Os dados que o usuário pode corrigir na Fila.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Details {
    pub title: String,
    /// Vazia quando o Livro não é de uma série.
    pub series: String,
    pub volume: Option<u32>,
}

impl Details {
    /// O nome do Livro no Kindle e do arquivo. O Kindle não mostra série nem
    /// volume em separado, então os dois vão no próprio nome.
    pub fn name(&self) -> String {
        let (title, series) = (self.title.as_str(), self.series.as_str());
        let apart = !series.is_empty() && !repeats(title, series);
        let mut name = if apart { series } else { title }.to_string();
        if let Some(volume) = self.volume {
            name.push_str(&format!(" v{volume:02}"));
        }
        if apart {
            name.push_str(&format!(" - {title}"));
        }
        name
    }

    /// Sem espaços sobrando nem caracteres de controle. O título nunca fica
    /// vazio: na falta, vale o nome da Fonte.
    pub(crate) fn cleaned(self, source: &Source) -> Self {
        let mut title = clean(&self.title);
        if title.is_empty() {
            title = source.title();
        }
        Self {
            title,
            series: clean(&self.series),
            volume: self.volume,
        }
    }

    /// Do `ComicInfo.xml`; o que ele não disser vem do nome da Fonte. Nada aqui
    /// falha: uma Fonte com problema só é recusada na conversão.
    pub(crate) fn read(source: &Source) -> Self {
        let named = from_name(&source.title());
        let info = Pages::open(source)
            .ok()
            .and_then(|mut pages| pages.comic_info())
            .and_then(|data| from_comic_info(&data))
            .unwrap_or_default();
        let first = |a: &str, b: &str| if a.is_empty() { b } else { a }.to_string();
        Self {
            title: first(&info.title, &first(&info.series, &named.title)),
            series: first(&info.series, &named.series),
            volume: info.volume.or(named.volume),
        }
        .cleaned(source)
    }
}

/// Se o título já diz a série, como em "Berserk" ou "Berserk - Capítulo 5".
/// "Akira II" é outra coisa.
fn repeats(title: &str, series: &str) -> bool {
    let (title, series) = (title.to_lowercase(), series.to_lowercase());
    title.strip_prefix(&series).is_some_and(|rest| {
        let rest = rest.trim_start();
        rest.is_empty() || rest.starts_with(['-', ':', ','])
    })
}

fn clean(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().take(MAX_CHARS).collect()
}

/// `None` se o arquivo não for um XML válido.
fn from_comic_info(data: &[u8]) -> Option<Details> {
    let text = decode(data)?;
    let document = roxmltree::Document::parse(&text).ok()?;
    let root = document.root_element();
    if root.tag_name().name() != "ComicInfo" {
        return None;
    }
    let field = |name: &str| {
        let found = root.children().find(|c| c.tag_name().name() == name);
        clean(found.and_then(|c| c.text()).unwrap_or_default())
    };
    Some(Details {
        title: field("Title"),
        series: field("Series"),
        volume: field("Volume").parse().ok().filter(|&v| v < FIRST_YEAR),
    })
}

/// UTF-8 ou UTF-16, com ou sem marca no começo.
fn decode(data: &[u8]) -> Option<String> {
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.chunks_exact(2).map(|c| unit([c[0], c[1]])).collect();
        String::from_utf16(&units).ok()
    };
    match data {
        [0xff, 0xfe, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => {
            let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
            String::from_utf8(data.to_vec()).ok()
        }
    }
}

/// `One Piece v01` é "One Piece", volume 1. Aceita "v", "vol" e "volume",
/// seguidos de marcas entre parênteses ou colchetes e de um subtítulo depois de
/// " - ". Sem isso, o nome inteiro é o título.
fn from_name(stem: &str) -> Details {
    parse_volume(stem).unwrap_or_else(|| Details {
        title: stem.to_string(),
        ..Details::default()
    })
}

fn parse_volume(stem: &str) -> Option<Details> {
    let spaced = if stem.contains(' ') {
        stem.to_string()
    } else {
        stem.replace('_', " ")
    };
    let text = without_tags(&spaced);
    let words: Vec<&str> = text.split_whitespace().collect();
    // O último marcador vale: o nome da série pode ter um antes.
    let (start, end, volume) = (1..words.len())
        .rev()
        .find_map(|i| volume_at(&words, i).map(|(end, volume)| (i, end, volume)))?;
    let series = words[..start]
        .join(" ")
        .trim_end_matches(['-', ',', '_', ' '])
        .to_string();
    let subtitle = match &words[end..] {
        [] => series.clone(),
        ["-", rest @ ..] if !rest.is_empty() => rest.join(" "),
        _ => return None,
    };
    (!series.is_empty()).then_some(Details {
        title: subtitle,
        series,
        volume: Some(volume),
    })
}

/// "v01", "vol.1" ou "Volume 1" começando na palavra `i`: onde termina e o
/// número.
fn volume_at(words: &[&str], i: usize) -> Option<(usize, u32)> {
    let word = words[i].to_lowercase();
    let rest = ["volume", "vol.", "vol", "v.", "v"]
        .iter()
        .find_map(|mark| word.strip_prefix(mark))?;
    let (digits, end) = if rest.is_empty() {
        (*words.get(i + 1)?, i + 2)
    } else {
        (rest, i + 1)
    };
    let digits = digits.trim_end_matches(',');
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let volume = digits.parse().ok().filter(|&v| v < FIRST_YEAR)?;
    Some((end, volume))
}

/// Tira o que está entre parênteses ou colchetes, como "(Digital)".
fn without_tags(text: &str) -> String {
    let mut depth = 0usize;
    text.chars()
        .filter(|&c| match c {
            '(' | '[' => {
                depth += 1;
                false
            }
            ')' | ']' if depth > 0 => {
                depth -= 1;
                false
            }
            _ => depth == 0,
        })
        .collect()
}
