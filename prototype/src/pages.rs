//! Páginas de teste, desenhadas do zero. Cada uma responde a um item do roteiro.

use font8x8::UnicodeFonts;
use image::{GrayImage, Luma, codecs::jpeg::JpegEncoder};

/// Tela de um aparelho, em pixels.
#[derive(Clone, Copy)]
pub struct Screen {
    pub w: u32,
    pub h: u32,
}

const BLACK: u8 = 0;
const WHITE: u8 = 255;

/// Uma Página em desenho. O layout é descrito para 1272 pixels de largura e
/// reduzido pela mesma proporção nas outras telas. O que testa pixels (listras,
/// molduras, granulação) é desenhado direto na imagem, sem redimensionar.
struct Sheet {
    img: GrayImage,
    w: u32,
    h: u32,
}

impl Sheet {
    fn new(screen: Screen) -> Self {
        Sheet {
            img: GrayImage::from_pixel(screen.w, screen.h, Luma([WHITE])),
            w: screen.w,
            h: screen.h,
        }
    }

    /// Uma medida do layout, em pixels desta tela.
    fn at(&self, v: u32) -> u32 {
        (v * self.w + 636) / 1272
    }

    /// Retângulo em pixels desta tela.
    fn rect(&mut self, x: u32, y: u32, w: u32, h: u32, c: u8) {
        for yy in y..(y + h).min(self.h) {
            for xx in x..(x + w).min(self.w) {
                self.img.put_pixel(xx, yy, Luma([c]));
            }
        }
    }

    fn frame(&mut self, x: u32, y: u32, w: u32, h: u32, t: u32, c: u8) {
        self.rect(x, y, w, t, c);
        self.rect(x, y + h - t, w, t, c);
        self.rect(x, y, t, h, c);
        self.rect(x + w - t, y, t, h, c);
    }

    /// Texto em fonte de 8x8 ampliada, com posição em pixels desta tela e
    /// tamanho do layout.
    fn text(&mut self, x: u32, y: u32, size: u32, c: u8, s: &str) {
        let scale = self.at(size).max(1);
        for (i, ch) in s.chars().enumerate() {
            let glyph = font8x8::BASIC_FONTS
                .get(ch)
                .or_else(|| font8x8::LATIN_FONTS.get(ch))
                .unwrap_or_else(|| panic!("sem glifo para {ch:?}"));
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..8 {
                    if bits & (1 << col) != 0 {
                        let px = x + (i as u32 * 8 + col) * scale;
                        self.rect(px, y + row as u32 * scale, scale, scale, c);
                    }
                }
            }
        }
    }

    /// Texto centrado na largura; `y` e `size` são do layout.
    fn centered(&mut self, y: u32, size: u32, c: u8, s: &str) {
        let width = s.chars().count() as u32 * 8 * self.at(size).max(1);
        self.text((self.w - width) / 2, self.at(y), size, c, s);
    }

    /// Rodapé, medido a partir da borda de baixo.
    fn footer(&mut self, c: u8, s: &str) {
        let y = self.h - self.at(150);
        let width = s.chars().count() as u32 * 8 * self.at(4);
        self.text((self.w - width) / 2, y, 4, c, s);
    }
}

/// Moldura comum: número grande da Página, Capítulo e para onde avançar.
fn numbered(screen: Screen, n: u32, chapter: u32, title: &str) -> Sheet {
    let mut page = Sheet::new(screen);
    // Nunca acima de 90 px: a moldura de 80 px da Página 1 cortaria o número.
    let number = n.to_string();
    let width = number.len() as u32 * 8 * page.at(20);
    let y = page.at(90).max(90);
    page.text((page.w - width) / 2, y, 20, BLACK, &number);
    page.centered(280, 5, BLACK, &format!("CAPÍTULO {chapter}"));
    page.centered(345, 4, BLACK, title);
    page.footer(BLACK, "<== PRÓXIMA PÁGINA");
    page
}

fn cover(screen: Screen) -> GrayImage {
    let mut page = Sheet::new(screen);
    let (w, h, top) = (page.w, page.h, page.at(520));
    page.rect(0, 0, w, top, BLACK);
    page.centered(130, 22, WHITE, "TANKO");
    page.centered(370, 6, WHITE, "MANGÁ DE TESTE");
    // Sol e raios: forma grande, fácil de reconhecer na miniatura.
    let (cx, cy) = (w as f32 / 2.0, page.at(1080) as f32);
    let (sun, rays) = (page.at(300) as f32, page.at(360) as f32);
    for y in top..h {
        for x in 0..w {
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            let d = dx.hypot(dy);
            let ray = (dy.atan2(dx) * 24.0 / std::f32::consts::TAU).rem_euclid(1.0) < 0.5;
            if d < sun {
                page.img.put_pixel(x, y, Luma([60]));
            } else if d > rays && ray {
                page.img.put_pixel(x, y, Luma([180]));
            }
        }
    }
    page.centered(1030, 14, WHITE, "CAPA");
    page.frame(0, 0, w, h, 16, BLACK);
    page.img
}

fn margins(screen: Screen) -> GrayImage {
    let mut page = numbered(screen, 1, 1, "MARGENS E CORTE");
    let (w, h) = (page.w, page.h);
    for inset in [0u32, 20, 40, 80] {
        page.frame(inset, inset, w - 2 * inset, h - 2 * inset, 3, BLACK);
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
        page.centered(620 + i as u32 * 60, 4, BLACK, line);
    }
    // Cantos cheios: se algum sumir, houve corte.
    for (x, y, label) in [
        (0, 0, "A"),
        (w - 70, 0, "B"),
        (0, h - 70, "C"),
        (w - 70, h - 70, "D"),
    ] {
        page.rect(x, y, 70, 70, BLACK);
        let inset = (70 - 8 * page.at(6)) / 2;
        page.text(x + inset, y + inset, 6, WHITE, label);
    }
    page.img
}

fn sharpness(screen: Screen) -> GrayImage {
    let mut page = numbered(screen, 2, 1, "NITIDEZ");
    for (i, period) in [1u32, 2, 3, 4].iter().enumerate() {
        let x0 = page.at(112 + i as u32 * 272);
        let top = page.at(480);
        for y in 0..page.at(120) {
            for x in 0..page.at(232) {
                if (x / period) % 2 == 0 {
                    page.img.put_pixel(x0 + x, top + y, Luma([BLACK]));
                }
            }
        }
        page.text(
            x0 + page.at(60),
            page.at(665),
            3,
            BLACK,
            &format!("{period} px"),
        );
    }
    let sample = "Texto miúdo: o rato roeu a roupa 0123456789";
    for (i, size) in [1u32, 2, 3].iter().enumerate() {
        page.centered(740 + i as u32 * 50, *size, BLACK, sample);
    }
    let (left, patch) = (page.at(100), page.at(67));
    for i in 0..16u32 {
        page.rect(
            left + i * patch,
            page.at(930),
            patch,
            page.at(150),
            (i * 17) as u8,
        );
    }
    page.centered(1100, 3, BLACK, "16 tons: dá para separar todos?");
    let (top, width) = (page.at(1180), page.at(1072));
    for y in 0..page.at(200) {
        for x in 0..width {
            let tone = (x * 255 / (width - 1)) as u8;
            page.img.put_pixel(left + x, top + y, Luma([tone]));
        }
    }
    page.img
}

fn panels(screen: Screen) -> GrayImage {
    let mut page = numbered(screen, 3, 1, "ORDEM E ZOOM POR QUADRO");
    // Ordem de mangá: direita para a esquerda, de cima para baixo.
    let quads = [(652, 430), (60, 430), (652, 990), (60, 990)];
    for (i, &(x, y)) in quads.iter().enumerate() {
        let (w, h) = (page.at(560), page.at(530));
        page.frame(page.at(x), page.at(y), w, h, 8, BLACK);
        let number = (i + 1).to_string();
        page.text(page.at(x + 210), page.at(y + 110), 18, BLACK, &number);
        let left = page.at(x + 70);
        page.text(left, page.at(y + 330), 3, BLACK, "toque duplo aqui");
        page.text(left, page.at(y + 380), 2, BLACK, "pequeno: lê com zoom?");
    }
    page.img
}

fn resolution(screen: Screen) -> GrayImage {
    let mut page = numbered(screen, 4, 1, "RESOLUÇÃO DA TELA");
    let w = page.w;
    // Listras de 1 px na largura inteira: em escala 1:1 ficam uniformes;
    // redimensionadas, aparecem faixas claras e escuras.
    for y in page.at(590)..page.at(630) {
        for x in (0..w).step_by(2) {
            page.img.put_pixel(x, y, Luma([BLACK]));
        }
    }
    for x in (0..=w).step_by(10) {
        let len = if x % 100 == 0 { 60 } else { 25 };
        page.rect(x.min(w - 2), page.at(730), 2, len, BLACK);
    }
    for x in (0..w - 100).step_by(200) {
        page.text(x + 4, page.at(800), 2, BLACK, &x.to_string());
    }
    let size = format!("Imagem: {} x {} pixels", screen.w, screen.h);
    for (i, line) in [
        size.as_str(),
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
        page.centered(900 + i as u32 * 70, 4, BLACK, line);
    }
    page.img
}

fn black_bleed(screen: Screen) -> GrayImage {
    let mut page = Sheet::new(screen);
    let (w, h) = (page.w, page.h);
    page.rect(0, 0, w, h, BLACK);
    page.centered(90, 20, WHITE, "5");
    page.centered(280, 5, WHITE, "CAPÍTULO 2");
    page.centered(345, 4, WHITE, "SANGRIA PRETA");
    page.centered(800, 4, WHITE, "O preto vai até as bordas?");
    page.centered(860, 4, WHITE, "Aparece alguma faixa branca?");
    page.frame(24, 24, w - 48, h - 48, 2, WHITE);
    page.footer(WHITE, "<== PRÓXIMA PÁGINA");
    page.img
}

/// Limite por imagem que o kindling-mobi aplica a MOBI e AZW3.
pub const KINDLING_LIMIT: usize = 128 * 1024;

/// Retícula com granulação: pesa como um scan de mangá e passa de 128 KB,
/// o limite por imagem do kindling-mobi, de propósito.
fn dense(screen: Screen) -> GrayImage {
    let mut page = numbered(screen, 6, 2, "PÁGINA PESADA");
    let mut seed = 0x2545_f491u32;
    for y in page.at(450)..page.at(1450) {
        for x in page.at(80)..page.w - page.at(80) {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let dot = if (x % 6 < 3) == (y % 6 < 3) { 70 } else { 200 };
            page.img.put_pixel(x, y, Luma([(dot + (seed % 50)) as u8]));
        }
    }
    // A caixa precisa conter a linha mais longa também nas telas menores.
    let warning = "Ou borrada, com metade da resolução?";
    let width = page
        .at(872)
        .max(warning.chars().count() as u32 * 8 * page.at(3) + 16);
    let (x, y) = ((page.w - width) / 2, page.at(860));
    page.rect(x, y, width, page.at(180), WHITE);
    page.centered(900, 4, BLACK, "Retícula fina e nítida?");
    page.centered(960, 3, BLACK, warning);
    page.img
}

fn blanks(screen: Screen) -> GrayImage {
    let mut page = numbered(screen, 7, 2, "PÁGINAS EM BRANCO");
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
        page.centered(700 + i as u32 * 70, 5, BLACK, line);
    }
    page.img
}

fn end(screen: Screen) -> GrayImage {
    let mut page = Sheet::new(screen);
    page.centered(90, 20, BLACK, "8");
    page.centered(280, 5, BLACK, "CAPÍTULO 2");
    page.centered(700, 30, BLACK, "FIM");
    page.centered(1100, 4, BLACK, "Volte: toque no lado direito ==>");
    page.img
}

/// Uma Página pronta, em JPEG.
pub struct Page {
    pub jpeg: Vec<u8>,
    /// Título do Capítulo que começa nesta Página.
    pub chapter: Option<&'static str>,
    /// Passa do limite de propósito, para testar o que o aparelho mostra.
    pub heavy: bool,
}

/// JPEG em qualidade 80. Fora a Página pesada, baixa a qualidade até caber no
/// limite, mantendo a resolução.
fn jpeg(img: &GrayImage, heavy: bool) -> Vec<u8> {
    let mut quality = 80;
    loop {
        let mut out = Vec::new();
        img.write_with_encoder(JpegEncoder::new_with_quality(&mut out, quality))
            .expect("JPEG");
        if heavy || out.len() <= KINDLING_LIMIT || quality <= 40 {
            return out;
        }
        quality -= 5;
    }
}

/// Capa primeiro, depois as Páginas 1 a 8.
pub fn all(screen: Screen) -> Vec<Page> {
    [
        (cover(screen), None),
        (margins(screen), Some("Capítulo 1: tela")),
        (sharpness(screen), None),
        (panels(screen), None),
        (resolution(screen), None),
        (black_bleed(screen), Some("Capítulo 2: fluxo")),
        (dense(screen), None),
        (blanks(screen), None),
        (end(screen), None),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (img, chapter))| {
        let heavy = i == 6;
        Page {
            jpeg: jpeg(&img, heavy),
            chapter,
            heavy,
        }
    })
    .collect()
}
