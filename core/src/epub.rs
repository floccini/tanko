//! EPUB 3 de layout fixo, uma imagem por Página, com os metadados de quadrinho
//! que o Kindle lê. É a entrada do conversor.

use std::io::{Seek, Write};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{Error, ReadingDirection, page::fit};

pub struct EpubWriter<W: Write + Seek> {
    zip: ZipWriter<W>,
    pages: usize,
    /// Tela declarada no Livro. Cada imagem é encaixada nela, sem distorção.
    screen: (u32, u32),
    direction: ReadingDirection,
    /// Onde cada Capítulo começa.
    chapters: Vec<(usize, String)>,
    /// O JPEG da primeira Página.
    first: Vec<u8>,
    cover: Option<Vec<u8>>,
    series: Option<(String, Option<u32>)>,
    author: String,
}

fn stored() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Stored)
}

fn deflated() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

impl<W: Write + Seek> EpubWriter<W> {
    pub fn new(out: W, screen: (u32, u32), direction: ReadingDirection) -> Result<Self, Error> {
        let mut epub = Self {
            zip: ZipWriter::new(out),
            pages: 0,
            screen,
            direction,
            chapters: Vec::new(),
            first: Vec::new(),
            cover: None,
            series: None,
            author: String::new(),
        };
        // O mimetype precisa ser a primeira entrada, sem compressão.
        epub.add("mimetype", b"application/epub+zip", stored())?;
        epub.add(
            "META-INF/container.xml",
            br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#,
            deflated(),
        )?;
        epub.add(
            "OEBPS/style.css",
            b"@page { margin: 0; }\nbody { margin: 0; padding: 0; }\nimg { display: block; margin: 0; padding: 0; }\n",
            deflated(),
        )?;
        Ok(epub)
    }

    fn add(&mut self, name: &str, data: &[u8], options: SimpleFileOptions) -> Result<(), Error> {
        self.zip.start_file(name, options).map_err(Error::write)?;
        self.zip.write_all(data).map_err(Error::write)
    }

    /// A próxima Página abre um Capítulo.
    pub fn chapter(&mut self, label: &str) {
        self.chapters.push((self.pages, label.to_string()));
    }

    /// A imagem da Capa. Sem ela, ou sendo a própria primeira Página, a Página
    /// é a Capa.
    pub fn cover(&mut self, jpeg: Vec<u8>) {
        self.cover = Some(jpeg);
    }

    pub fn series(&mut self, name: &str, volume: Option<u32>) {
        self.series = Some((name.to_string(), volume));
    }

    pub fn author(&mut self, name: &str) {
        self.author = name.to_string();
    }

    /// Acrescenta a próxima Página.
    pub fn page(&mut self, jpeg: &[u8], width: u32, height: u32) -> Result<(), Error> {
        let i = self.pages;
        let (screen_w, screen_h) = self.screen;
        let (w, h) = fit((width, height), self.screen);
        let (left, top) = ((screen_w - w) / 2, (screen_h - h) / 2);
        let n = i + 1;
        let xhtml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml">
<head><title>Página {n}</title><meta name="viewport" content="width={screen_w}, height={screen_h}"/><link rel="stylesheet" type="text/css" href="style.css"/></head>
<body><div><img src="images/p{i:05}.jpg" alt="{n}" width="{w}" height="{h}" style="width:{w}px;height:{h}px;margin-left:{left}px;margin-top:{top}px"/></div></body>
</html>"#
        );
        self.add(&format!("OEBPS/images/p{i:05}.jpg"), jpeg, stored())?;
        self.add(
            &format!("OEBPS/p{i:05}.xhtml"),
            xhtml.as_bytes(),
            deflated(),
        )?;
        if i == 0 {
            self.first = jpeg.to_vec();
        }
        self.pages += 1;
        Ok(())
    }

    pub fn finish(mut self, title: &str, id: &str) -> Result<(), Error> {
        let title = escape(title);
        // Sem autor, o Kindle mostraria "Unknown".
        let author = escape(if self.author.is_empty() {
            "Tankō"
        } else {
            &self.author
        });
        let (screen_w, screen_h) = self.screen;
        let direction = self.direction.code();
        let writing = match self.direction {
            ReadingDirection::RightToLeft => "rl",
            ReadingDirection::LeftToRight => "lr",
        };
        let (mut manifest, mut spine) = (String::new(), String::new());
        // Uma Capa diferente da primeira Página é uma imagem à parte, que não
        // entra na leitura.
        let apart = self.cover.take().filter(|cover| *cover != self.first);
        let cover_id = if let Some(jpeg) = &apart {
            self.add("OEBPS/images/capa.jpg", jpeg, stored())?;
            manifest.push_str(
                r#"<item id="capa" href="images/capa.jpg" media-type="image/jpeg" properties="cover-image"/>
"#,
            );
            "capa"
        } else {
            "img00000"
        };
        let collection = self.series.as_ref().map_or_else(String::new, |(name, volume)| {
            let name = escape(name);
            let position = volume.map_or_else(String::new, |v| {
                format!("\n<meta refines=\"#serie\" property=\"group-position\">{v}</meta>")
            });
            format!(
                "<meta property=\"belongs-to-collection\" id=\"serie\">{name}</meta>\n<meta refines=\"#serie\" property=\"collection-type\">series</meta>{position}\n"
            )
        });
        for i in 0..self.pages {
            let cover = if i == 0 && apart.is_none() {
                r#" properties="cover-image""#
            } else {
                ""
            };
            manifest.push_str(&format!(
                r#"<item id="img{i:05}" href="images/p{i:05}.jpg" media-type="image/jpeg"{cover}/>
<item id="p{i:05}" href="p{i:05}.xhtml" media-type="application/xhtml+xml"/>
"#
            ));
            spine.push_str(&format!("<itemref idref=\"p{i:05}\"/>\n"));
        }
        let opf = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<package version="3.0" xmlns="http://www.idpf.org/2007/opf" unique-identifier="uid" prefix="rendition: http://www.idpf.org/vocab/rendition/#">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="uid">{id}</dc:identifier>
<dc:title>{title}</dc:title>
<dc:creator>{author}</dc:creator>
<dc:language>pt-BR</dc:language>
<meta property="dcterms:modified">2026-01-01T00:00:00Z</meta>
<meta property="rendition:layout">pre-paginated</meta>
<meta property="rendition:orientation">portrait</meta>
<meta property="rendition:spread">none</meta>
{collection}<meta name="cover" content="{cover_id}"/>
<meta name="fixed-layout" content="true"/>
<meta name="original-resolution" content="{screen_w}x{screen_h}"/>
<meta name="book-type" content="comic"/>
<meta name="primary-writing-mode" content="horizontal-{writing}"/>
<meta name="zero-gutter" content="true"/>
<meta name="zero-margin" content="true"/>
<meta name="orientation-lock" content="portrait"/>
</metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
<item id="css" href="style.css" media-type="text/css"/>
{manifest}</manifest>
<spine toc="ncx" page-progression-direction="{direction}">
{spine}</spine>
</package>"#
        );
        self.add("OEBPS/content.opf", opf.as_bytes(), deflated())?;
        // As Páginas antes do primeiro Capítulo ficam sob o título do Livro.
        let mut links = String::new();
        let mut points = String::new();
        let opening = (self.chapters.first().is_none_or(|c| c.0 > 0)).then(|| (0, title.clone()));
        let chapters = self.chapters.iter().map(|(page, l)| (*page, escape(l)));
        for (order, (page, label)) in opening.into_iter().chain(chapters).enumerate() {
            let order = order + 1;
            links.push_str(&format!(
                r#"<li><a href="p{page:05}.xhtml">{label}</a></li>"#
            ));
            points.push_str(&format!(
                r#"<navPoint id="c{order}" playOrder="{order}"><navLabel><text>{label}</text></navLabel><content src="p{page:05}.xhtml"/></navPoint>"#
            ));
        }
        let nav = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>{title}</title></head>
<body><nav epub:type="toc"><ol>{links}</ol></nav></body>
</html>"#
        );
        self.add("OEBPS/nav.xhtml", nav.as_bytes(), deflated())?;
        let ncx = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
<head><meta name="dtb:uid" content="{id}"/></head>
<docTitle><text>{title}</text></docTitle>
<navMap>{points}</navMap>
</ncx>"#
        );
        self.add("OEBPS/toc.ncx", ncx.as_bytes(), deflated())?;
        self.zip.finish().map_err(Error::write)?;
        Ok(())
    }
}
