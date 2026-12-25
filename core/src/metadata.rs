//! Título, série, volume e autor de um Livro: de onde vêm e como viram o nome dele.

use serde::{Deserialize, Serialize};

use crate::source::{Pages, Part, Source};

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
    /// Vazio quando não se sabe quem é.
    pub author: String,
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

    /// A sugestão para uma Junção. Se todas as Fontes são da mesma série, é a
    /// série, com o volume se ele também for o mesmo; senão, o começo que os
    /// nomes têm em comum. Sem nada em comum, o nome da primeira.
    pub(crate) fn joined(parts: &[Part]) -> Self {
        let Some(first) = parts.first().map(|part| &part.details) else {
            return Self::default();
        };
        // Só vale o autor que é o mesmo em todas.
        let author = if parts.iter().all(|p| p.details.author == first.author) {
            first.author.clone()
        } else {
            String::new()
        };
        let same_series = !first.series.is_empty()
            && parts
                .iter()
                .all(|p| p.details.series.to_lowercase() == first.series.to_lowercase());
        if same_series {
            let same_volume = parts.iter().all(|p| p.details.volume == first.volume);
            return Self {
                title: first.series.clone(),
                series: first.series.clone(),
                volume: first.volume.filter(|_| same_volume),
                author,
            };
        }
        let names: Vec<String> = parts.iter().map(|p| p.details.name()).collect();
        Self {
            title: in_common(&names).unwrap_or_else(|| first.name()),
            author,
            ..Self::default()
        }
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
            author: clean(&self.author),
        }
    }

    /// Do `ComicInfo.xml`; o que ele não disser vem do nome da Fonte. Nada aqui
    /// falha: uma Fonte com problema só é recusada na conversão.
    pub(crate) fn read(source: &Source) -> Self {
        let named = from_name(&source.title());
        let mut info = Pages::open(source)
            .ok()
            .and_then(|mut pages| {
                pages
                    .file_details()
                    .map(with_volume)
                    .or_else(|| pages.comic_info().and_then(|data| from_comic_info(&data)))
            })
            .unwrap_or_default();
        if is_group(&info.author) {
            info.author.clear();
        }
        let first = |a: &str, b: &str| if a.is_empty() { b } else { a }.to_string();
        Self {
            title: first(&info.title, &first(&info.series, &named.title)),
            series: first(&info.series, &named.series),
            volume: info.volume.or(named.volume),
            author: first(&info.author, &named.author),
        }
        .cleaned(source)
    }
}

/// O que um PDF diz de si. Muitos programas gravam ali o nome do arquivo de
/// origem ou o usuário do computador, que não servem.
pub(crate) fn from_file(title: &str, author: &str) -> Details {
    let (title, author) = (clean(title), clean(author));
    let lower = title.to_lowercase();
    let is_file_name = [
        ".pdf", ".doc", ".docx", ".indd", ".cbz", ".zip", ".jpg", ".tif",
    ]
    .iter()
    .any(|end| lower.ends_with(end));
    let junk = is_file_name
        || matches!(lower.as_str(), "untitled" | "sem título")
        || lower.starts_with("microsoft word");
    let named = if junk {
        Details::default()
    } else {
        without_author(&title)
    };
    let nobody = ["unknown", "user", "admin", "administrator", "desconhecido"];
    Details {
        author: if nobody.contains(&author.to_lowercase().as_str()) {
            String::new()
        } else {
            author
        },
        ..named
    }
}

/// Se o autor veio de `[Autor]` no nome da Fonte, que é só um palpite: quem
/// distribui o arquivo também assina assim.
pub(crate) fn author_from_name(details: &Details, source: &Source) -> bool {
    !details.author.is_empty() && from_name(&source.title()).author == details.author
}

/// Grupos de scan e sites, que não são o autor.
fn is_group(name: &str) -> bool {
    let name = name.to_lowercase();
    ["scan", "manga", "fansub", "translat"]
        .iter()
        .any(|part| name.contains(part))
        || name
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| ["team", "raws", "comics", "toons"].contains(&word))
}

/// Palavras que só anunciam o número que vem depois.
const NUMBER_MARKS: [&str; 14] = [
    "c",
    "cap",
    "capítulo",
    "capitulo",
    "ch",
    "chapter",
    "ep",
    "episódio",
    "episodio",
    "parte",
    "part",
    "v",
    "vol",
    "volume",
];

/// O começo igual de todos os nomes, comparando palavras e números inteiros,
/// sem as marcas entre parênteses nem o que sobra antes do número.
fn in_common(names: &[String]) -> Option<String> {
    let names: Vec<String> = names
        .iter()
        .map(|name| clean(&without_tags(name)))
        .collect();
    let tokens: Vec<Vec<&str>> = names.iter().map(|name| tokens(name)).collect();
    let (first, others) = tokens.split_first()?;
    let mut common = first.len();
    for other in others {
        common = first[..common]
            .iter()
            .zip(other)
            .take_while(|(a, b)| a.to_lowercase() == b.to_lowercase())
            .count();
    }
    let dangling = |token: &&str| {
        token
            .chars()
            .all(|c| c.is_whitespace() || "-–—_,.:;#~+&([{".contains(c))
            || NUMBER_MARKS.contains(&token.to_lowercase().as_str())
    };
    while common > 0 && dangling(&first[common - 1]) {
        common -= 1;
    }
    let title = first[..common].concat();
    (!title.is_empty()).then_some(title)
}

/// Separa em sequências de letras, sequências de dígitos e sinais soltos.
fn tokens(name: &str) -> Vec<&str> {
    let class = |c: char| match c {
        c if c.is_alphabetic() => 1,
        c if c.is_ascii_digit() => 2,
        _ => 0,
    };
    let mut tokens = Vec::new();
    let mut rest = name;
    while let Some(first) = rest.chars().next() {
        let kind = class(first);
        let end = if kind == 0 {
            first.len_utf8()
        } else {
            rest.find(|c| class(c) != kind).unwrap_or(rest.len())
        };
        let (head, tail) = rest.split_at(end);
        tokens.push(head);
        rest = tail;
    }
    tokens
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

/// Muitos EPUB só dizem a série e o volume dentro do título, como em
/// "Berserk v01".
fn with_volume(info: Details) -> Details {
    if !info.series.is_empty() {
        return info;
    }
    let parsed = from_name(&clean(&info.title));
    if parsed.volume.is_none() {
        return info;
    }
    Details {
        author: if info.author.is_empty() {
            parsed.author.clone()
        } else {
            info.author
        },
        ..parsed
    }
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
        // Quem escreveu; na falta, quem desenhou.
        author: Some(field("Writer"))
            .filter(|writer| !writer.is_empty())
            .unwrap_or_else(|| field("Penciller")),
    })
}

/// UTF-8 ou UTF-16, com ou sem marca no começo.
pub(crate) fn decode(data: &[u8]) -> Option<String> {
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|&c| unit(c)).collect();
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

/// `[Autor] Obra` diz o autor; o resto é lido como um nome sem ele.
fn from_name(stem: &str) -> Details {
    let stem = with_apostrophes(without_site(stem));
    let stem = stem.as_str();
    let tagged = stem
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
        .map(|(author, rest)| (author.trim(), rest.trim_start_matches([' ', '_'])))
        // Um número entre colchetes é o ano ou o capítulo.
        .filter(|(author, rest)| author.chars().any(char::is_alphabetic) && !rest.is_empty());
    match tagged {
        Some((author, rest)) if is_group(author) => without_author(rest),
        Some((author, rest)) => Details {
            author: author.replace('_', " "),
            ..without_author(rest)
        },
        None => without_author(stem),
    }
}

/// Há downloads e sistemas que trocam o apóstrofo por "_", como em
/// "JoJo_s" ou "Don_t", e com ele a obra não é achada. Um "_" em outro lugar
/// fica como está: costuma ser um espaço.
fn with_apostrophes(stem: &str) -> String {
    let mut chars: Vec<char> = stem.chars().collect();
    for i in 1..chars.len() {
        let before = chars[i - 1];
        let ends_word = chars.get(i + 2).is_none_or(|c| !c.is_alphanumeric());
        let contraction = match chars.get(i + 1) {
            Some('s') => before.is_alphabetic(),
            Some('t') => before == 'n',
            _ => false,
        };
        if chars[i] == '_' && contraction && ends_word {
            chars[i] = '\'';
        }
    }
    chars.into_iter().collect()
}

/// Os finais que fazem de um começo como "Site.info_" o endereço de um site.
const SITE_ENDINGS: [&str; 4] = ["com", "info", "net", "org"];

/// Tira o site que assina o arquivo no começo do nome.
fn without_site(stem: &str) -> &str {
    let Some((site, rest)) = stem.split_once([' ', '_']) else {
        return stem;
    };
    let rest = rest.trim_start_matches([' ', '_', '-']);
    let mut labels = site.rsplit('.');
    let ending = labels.next().unwrap_or_default().to_lowercase();
    let is_site = SITE_ENDINGS.contains(&ending.as_str())
        && site.contains('.')
        && labels.all(|label| {
            !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        });
    if is_site && !rest.is_empty() {
        rest
    } else {
        stem
    }
}

/// `One Piece v01` é "One Piece", volume 1. Aceita "v", "vol" e "volume",
/// seguidos de marcas entre parênteses ou colchetes e de um subtítulo depois de
/// " - ". Sem isso, o nome inteiro é o título.
fn without_author(stem: &str) -> Details {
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
        author: String::new(),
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
