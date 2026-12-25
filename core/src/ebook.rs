//! EPUB de mangá como Fonte: a ordem das imagens, os Capítulos e os dados do
//! Livro saem do próprio arquivo. As imagens são lidas como estão, sem
//! renderizar a página, e por isso só entra o EPUB em que cada página é uma.
//! O conteúdo é tratado como não confiável.

use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{BufReader, Read},
};

use roxmltree::{Document, Node, ParsingOptions};
use zip::ZipArchive;

use crate::{Details, Error};

type Zip = ZipArchive<BufReader<File>>;

/// Teto por documento de texto do EPUB, que costuma ter poucos KB.
const MAX_XML_BYTES: u64 = 5 * 1024 * 1024;

const OPS: &str = "http://www.idpf.org/2007/ops";

/// Embaralhar fontes tipográficas não é DRM.
const FONT_OBFUSCATION: [&str; 2] = [
    "http://www.idpf.org/2008/embedding",
    "http://ns.adobe.com/pdf/enc#RC",
];

/// Uma imagem, na ordem de leitura.
pub(crate) struct Image {
    /// O número da entrada no ZIP.
    pub index: usize,
    /// O caminho dentro do EPUB, sem repetir: é o que identifica a imagem.
    pub name: String,
    pub chapter: Option<String>,
}

pub(crate) struct Book {
    pub images: Vec<Image>,
    /// O que o arquivo diz do Livro; vazio no que ele não diz.
    pub details: Details,
}

/// Se o ZIP é um EPUB, tenha o nome que tiver.
pub(crate) fn is_epub(zip: &mut Zip) -> bool {
    let Ok(entry) = zip.by_name("mimetype") else {
        return false;
    };
    let mut data = Vec::new();
    entry.take(64).read_to_end(&mut data).is_ok()
        && data.trim_ascii().starts_with(b"application/epub+zip")
}

/// Um item do manifesto.
struct Item {
    path: String,
    media: String,
    properties: String,
}

pub(crate) fn open(zip: &mut Zip) -> Result<Book, Error> {
    refuse_protected(zip)?;
    let container = text(zip, "META-INF/container.xml")?;
    let container = parse(&container)?;
    let package_path = elements(container.root(), "rootfile")
        .find_map(|node| node.attribute("full-path"))
        .ok_or_else(|| Error::unreadable("EPUB sem pacote"))?
        .to_string();
    let package = text(zip, &package_path)?;
    let package = parse(&package)?;

    let items: HashMap<&str, Item> = elements(package.root(), "item")
        .filter_map(|node| {
            let item = Item {
                path: resolve(&package_path, node.attribute("href")?),
                media: node.attribute("media-type").unwrap_or_default().into(),
                properties: node.attribute("properties").unwrap_or_default().into(),
            };
            Some((node.attribute("id")?, item))
        })
        .collect();
    let spine = elements(package.root(), "spine")
        .next()
        .ok_or_else(|| Error::unreadable("EPUB sem ordem de leitura"))?;

    let mut images = Vec::new();
    // A posição da primeira imagem de cada documento, para o índice.
    let mut documents = HashMap::new();
    let mut uses: HashMap<String, usize> = HashMap::new();
    for reference in elements(spine, "itemref") {
        let Some(item) = reference.attribute("idref").and_then(|id| items.get(id)) else {
            return Err(Error::unreadable("EPUB com uma página que não existe"));
        };
        // O que está fora da leitura, e o índice do próprio EPUB, que o Livro
        // refaz, não são páginas.
        if reference.attribute("linear") == Some("no") || has(&item.properties, "nav") {
            continue;
        }
        let number = images.len() + 1;
        let refused = || {
            let file = item.path.rsplit('/').next().unwrap_or_default();
            Error::PageNotImage {
                page: format!("{number} ({file})"),
            }
        };
        let image = if item.media.starts_with("image/") && item.media != "image/svg+xml" {
            item.path.clone()
        } else {
            let page = text(zip, &item.path)?;
            only_image(&parse(&page)?, &item.path).ok_or_else(refused)?
        };
        documents.entry(item.path.clone()).or_insert(images.len());
        let index = zip
            .index_for_name(&image)
            .ok_or_else(|| Error::unreadable(format!("falta a imagem {image}")))?;
        check_image(zip, index, &image, &items)?;
        let count = uses.entry(image.clone()).or_default();
        *count += 1;
        // A mesma imagem em duas páginas (uma folha em branco, por exemplo).
        let name = match *count {
            1 => image,
            again => format!("{image}#{again}"),
        };
        images.push(Image {
            index,
            name,
            chapter: None,
        });
    }
    if images.is_empty() {
        return Err(Error::NoImages);
    }

    // Um índice com defeito não impede o Livro: ele só fica sem Capítulos.
    let toc = toc(zip, &items, spine.attribute("toc")).unwrap_or_default();
    chapters(&mut images, &documents, toc);

    Ok(Book {
        images,
        details: details(&package),
    })
}

/// DRM da Adobe, da Apple e afins. O app não remove proteção.
fn refuse_protected(zip: &mut Zip) -> Result<(), Error> {
    let names = ["META-INF/rights.xml", "META-INF/sinf.xml"];
    if names.iter().any(|name| zip.index_for_name(name).is_some()) {
        return Err(Error::DrmProtected);
    }
    if zip.index_for_name("META-INF/encryption.xml").is_none() {
        return Ok(());
    }
    let encryption = text(zip, "META-INF/encryption.xml")?;
    let encryption = parse(&encryption).map_err(|_| Error::DrmProtected)?;
    let only_fonts = elements(encryption.root(), "EncryptedData").all(|data| {
        elements(data, "EncryptionMethod")
            .next()
            .and_then(|method| method.attribute("Algorithm"))
            .is_some_and(|algorithm| FONT_OBFUSCATION.contains(&algorithm))
    });
    if only_fonts {
        Ok(())
    } else {
        Err(Error::DrmProtected)
    }
}

/// A imagem precisa ser de um tipo aceito e não ter senha.
fn check_image(
    zip: &mut Zip,
    index: usize,
    path: &str,
    items: &HashMap<&str, Item>,
) -> Result<(), Error> {
    let entry = zip.by_index_raw(index).map_err(Error::unreadable)?;
    if entry.encrypted() {
        return Err(Error::PasswordProtected);
    }
    let media = items.values().find(|item| item.path == path);
    let accepted = crate::source::is_image_name(path)
        || media.is_some_and(|item| {
            matches!(
                item.media.as_str(),
                "image/jpeg" | "image/png" | "image/webp"
            )
        });
    if accepted {
        Ok(())
    } else {
        Err(Error::UnsupportedImage { name: path.into() })
    }
}

/// A única imagem de uma página sem texto. A mesma imagem repetida, como na
/// ampliação de quadros dos EPUB para Kindle, conta uma vez.
fn only_image(page: &Document, path: &str) -> Option<String> {
    let body = elements(page.root(), "body")
        .next()
        .unwrap_or_else(|| page.root_element());
    let mut found = None;
    for node in body.descendants() {
        if node.is_text() {
            let shown = !node.ancestors().any(|parent| {
                matches!(
                    parent.tag_name().name(),
                    "script" | "style" | "title" | "desc" | "metadata" | "noscript"
                )
            });
            let written = node
                .text()
                .is_some_and(|text| text.chars().any(|c| !c.is_whitespace() && c != '\u{200b}'));
            if shown && written {
                return None;
            }
            continue;
        }
        let href = match node.tag_name().name() {
            "img" => node.attribute("src"),
            // Dentro de um SVG, com ou sem o prefixo `xlink:`.
            "image" => node
                .attributes()
                .find(|attribute| attribute.name() == "href")
                .map(|attribute| attribute.value()),
            _ => continue,
        }?;
        if href.starts_with("data:") {
            return None;
        }
        let image = resolve(path, href);
        if found.as_ref().is_some_and(|other| *other != image) {
            return None;
        }
        found = Some(image);
    }
    found
}

/// Uma entrada do índice: o documento para onde aponta e o nome, com os níveis
/// de cima na frente, como as subpastas de uma Fonte.
type Entry = (String, String);

/// O índice do EPUB 3 ou, sem ele, o do EPUB 2.
fn toc(zip: &mut Zip, items: &HashMap<&str, Item>, ncx: Option<&str>) -> Option<Vec<Entry>> {
    if let Some(nav) = items.values().find(|item| has(&item.properties, "nav")) {
        let source = text(zip, &nav.path).ok()?;
        let document = parse(&source).ok()?;
        let list = elements(document.root(), "nav").find(|node| {
            node.attribute((OPS, "type"))
                .is_some_and(|kind| has(kind, "toc"))
        });
        if let Some(list) = list {
            let entries = outline(list, &nav.path, "li", |li| {
                let link = li.children().find(|c| is(c, "a"))?;
                Some((content(link), link.attribute("href")?))
            });
            if !entries.is_empty() {
                return Some(entries);
            }
        }
    }
    let ncx = ncx.and_then(|id| items.get(id)).or_else(|| {
        items
            .values()
            .find(|item| item.media == "application/x-dtbncx+xml")
    })?;
    let source = text(zip, &ncx.path).ok()?;
    let document = parse(&source).ok()?;
    Some(outline(document.root(), &ncx.path, "navPoint", |point| {
        let child = |name| point.children().find(|c| is(c, name));
        let label = content(child("navLabel")?);
        Some((label, child("content")?.attribute("src")?))
    }))
}

/// Se o nó é um elemento deste nome.
fn is(node: &Node, name: &str) -> bool {
    node.is_element() && node.tag_name().name() == name
}

/// As entradas de uma árvore de índice, na ordem do documento.
fn outline<'a>(
    root: Node<'a, 'a>,
    path: &str,
    level: &str,
    entry: impl Fn(Node<'a, 'a>) -> Option<(String, &'a str)>,
) -> Vec<Entry> {
    elements(root, level)
        .filter_map(|node| {
            let (label, href) = entry(node)?;
            let mut labels: Vec<String> = node
                .ancestors()
                .skip(1)
                .filter(|parent| is(parent, level))
                .filter_map(|parent| entry(parent).map(|(label, _)| label))
                .take(3)
                .collect();
            labels.reverse();
            labels.push(label);
            labels.retain(|label| !label.is_empty());
            (!labels.is_empty()).then(|| (resolve(path, href), labels.join(" / ")))
        })
        .collect()
}

/// Cada entrada do índice vale da página dela até a da próxima.
fn chapters(images: &mut [Image], documents: &HashMap<String, usize>, toc: Vec<Entry>) {
    let mut starts: Vec<(usize, String)> = toc
        .into_iter()
        .filter_map(|(path, label)| Some((*documents.get(&path)?, label)))
        .collect();
    // Na mesma página, fica a última: a mais específica.
    starts.sort_by_key(|start| start.0);
    starts.reverse();
    let mut seen = HashSet::new();
    starts.retain(|start| seen.insert(start.0));
    starts.reverse();
    // Um só Capítulo com o Livro inteiro não diz nada.
    if matches!(starts.as_slice(), [(0, _)]) {
        return;
    }
    let mut next = starts.into_iter().peekable();
    let mut current = None;
    for (position, image) in images.iter_mut().enumerate() {
        if let Some((_, label)) = next.next_if(|start| start.0 == position) {
            current = Some(label);
        }
        image.chapter = current.clone();
    }
}

/// Título, série, volume e autor declarados no pacote.
fn details(package: &Document) -> Details {
    let root = package.root();
    // `<meta refines="#id" property="...">`, do EPUB 3.
    let refined = |id: Option<&str>, property: &str| {
        let id = format!("#{}", id?);
        elements(root, "meta")
            .find(|meta| {
                meta.attribute("refines") == Some(id.as_str())
                    && meta.attribute("property") == Some(property)
            })
            .map(content)
    };
    // `<meta name="..." content="...">`, como o Calibre grava no EPUB 2.
    let named = |name: &str| {
        elements(root, "meta")
            .find(|meta| meta.attribute("name") == Some(name))
            .and_then(|meta| meta.attribute("content"))
            .map(|content| content.trim().to_string())
    };
    let title = elements(root, "title").next().map(content);
    let creators: Vec<Node> = elements(root, "creator").collect();
    let is_author = |node: &&Node| {
        node.attributes()
            .any(|a| a.name() == "role" && a.value() == "aut")
            || refined(node.attribute("id"), "role").as_deref() == Some("aut")
    };
    let author = creators
        .iter()
        .find(is_author)
        .or_else(|| creators.first())
        .map(|node| content(*node))
        // Preenchimento de quem converteu, não um autor.
        .filter(|name| {
            !["unknown", "desconhecido", "kcc", "tankō", "tanko"]
                .contains(&name.to_lowercase().as_str())
        });
    let collection = elements(root, "meta")
        .find(|meta| meta.attribute("property") == Some("belongs-to-collection"));
    let series = collection.map(content).or_else(|| named("calibre:series"));
    let volume = collection
        .and_then(|meta| refined(meta.attribute("id"), "group-position"))
        .or_else(|| named("calibre:series_index"))
        // O Calibre grava "3.0"; "3.5" não é um número de volume.
        .and_then(|text| text.parse::<f64>().ok())
        .filter(|v| v.fract() == 0.0 && (0.0..1900.0).contains(v))
        .map(|v| v as u32);
    let series = series.unwrap_or_default();
    Details {
        title: title.unwrap_or_default(),
        volume: volume.filter(|_| !series.is_empty()),
        series,
        author: author.unwrap_or_default(),
    }
}

/// O texto de um elemento, com o dos filhos, em uma linha.
fn content(node: Node) -> String {
    let text: String = node
        .descendants()
        .filter(|n| n.is_text())
        .filter_map(|n| n.text())
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Os elementos de um nome, em qualquer espaço de nomes.
fn elements<'a, 'input>(
    root: Node<'a, 'input>,
    name: &str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    root.descendants()
        .filter(move |node| node.is_element() && node.tag_name().name() == name)
}

/// Se uma lista separada por espaços tem o valor.
fn has(list: &str, value: &str) -> bool {
    list.split_whitespace().any(|item| item == value)
}

fn text(zip: &mut Zip, name: &str) -> Result<String, Error> {
    let entry = zip.by_name(name).map_err(Error::unreadable)?;
    let mut data = Vec::new();
    entry
        .take(MAX_XML_BYTES)
        .read_to_end(&mut data)
        .map_err(Error::unreadable)?;
    let text = crate::metadata::decode(&data).ok_or_else(|| Error::unreadable(name))?;
    // Entidade do HTML que o XML não conhece, comum em páginas de EPUB.
    Ok(text.replace("&nbsp;", " "))
}

fn parse(text: &str) -> Result<Document<'_>, Error> {
    let options = ParsingOptions {
        allow_dtd: true,
        nodes_limit: 100_000,
        ..ParsingOptions::default()
    };
    Document::parse_with_options(text, options).map_err(Error::unreadable)
}

/// O caminho no ZIP do que `href` aponta, a partir do documento `base`.
fn resolve(base: &str, href: &str) -> String {
    let href = href.split(['#', '?']).next().unwrap_or_default();
    if href.is_empty() {
        return base.to_string();
    }
    let mut parts: Vec<&str> = base.split('/').collect();
    parts.pop();
    if href.starts_with('/') {
        parts.clear();
    }
    let href = percent_decoded(href);
    for part in href.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// "p%C3%A1gina%201.jpg" é "página 1.jpg".
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%')
            .then(|| text.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        decoded.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&decoded).into_owned()
}
