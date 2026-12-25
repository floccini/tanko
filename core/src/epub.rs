//! EPUB 3 de layout fixo, uma imagem por Página, com os metadados de quadrinho
//! que o Kindle lê. É a entrada do conversor.

use std::io::{Seek, Write};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::Error;

/// Tela declarada no Livro, em 3:4. Provisória até os Perfis (issue #7) e a
/// confirmação no aparelho (issue #3). As imagens não são redimensionadas: cada
/// uma é encaixada nesta tela, sem distorção, e o Kindle ajusta à sua.
const SCREEN: (u32, u32) = (1272, 1696);

pub struct EpubWriter<W: Write + Seek> {
    zip: ZipWriter<W>,
    pages: usize,
    /// Onde cada Capítulo começa.
    chapters: Vec<(usize, String)>,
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
    pub fn new(out: W) -> Result<Self, Error> {
        let mut epub = Self {
            zip: ZipWriter::new(out),
            pages: 0,
            chapters: Vec::new(),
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

    /// Acrescenta a próxima Página. A primeira também é a Capa.
    pub fn page(&mut self, jpeg: &[u8], width: u32, height: u32) -> Result<(), Error> {
        let i = self.pages;
        let (screen_w, screen_h) = SCREEN;
        let scale = f64::min(
            f64::from(screen_w) / f64::from(width),
            f64::from(screen_h) / f64::from(height),
        );
        let w = ((f64::from(width) * scale).round() as u32).clamp(1, screen_w);
        let h = ((f64::from(height) * scale).round() as u32).clamp(1, screen_h);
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
        self.pages += 1;
        Ok(())
    }

    pub fn finish(mut self, title: &str, id: &str) -> Result<(), Error> {
        let title = escape(title);
        let (screen_w, screen_h) = SCREEN;
        let (mut manifest, mut spine) = (String::new(), String::new());
        for i in 0..self.pages {
            let cover = if i == 0 {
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
<dc:language>pt-BR</dc:language>
<meta property="dcterms:modified">2026-01-01T00:00:00Z</meta>
<meta property="rendition:layout">pre-paginated</meta>
<meta property="rendition:orientation">portrait</meta>
<meta property="rendition:spread">none</meta>
<meta name="cover" content="img00000"/>
<meta name="fixed-layout" content="true"/>
<meta name="original-resolution" content="{screen_w}x{screen_h}"/>
<meta name="book-type" content="comic"/>
<meta name="primary-writing-mode" content="horizontal-rl"/>
<meta name="zero-gutter" content="true"/>
<meta name="zero-margin" content="true"/>
<meta name="orientation-lock" content="portrait"/>
</metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
<item id="css" href="style.css" media-type="text/css"/>
{manifest}</manifest>
<spine toc="ncx" page-progression-direction="rtl">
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
