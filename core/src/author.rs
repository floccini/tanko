//! A obra de uma série, procurada na internet: dá o autor quando o arquivo não
//! diz e identifica de que mangá é a Capa.
//!
//! A consulta vai ao AniList (grátis para uso não comercial, sem chave) e leva
//! só o nome da série. Na dúvida não há resposta: um autor errado é pior que
//! nenhum.

use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::Details;

const ADDRESS: &str = "https://graphql.anilist.co";

/// Os romances ficam de fora: costumam ter o nome do mangá e outro autor.
const QUERY: &str = "query($search:String){Page(perPage:10){media(search:$search,type:MANGA,format_not:NOVEL){id popularity title{romaji english native} synonyms staff(sort:RELEVANCE,perPage:10){edges{role node{name{full}}}}}}}";

/// As funções que fazem de alguém o autor: quem fez o quadrinho e, numa
/// adaptação, quem escreveu a história.
const ROLES: [&str; 3] = ["original story", "story", "art"];

/// Quem criou a franquia, muitas vezes uma empresa. Só vale se não houver
/// ninguém das funções acima.
const FALLBACK_ROLE: &str = "original creator";

/// Entre obras de mesmo nome, só vale a que for tantas vezes mais lida que
/// qualquer outra de outro autor.
const DOMINANCE: u64 = 10;

/// Palavras que anunciam o número de um capítulo.
const CHAPTER_MARKS: [&str; 10] = [
    "c",
    "cap",
    "capítulo",
    "capitulo",
    "ch",
    "chapter",
    "ep",
    "episode",
    "episódio",
    "episodio",
];

/// Os downloads maiores são capas de poucos megabytes.
const LIMIT: u64 = 30 * 1024 * 1024;

/// O MangaDex aceita cerca de cinco pedidos por segundo.
const PACE: Duration = Duration::from_millis(250);

/// Por onde o núcleo sai para a internet.
pub trait Web: Send + Sync {
    /// Envia o JSON e devolve o corpo da resposta. O erro é a falta de resposta.
    fn post_json(&self, url: &str, body: &str) -> Result<String, String>;

    /// Baixa o que está no endereço.
    fn get(&self, url: &str) -> Result<Vec<u8>, String>;
}

/// A internet de verdade, com pouca paciência: sem ela o app segue igual.
pub struct Internet;

impl Web for Internet {
    fn post_json(&self, url: &str, body: &str) -> Result<String, String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .into();
        agent
            .post(url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .send(body)
            .and_then(|mut response| response.body_mut().read_to_string())
            .map_err(|error| error.to_string())
    }

    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        {
            let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(wait) = last.and_then(|at| PACE.checked_sub(at.elapsed())) {
                std::thread::sleep(wait);
            }
            *last = Some(Instant::now());
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(5)))
            .timeout_global(Some(Duration::from_secs(30)))
            .user_agent(concat!("Tanko/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        agent
            .get(url)
            .call()
            .and_then(|mut response| response.body_mut().with_config().limit(LIMIT).read_to_vec())
            .map_err(|error| error.to_string())
    }
}

/// O que procurar: a série ou, sem ela, o título sem o número do capítulo.
/// `None` se não sobrar um nome que valha a busca.
pub(crate) fn search_name(details: &Details) -> Option<String> {
    let name = if details.series.is_empty() {
        without_chapter(&details.title)
    } else {
        details.series.clone()
    };
    (name.chars().filter(|c| c.is_alphabetic()).count() >= 2).then_some(name)
}

/// "Obra - Capítulo 5 (RAW)", "Obra 097" e "Obra vol 01-06" são "Obra".
fn without_chapter(title: &str) -> String {
    let mut depth = 0usize;
    let plain: String = title
        .chars()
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
        .collect();
    let words: Vec<&str> = plain.split([' ', '_']).filter(|w| !w.is_empty()).collect();
    let number = |word: &str| word.starts_with(|c: char| c.is_ascii_digit());
    let marked = (1..words.len()).find(|&i| {
        if volume_range(&words[i..]) {
            return true;
        }
        let word = words[i].to_lowercase();
        let mark = word.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
        (CHAPTER_MARKS.contains(&mark)
            && (number(word[mark.len()..].trim_start_matches('.'))
                || words.get(i + 1).is_some_and(|next| number(next))))
            || word.starts_with('#') && number(&word[1..])
    });
    let mut end = marked.unwrap_or(words.len());
    // Sem marca, só o que claramente conta capítulos: "097" ou "0-14", não "2".
    let digits =
        |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit() || c == '.');
    let counts = |word: &str| {
        word.len() >= 3 && digits(word)
            || word
                .split_once('-')
                .is_some_and(|(first, last)| digits(first) && digits(last))
    };
    if marked.is_none() && end > 1 && counts(words[end - 1]) {
        end -= 1;
    }
    words[..end]
        .join(" ")
        .trim_end_matches([' ', '-', '–', '—', ',', ':'])
        .to_string()
}

/// Se as palavras começam com vários volumes, como "vol 01-06" ou "v01~v06".
fn volume_range(words: &[&str]) -> bool {
    let word = words[0].to_lowercase();
    let Some(rest) = [
        "volumes", "volume", "vols.", "vols", "vol.", "vol", "v.", "v",
    ]
    .iter()
    .find_map(|mark| word.strip_prefix(mark)) else {
        return false;
    };
    let range = if rest.is_empty() {
        words.get(1).copied().unwrap_or_default()
    } else {
        rest
    };
    let number = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    range
        .split_once(['-', '~', '–'])
        .is_some_and(|(first, last)| number(first) && number(last.trim_start_matches(['v', 'V'])))
}

/// Uma obra reconhecida pelo nome.
#[derive(Clone)]
pub(crate) struct Work {
    /// O número dela no AniList.
    pub id: Option<u64>,
    pub author: String,
    /// Os títulos dela em inglês, romanizado e original.
    pub titles: Vec<String>,
}

/// `Ok(None)` quando não há certeza; `Err` quando o serviço não respondeu.
pub(crate) fn find(web: &dyn Web, name: &str) -> Result<Option<Work>, String> {
    let body = json!({ "query": QUERY, "variables": { "search": name } });
    let answer = web.post_json(ADDRESS, &body.to_string())?;
    Ok(serde_json::from_str(&answer)
        .ok()
        .and_then(|answer| work_of(&answer, name)))
}

/// Só letras e números, para "Shangri-La" e "Shangri La" serem iguais.
fn key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// A obra com este nome. Quem tem o nome como título passa na frente
/// de quem o tem só como apelido.
fn work_of(answer: &Value, name: &str) -> Option<Work> {
    let wanted = key(name);
    let is = |title: &Value| title.as_str().is_some_and(|title| key(title) == wanted);
    let media = answer["data"]["Page"]["media"].as_array()?;
    let mut found: Vec<&Value> = media
        .iter()
        .filter(|media| {
            ["romaji", "english", "native"]
                .iter()
                .any(|&kind| is(&media["title"][kind]))
        })
        .collect();
    if found.is_empty() {
        found = media
            .iter()
            .filter(|media| media["synonyms"].as_array().into_iter().flatten().any(is))
            .collect();
    }
    let mut works: Vec<(u64, Work)> = found
        .into_iter()
        .filter_map(|media| {
            let titles = ["english", "romaji", "native"]
                .iter()
                .filter_map(|&kind| media["title"][kind].as_str().map(str::to_string))
                .collect();
            let work = Work {
                titles,
                id: media["id"].as_u64(),
                author: credited(media)?,
            };
            Some((media["popularity"].as_u64().unwrap_or(0), work))
        })
        .collect();
    works.sort_by_key(|work| std::cmp::Reverse(work.0));
    let (popularity, first) = works.first()?;
    works
        .iter()
        .all(|(other, work)| {
            work.author == first.author || other.saturating_mul(DOMINANCE) < *popularity
        })
        .then(|| first.clone())
}

/// Quem assina uma obra.
fn credited(media: &Value) -> Option<String> {
    let staff = media["staff"]["edges"].as_array()?;
    let named = |wanted: &[&str]| {
        let mut names: Vec<&str> = Vec::new();
        for &wanted in wanted {
            for edge in staff {
                // "Story & Art (vol 1-3)" é "story".
                let role = edge["role"].as_str().unwrap_or_default().to_lowercase();
                let role = role.split(['&', '(']).next().unwrap_or_default().trim();
                if role == wanted
                    && let Some(name) = edge["node"]["name"]["full"].as_str()
                    && !names.contains(&name)
                {
                    names.push(name);
                }
            }
        }
        (!names.is_empty()).then(|| names.join(", "))
    };
    named(&ROLES).or_else(|| named(&[FALLBACK_ROLE]))
}
