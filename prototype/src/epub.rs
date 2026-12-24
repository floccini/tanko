//! EPUB 3 de layout fixo, com os metadados de quadrinho que o Kindle lê.
//! É o EPUB entregue ao Send to Kindle e a entrada do kindling-mobi.

use std::io::{Cursor, Write};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::pages::{Page, Screen};

pub fn build(
    pages: &[Page],
    screen: Screen,
    title: &str,
    id: &str,
) -> zip::result::ZipResult<Vec<u8>> {
    let Screen { w, h } = screen;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut add = |name: &str, data: &[u8], opts| -> zip::result::ZipResult<()> {
        zip.start_file(name, opts)?;
        zip.write_all(data)?;
        Ok(())
    };

    // O mimetype precisa ser a primeira entrada, sem compressão.
    add("mimetype", b"application/epub+zip", stored)?;
    add(
        "META-INF/container.xml",
        br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#,
        deflated,
    )?;
    add(
        "OEBPS/style.css",
        b"@page { margin: 0; }\nbody { margin: 0; padding: 0; }\nimg { display: block; margin: 0; padding: 0; }\n",
        deflated,
    )?;

    let (mut manifest, mut spine, mut toc, mut ncx) =
        (String::new(), String::new(), String::new(), String::new());
    let mut order = 0;
    for (i, page) in pages.iter().enumerate() {
        add(&format!("OEBPS/images/p{i:03}.jpg"), &page.jpeg, stored)?;
        let name = if i == 0 {
            "Capa".into()
        } else {
            format!("Página {i}")
        };
        let xhtml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml">
<head><title>{name}</title><meta name="viewport" content="width={w}, height={h}"/><link rel="stylesheet" type="text/css" href="style.css"/></head>
<body><div><img src="images/p{i:03}.jpg" alt="{name}" width="{w}" height="{h}"/></div></body>
</html>"#
        );
        add(&format!("OEBPS/p{i:03}.xhtml"), xhtml.as_bytes(), deflated)?;

        let cover = if i == 0 {
            r#" properties="cover-image""#
        } else {
            ""
        };
        manifest.push_str(&format!(
            r#"<item id="img{i:03}" href="images/p{i:03}.jpg" media-type="image/jpeg"{cover}/>
<item id="p{i:03}" href="p{i:03}.xhtml" media-type="application/xhtml+xml"/>
"#
        ));
        spine.push_str(&format!("<itemref idref=\"p{i:03}\"/>\n"));
        if let Some(chapter) = page.chapter {
            order += 1;
            toc.push_str(&format!(
                "<li><a href=\"p{i:03}.xhtml\">{chapter}</a></li>\n"
            ));
            ncx.push_str(&format!(
                r#"<navPoint id="c{order}" playOrder="{order}"><navLabel><text>{chapter}</text></navLabel><content src="p{i:03}.xhtml"/></navPoint>
"#
            ));
        }
    }

    let opf = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package version="3.0" xmlns="http://www.idpf.org/2007/opf" unique-identifier="uid" prefix="rendition: http://www.idpf.org/vocab/rendition/#">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="uid">{id}</dc:identifier>
<dc:title>{title}</dc:title>
<dc:creator>Tankō</dc:creator>
<dc:language>pt-BR</dc:language>
<meta property="dcterms:modified">2026-01-01T00:00:00Z</meta>
<meta property="rendition:layout">pre-paginated</meta>
<meta property="rendition:orientation">portrait</meta>
<meta property="rendition:spread">none</meta>
<meta name="cover" content="img000"/>
<meta name="fixed-layout" content="true"/>
<meta name="original-resolution" content="{w}x{h}"/>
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
    add("OEBPS/content.opf", opf.as_bytes(), deflated)?;
    let nav = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Índice</title></head>
<body><nav epub:type="toc"><ol>
{toc}</ol></nav></body>
</html>"#
    );
    add("OEBPS/nav.xhtml", nav.as_bytes(), deflated)?;
    let ncx = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
<head><meta name="dtb:uid" content="{id}"/></head>
<docTitle><text>{title}</text></docTitle>
<navMap>
{ncx}</navMap>
</ncx>"#
    );
    add("OEBPS/toc.ncx", ncx.as_bytes(), deflated)?;

    Ok(zip.finish()?.into_inner())
}
