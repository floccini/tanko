//! Páginas de teste, desenhadas do zero. Cada uma responde a um item do roteiro.

use font8x8::UnicodeFonts;
use image::{GrayImage, Luma, codecs::jpeg::JpegEncoder};

pub const W: u32 = 1272;
pub const H: u32 = 1696;

const BLACK: u8 = 0;
const WHITE: u8 = 255;

fn rect(img: &mut GrayImage, x: u32, y: u32, w: u32, h: u32, c: u8) {
    for yy in y..(y + h).min(img.height()) {
        for xx in x..(x + w).min(img.width()) {
            img.put_pixel(xx, yy, Luma([c]));
        }
    }
}

fn frame(img: &mut GrayImage, x: u32, y: u32, w: u32, h: u32, t: u32, c: u8) {
    rect(img, x, y, w, t, c);
    rect(img, x, y + h - t, w, t, c);
    rect(img, x, y, t, h, c);
    rect(img, x + w - t, y, t, h, c);
}

/// Texto em fonte de 8x8 pixels ampliada `scale` vezes.
fn text(img: &mut GrayImage, x: u32, y: u32, scale: u32, c: u8, s: &str) {
    for (i, ch) in s.chars().enumerate() {
        let glyph = font8x8::BASIC_FONTS
            .get(ch)
            .or_else(|| font8x8::LATIN_FONTS.get(ch))
            .unwrap_or_else(|| panic!("sem glifo para {ch:?}"));
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..8 {
                if bits & (1 << col) != 0 {
                    let px = x + (i as u32 * 8 + col) * scale;
                    rect(img, px, y + row as u32 * scale, scale, scale, c);
                }
            }
        }
    }
}

fn centered(img: &mut GrayImage, y: u32, scale: u32, c: u8, s: &str) {
    let width = s.chars().count() as u32 * 8 * scale;
    text(img, (W - width) / 2, y, scale, c, s);
}

fn blank() -> GrayImage {
    GrayImage::from_pixel(W, H, Luma([WHITE]))
}

/// Moldura comum: número grande da Página, Capítulo e para onde avançar.
fn numbered(n: u32, chapter: u32, title: &str) -> GrayImage {
    let mut img = blank();
    centered(&mut img, 90, 20, BLACK, &n.to_string());
    centered(&mut img, 280, 5, BLACK, &format!("CAPÍTULO {chapter}"));
    centered(&mut img, 345, 4, BLACK, title);
    centered(&mut img, H - 150, 4, BLACK, "<== PRÓXIMA PÁGINA");
    img
}

fn cover() -> GrayImage {
    let mut img = blank();
    rect(&mut img, 0, 0, W, 520, BLACK);
    centered(&mut img, 130, 22, WHITE, "TANKO");
    centered(&mut img, 370, 6, WHITE, "MANGÁ DE TESTE");
    // Sol e raios: forma grande, fácil de reconhecer na miniatura.
    let (cx, cy) = (W as f32 / 2.0, 1080.0f32);
    for y in 520..H {
        for x in 0..W {
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            let d = dx.hypot(dy);
            let ray = (dy.atan2(dx) * 24.0 / std::f32::consts::TAU).rem_euclid(1.0) < 0.5;
            if d < 300.0 {
                img.put_pixel(x, y, Luma([60]));
            } else if d > 360.0 && ray {
                img.put_pixel(x, y, Luma([180]));
            }
        }
    }
    centered(&mut img, 1030, 14, WHITE, "CAPA");
    frame(&mut img, 0, 0, W, H, 16, BLACK);
    img
}

fn margins() -> GrayImage {
    let mut img = numbered(1, 1, "MARGENS E CORTE");
    for inset in [0u32, 20, 40, 80] {
        frame(
            &mut img,
            inset,
            inset,
            W - 2 * inset,
            H - 2 * inset,
            3,
            BLACK,
        );
    }
    for (i, line) in [
        "Molduras a 0, 20, 40 e 80 pixels",
        "da borda da imagem.",
        "",
        "Vê as quatro, nos quatro lados?",
        "Sobra faixa em algum lado?",
    ]
    .iter()
    .enumerate()
    {
        centered(&mut img, 620 + i as u32 * 60, 4, BLACK, line);
    }
    // Cantos cheios: se algum sumir, houve corte.
    for (x, y, label) in [
        (0, 0, "A"),
        (W - 70, 0, "B"),
        (0, H - 70, "C"),
        (W - 70, H - 70, "D"),
    ] {
        rect(&mut img, x, y, 70, 70, BLACK);
        text(&mut img, x + 11, y + 11, 6, WHITE, label);
    }
    img
}

fn sharpness() -> GrayImage {
    let mut img = numbered(2, 1, "NITIDEZ");
    for (i, period) in [1u32, 2, 3, 4].iter().enumerate() {
        let x0 = 112 + i as u32 * 272;
        for y in 0..120 {
            for x in 0..232 {
                if (x / period) % 2 == 0 {
                    img.put_pixel(x0 + x, 480 + y, Luma([BLACK]));
                }
            }
        }
        text(&mut img, x0 + 60, 665, 3, BLACK, &format!("{period} px"));
    }
    let sample = "Texto miúdo: o rato roeu a roupa 0123456789";
    for (i, scale) in [1u32, 2, 3].iter().enumerate() {
        centered(&mut img, 740 + i as u32 * 50, *scale, BLACK, sample);
    }
    for i in 0..16u32 {
        rect(&mut img, 100 + i * 67, 930, 67, 150, (i * 17) as u8);
    }
    centered(&mut img, 1100, 3, BLACK, "16 tons: dá para separar todos?");
    for y in 0..200 {
        for x in 0..1072 {
            img.put_pixel(100 + x, 1180 + y, Luma([(x * 255 / 1071) as u8]));
        }
    }
    img
}

fn panels() -> GrayImage {
    let mut img = numbered(3, 1, "ORDEM E ZOOM POR QUADRO");
    // Ordem de mangá: direita para a esquerda, de cima para baixo.
    let quads = [(652, 430), (60, 430), (652, 990), (60, 990)];
    for (i, (x, y)) in quads.iter().enumerate() {
        frame(&mut img, *x, *y, 560, 530, 8, BLACK);
        text(&mut img, x + 210, y + 110, 18, BLACK, &(i + 1).to_string());
        text(&mut img, x + 70, y + 330, 3, BLACK, "toque duplo aqui");
        text(&mut img, x + 70, y + 380, 2, BLACK, "pequeno: lê com zoom?");
    }
    img
}

fn resolution() -> GrayImage {
    let mut img = numbered(4, 1, "RESOLUÇÃO DA TELA");
    // Listras de 1 px na largura inteira: em escala 1:1 ficam uniformes;
    // redimensionadas, aparecem faixas claras e escuras.
    for y in 590..630 {
        for x in (0..W).step_by(2) {
            img.put_pixel(x, y, Luma([BLACK]));
        }
    }
    for x in (0..=W).step_by(10) {
        let len = if x % 100 == 0 { 60 } else { 25 };
        rect(&mut img, x.min(W - 2), 730, 2, len, BLACK);
    }
    for x in (0..W - 100).step_by(200) {
        text(&mut img, x + 4, 800, 2, BLACK, &x.to_string());
    }
    for (i, line) in [
        "Imagem: 1272 x 1696 pixels",
        "",
        "Tire um print desta página:",
        "toque dois cantos opostos",
        "da tela ao mesmo tempo.",
        "",
        "O tamanho do PNG é a",
        "resolução real da tela.",
    ]
    .iter()
    .enumerate()
    {
        centered(&mut img, 900 + i as u32 * 70, 4, BLACK, line);
    }
    img
}

fn black_bleed() -> GrayImage {
    let mut img = blank();
    rect(&mut img, 0, 0, W, H, BLACK);
    centered(&mut img, 90, 20, WHITE, "5");
    centered(&mut img, 280, 5, WHITE, "CAPÍTULO 2");
    centered(&mut img, 345, 4, WHITE, "SANGRIA PRETA");
    centered(&mut img, 800, 4, WHITE, "O preto vai até as bordas?");
    centered(&mut img, 860, 4, WHITE, "Aparece alguma faixa branca?");
    frame(&mut img, 24, 24, W - 48, H - 48, 2, WHITE);
    centered(&mut img, H - 150, 4, WHITE, "<== PRÓXIMA PÁGINA");
    img
}

/// Limite por imagem que o kindling-mobi aplica a MOBI e AZW3.
pub const KINDLING_LIMIT: usize = 128 * 1024;

/// Retícula com granulação: pesa como um scan de mangá e passa de 128 KB,
/// o limite por imagem do kindling-mobi, de propósito.
fn dense() -> GrayImage {
    let mut img = numbered(6, 2, "PÁGINA PESADA");
    let mut seed = 0x2545_f491u32;
    for y in 450..1450 {
        for x in 80..W - 80 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let dot = if (x % 6 < 3) == (y % 6 < 3) { 70 } else { 200 };
            img.put_pixel(x, y, Luma([(dot + (seed % 50)) as u8]));
        }
    }
    rect(&mut img, 200, 860, 872, 180, WHITE);
    centered(&mut img, 900, 4, BLACK, "Retícula fina e nítida?");
    centered(
        &mut img,
        960,
        3,
        BLACK,
        "Ou borrada, com metade da resolução?",
    );
    img
}

fn blanks() -> GrayImage {
    let mut img = numbered(7, 2, "PÁGINAS EM BRANCO");
    for (i, line) in [
        "Depois da capa vêm as",
        "Páginas 1 a 8, em ordem.",
        "",
        "Alguma apareceu em branco,",
        "repetida ou fora de ordem?",
    ]
    .iter()
    .enumerate()
    {
        centered(&mut img, 700 + i as u32 * 70, 5, BLACK, line);
    }
    img
}

fn end() -> GrayImage {
    let mut img = blank();
    centered(&mut img, 90, 20, BLACK, "8");
    centered(&mut img, 280, 5, BLACK, "CAPÍTULO 2");
    centered(&mut img, 700, 30, BLACK, "FIM");
    centered(&mut img, 1100, 4, BLACK, "Volte: toque no lado direito ==>");
    img
}

/// Uma Página pronta, em JPEG.
pub struct Page {
    pub jpeg: Vec<u8>,
    /// Título do Capítulo que começa nesta Página.
    pub chapter: Option<&'static str>,
    /// Passa do limite de propósito, para testar o que o aparelho mostra.
    pub heavy: bool,
}

fn jpeg(img: &GrayImage) -> Vec<u8> {
    let mut out = Vec::new();
    img.write_with_encoder(JpegEncoder::new_with_quality(&mut out, 80))
        .expect("JPEG");
    out
}

/// Capa primeiro, depois as Páginas 1 a 8.
pub fn all() -> Vec<Page> {
    [
        (cover(), None),
        (margins(), Some("Capítulo 1: tela")),
        (sharpness(), None),
        (panels(), None),
        (resolution(), None),
        (black_bleed(), Some("Capítulo 2: fluxo")),
        (dense(), None),
        (blanks(), None),
        (end(), None),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (img, chapter))| Page {
        jpeg: jpeg(&img),
        chapter,
        heavy: i == 6,
    })
    .collect()
}
