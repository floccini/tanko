//! A Capa que não vem da Fonte: a buscada no MangaDex e a escolhida pelo
//! usuário, ambas copiadas para os dados do app.

use std::{
    collections::HashSet,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
};

use image::ImageFormat;
use serde_json::Value;

use crate::{Error, Web, queue::Entry, source::Source};

const DIR: &str = "capas";
const API: &str = "https://api.mangadex.org";
const UPLOADS: &str = "https://uploads.mangadex.org/covers";
/// Quantas capas o MangaDex entrega por vez, e o limite de pedidos por obra.
const PAGE: usize = 100;
const PAGES: usize = 5;

/// Onde está a cópia de uma Capa.
pub(crate) fn path(data: &Path, name: &str) -> PathBuf {
    data.join(DIR).join(name)
}

/// Guarda a imagem e devolve o nome da cópia, que muda com o conteúdo.
pub(crate) fn store(data: &Path, image: &[u8]) -> Result<String, Error> {
    let mut hash = DefaultHasher::new();
    image.hash(&mut hash);
    let extension = match image::guess_format(image) {
        Ok(ImageFormat::Png) => "png",
        Ok(ImageFormat::WebP) => "webp",
        _ => "jpg",
    };
    let name = format!("{:016x}.{extension}", hash.finish());
    let target = path(data, &name);
    let partial = path(data, &format!("{name}.tmp"));
    fs::create_dir_all(data.join(DIR))
        .and_then(|()| fs::write(&partial, image))
        .and_then(|()| fs::rename(&partial, &target))
        .map_err(Error::write)?;
    Ok(name)
}

/// Apaga as cópias que nenhum Livro usa mais.
pub(crate) fn sweep(data: &Path, entries: &[Entry]) {
    let Ok(files) = fs::read_dir(data.join(DIR)) else {
        return;
    };
    let mut used = HashSet::new();
    for entry in entries {
        used.extend([&entry.own_cover, &entry.web_cover].into_iter().flatten());
        if let Source::Joined(parts) = &entry.source {
            for part in parts {
                used.extend([&part.own_cover, &part.web_cover].into_iter().flatten());
            }
        }
    }
    for file in files.flatten() {
        if !used.iter().any(|name| file.file_name() == name.as_str()) {
            // O que sobrar fica para a próxima vez.
            let _ = fs::remove_file(file.path());
        }
    }
}

/// A capa do volume (sem ele, do primeiro) na obra do MangaDex que é a mesma do
/// AniList, de preferência a japonesa. A obra é procurada por um título de cada
/// vez, porque o MangaDex nem sempre a acha por todos. Uma obra sem volumes numerados, como um
/// one-shot, tem uma capa só. `Ok(None)` se não houver; `Err` se o serviço não
/// respondeu.
pub(crate) fn find(
    web: &dyn Web,
    titles: &[&str],
    anilist: u64,
    volume: Option<u32>,
) -> Result<Option<Vec<u8>>, String> {
    let anilist = anilist.to_string();
    let mut work = None;
    for (i, title) in titles.iter().enumerate() {
        if titles[..i].contains(title) {
            continue;
        }
        work = search(web, title, &anilist)?;
        if work.is_some() {
            break;
        }
    }
    let Some(work) = work else {
        return Ok(None);
    };
    let wanted = volume.unwrap_or(1);
    let mut found: Option<String> = None;
    let mut numbered = false;
    let mut single: Option<String> = None;
    for page in 0..PAGES {
        let covers = get_json(
            web,
            &format!(
                "{API}/cover?limit={PAGE}&offset={}&order%5Bvolume%5D=asc&manga%5B%5D={work}",
                page * PAGE
            ),
        )?;
        let mut japanese = None;
        for cover in items(&covers) {
            let attributes = &cover["attributes"];
            // "1.1" é uma variante, e não o volume 1.
            let number = attributes["volume"].as_str();
            numbered |= number.is_some();
            let Some(file) = attributes["fileName"].as_str() else {
                continue;
            };
            if number.is_none() && (single.is_none() || attributes["locale"] == "ja") {
                single = Some(file.to_string());
            }
            if !number.is_some_and(|v| v.parse() == Ok(wanted)) {
                continue;
            }
            if attributes["locale"] == "ja" {
                japanese = Some(file.to_string());
                break;
            }
            found.get_or_insert_with(|| file.to_string());
        }
        let last = (page + 1) * PAGE >= covers["total"].as_u64().unwrap_or(0) as usize;
        if japanese.is_some() || last {
            found = japanese.or(found);
            break;
        }
    }
    let single = single.filter(|_| volume.is_none() && !numbered);
    let Some(file) = found.or(single) else {
        return Ok(None);
    };
    web.get(&format!("{UPLOADS}/{work}/{file}")).map(Some)
}

/// O número no MangaDex da obra do AniList, se a busca pelo título a trouxer.
fn search(web: &dyn Web, title: &str, anilist: &str) -> Result<Option<String>, String> {
    let query: String = title
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect();
    let works = get_json(web, &format!("{API}/manga?limit=100&title={query}"))?;
    Ok(items(&works)
        .iter()
        .find(|work| work["attributes"]["links"]["al"] == anilist)
        .and_then(|work| work["id"].as_str())
        .map(str::to_string))
}

fn get_json(web: &dyn Web, url: &str) -> Result<Value, String> {
    serde_json::from_slice(&web.get(url)?).map_err(|error| error.to_string())
}

fn items(answer: &Value) -> &[Value] {
    answer["data"].as_array().map_or(&[], Vec::as_slice)
}
