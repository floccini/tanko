//! De uma imagem da Fonte ao JPEG de uma Página, conforme o Perfil.

use std::io::Cursor;

use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, Luma, Rgb,
    codecs::jpeg::JpegEncoder,
    imageops::{self, FilterType},
    metadata::Orientation,
};

use crate::{
    DoublePages, Error, ReadingDirection,
    adjust::{self, Adjustments, Histogram, Levels},
    profile::Profile,
};

const JPEG_QUALITY: u8 = 92;
const THUMBNAIL: (u32, u32) = (192, 256);
/// Tom abaixo do qual um pixel da borda conta como preto.
const BLACK: u8 = 64;

pub struct Page {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// O maior tamanho na mesma proporção que cabe na tela, ampliando se preciso.
pub fn fit((width, height): (u32, u32), (screen_w, screen_h): (u32, u32)) -> (u32, u32) {
    let scale = f64::min(
        f64::from(screen_w) / f64::from(width),
        f64::from(screen_h) / f64::from(height),
    );
    (
        ((f64::from(width) * scale).round() as u32).clamp(1, screen_w),
        ((f64::from(height) * scale).round() as u32).clamp(1, screen_h),
    )
}

/// Se o JPEG chega até o marcador de fim. Percorre os segmentos, porque uma
/// miniatura embutida tem o seu próprio marcador de fim.
fn jpeg_is_complete(data: &[u8]) -> bool {
    let mut at = 2; // depois do marcador de início
    while let Some(&[first, marker]) = data.get(at..at + 2) {
        match (first, marker) {
            (0xff, 0xd9) => return true,
            // Dado comprimido, preenchimento e marcadores sem tamanho.
            (0xff, 0x00 | 0x01 | 0xd0..=0xd8) => at += 2,
            (0xff, 0xff) => at += 1,
            (0xff, _) => match data.get(at + 2..at + 4) {
                Some(&[high, low]) => at += 2 + usize::from(u16::from_be_bytes([high, low])),
                _ => return false,
            },
            _ => at += 1,
        }
    }
    false
}

struct Decoded {
    image: DynamicImage,
    format: Option<ImageFormat>,
    orientation: Orientation,
}

/// A imagem é sempre decodificada inteira, para que um arquivo corrompido não
/// vire um Livro quebrado.
fn decode(data: &[u8]) -> Option<Decoded> {
    let reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let format = reader.format();
    // O decodificador completa em silêncio um JPEG cortado no meio.
    if format == Some(ImageFormat::Jpeg) && !jpeg_is_complete(data) {
        return None;
    }
    let mut decoder = reader.into_decoder().ok()?;
    let orientation = decoder.orientation().ok()?;
    let image = DynamicImage::from_decoder(decoder).ok()?;
    Some(Decoded {
        image,
        format,
        orientation,
    })
}

/// A imagem como um Perfil com tela a usa, antes dos ajustes.
fn prepare(mut image: DynamicImage, orientation: Orientation, color: bool) -> DynamicImage {
    // O JPEG novo não leva o EXIF, então a rotação é aplicada aqui.
    image.apply_orientation(orientation);
    let image = flatten(image);
    if color {
        image
    } else {
        image.into_luma8().into()
    }
}

fn crop(image: &DynamicImage, page_numbers: bool) -> DynamicImage {
    let area = adjust::content(&image.to_luma8(), page_numbers);
    image.crop_imm(area.x, area.y, area.width, area.height)
}

/// Soma ao histograma do Livro os tons do que a imagem mostrará. Uma imagem que
/// não abre é ignorada aqui: quem a recusa é [`render`].
pub fn measure(data: &[u8], profile: &Profile, adjustments: &Adjustments, tones: &mut Histogram) {
    let Some(decoded) = decode(data) else { return };
    let mut image = prepare(decoded.image, decoded.orientation, profile.color);
    if adjustments.crop_margins {
        image = crop(&image, adjustments.crop_page_numbers);
    }
    tones.add(&image.into_luma8());
}

/// As Páginas de uma imagem da Fonte, na ordem de leitura. A imagem é sempre
/// decodificada inteira, para que um arquivo corrompido não vire um Livro
/// quebrado.
/// Para que as Páginas de uma imagem serão usadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    /// Na leitura, com este tratamento das Páginas duplas.
    Pages(DoublePages),
    /// Uma só, de Capa: da Página dupla, a metade da frente. Em um livro em
    /// paisagem, `whole`, a imagem não é Página dupla e fica inteira.
    Cover { whole: bool },
    /// A Capa que não vem da Fonte: só é redimensionada.
    External,
}

pub fn render(
    name: &str,
    data: Vec<u8>,
    profile: &Profile,
    adjustments: &Adjustments,
    levels: Option<&Levels>,
    direction: ReadingDirection,
    shows: Shows,
) -> Result<Vec<Page>, Error> {
    let corrupt = || Error::corrupt(name);
    let Decoded {
        image,
        format,
        orientation,
    } = decode(&data).ok_or_else(corrupt)?;

    let Some(screen) = profile.screen else {
        if shows == (Shows::Cover { whole: false }) {
            let mut upright = image.clone();
            upright.apply_orientation(orientation);
            if upright.width() > upright.height() {
                let half = flatten(front(upright, direction));
                return Ok(vec![Page {
                    width: half.width(),
                    height: half.height(),
                    jpeg: encode(&half).ok_or_else(corrupt)?,
                }]);
            }
        }
        // "Original": JPEG entra intacto; os outros tipos só mudam de tipo.
        let (width, height) = (image.width(), image.height());
        let jpeg = if format == Some(ImageFormat::Jpeg) {
            data
        } else {
            encode(&flatten(image)).ok_or_else(corrupt)?
        };
        return Ok(vec![Page {
            jpeg,
            width,
            height,
        }]);
    };

    let mut image = prepare(image, orientation, profile.color);
    if shows == Shows::External {
        let (width, height) = fit((image.width(), image.height()), screen);
        let resized = image.resize_exact(width, height, FilterType::Lanczos3);
        return Ok(vec![Page {
            jpeg: encode(&resized).ok_or_else(corrupt)?,
            width,
            height,
        }]);
    }
    if let Some(levels) = levels {
        levels.apply(&mut image);
    }
    let views = match shows {
        Shows::Pages(double_pages) => views(image, direction, double_pages),
        Shows::Cover { whole: false } => vec![front(image, direction)],
        Shows::Cover { whole: true } | Shows::External => vec![image],
    };
    views
        .into_iter()
        .map(|mut view| {
            // A sobra da tela combina com a borda que a Página tinha antes do
            // corte.
            let black = has_black_border(&view);
            if adjustments.crop_margins {
                view = crop(&view, adjustments.crop_page_numbers);
            }
            // A Capa em paisagem não ganha sobra: a biblioteca mostra o que há.
            let page = if shows == (Shows::Cover { whole: true }) && view.width() > view.height() {
                let (width, height) = fit((view.width(), view.height()), screen);
                view.resize_exact(width, height, FilterType::Lanczos3)
            } else {
                on_screen(&view, screen, black)
            };
            Ok(Page {
                jpeg: encode(&page).ok_or_else(corrupt)?,
                width: page.width(),
                height: page.height(),
            })
        })
        .collect()
}

/// Se a imagem, já com a rotação do EXIF, é mais larga que alta. Só lê o
/// cabeçalho; o que não abrir não conta como paisagem.
pub fn is_landscape(data: &[u8]) -> bool {
    let read = || {
        let reader = ImageReader::new(Cursor::new(data))
            .with_guessed_format()
            .ok()?;
        let mut decoder = reader.into_decoder().ok()?;
        let (width, height) = decoder.dimensions();
        let sideways = matches!(
            decoder.orientation().ok()?,
            Orientation::Rotate90
                | Orientation::Rotate270
                | Orientation::Rotate90FlipH
                | Orientation::Rotate270FlipH
        );
        Some(if sideways {
            height > width
        } else {
            width > height
        })
    };
    read().unwrap_or(false)
}

/// A frente de uma imagem. A Página dupla é a sobrecapa aberta: a frente fica
/// à esquerda da lombada no mangá e à direita na HQ ocidental.
fn front(image: DynamicImage, direction: ReadingDirection) -> DynamicImage {
    let (width, height) = (image.width(), image.height());
    if width <= height {
        return image;
    }
    let middle = width / 2;
    match direction {
        ReadingDirection::RightToLeft => image.crop_imm(0, 0, middle, height),
        ReadingDirection::LeftToRight => image.crop_imm(middle, 0, width - middle, height),
    }
}

/// A miniatura de uma imagem como ela ficaria de Capa. Sem `direction`, a
/// imagem não vem da Fonte e aparece inteira.
pub fn thumbnail(
    name: &str,
    data: &[u8],
    direction: Option<ReadingDirection>,
) -> Result<Vec<u8>, Error> {
    let corrupt = || Error::corrupt(name);
    let Decoded {
        mut image,
        orientation,
        ..
    } = decode(data).ok_or_else(corrupt)?;
    image.apply_orientation(orientation);
    let image = match direction {
        Some(direction) => front(image, direction),
        None => image,
    };
    let image = image.thumbnail(THUMBNAIL.0, THUMBNAIL.1);
    encode(&flatten(image)).ok_or_else(corrupt)
}

/// O que cada Página mostra da imagem. Só a Página dupla, mais larga que alta,
/// rende mais de uma ou é girada.
fn views(
    image: DynamicImage,
    direction: ReadingDirection,
    double_pages: DoublePages,
) -> Vec<DynamicImage> {
    let (width, height) = (image.width(), image.height());
    if width <= height {
        return vec![image];
    }
    // No sentido anti-horário: vira-se o aparelho para a direita para ler.
    if double_pages == DoublePages::Rotate {
        return vec![image.rotate270()];
    }
    let middle = width / 2;
    let left = image.crop_imm(0, 0, middle, height);
    let right = image.crop_imm(middle, 0, width - middle, height);
    let mut views = match direction {
        ReadingDirection::RightToLeft => vec![right, left],
        ReadingDirection::LeftToRight => vec![left, right],
    };
    if double_pages == DoublePages::SplitAndRotate {
        views.push(image.rotate270());
    }
    views
}

/// Reduz a cinza ou RGB de 8 bits. JPEG não tem transparência: o que era
/// transparente fica branco.
fn flatten(image: DynamicImage) -> DynamicImage {
    if image.color().has_alpha() {
        let gray = !image.color().has_color();
        let mut rgba = image.into_rgba8();
        for pixel in rgba.pixels_mut() {
            let alpha = u16::from(pixel[3]);
            for channel in 0..3 {
                pixel[channel] =
                    ((u16::from(pixel[channel]) * alpha + 255 * (255 - alpha)) / 255) as u8;
            }
        }
        let image = DynamicImage::ImageRgba8(rgba);
        if gray {
            image.into_luma8().into()
        } else {
            image.into_rgb8().into()
        }
    } else if image.color().has_color() {
        image.into_rgb8().into()
    } else {
        image.into_luma8().into()
    }
}

/// A imagem ajustada e centralizada em uma Página do tamanho da tela.
fn on_screen(image: &DynamicImage, screen: (u32, u32), black: bool) -> DynamicImage {
    let (width, height) = fit((image.width(), image.height()), screen);
    let resized = image.resize_exact(width, height, FilterType::Lanczos3);
    if (width, height) == screen {
        return resized;
    }
    let left = i64::from((screen.0 - width) / 2);
    let top = i64::from((screen.1 - height) / 2);
    let shade = if black { 0 } else { 255 };
    match resized {
        DynamicImage::ImageLuma8(gray) => {
            let mut page = image::GrayImage::from_pixel(screen.0, screen.1, Luma([shade]));
            imageops::replace(&mut page, &gray, left, top);
            page.into()
        }
        other => {
            let mut page = image::RgbImage::from_pixel(screen.0, screen.1, Rgb([shade; 3]));
            imageops::replace(&mut page, &other.into_rgb8(), left, top);
            page.into()
        }
    }
}

/// Se a maior parte do contorno da imagem é preta.
fn has_black_border(image: &DynamicImage) -> bool {
    let gray = image.to_luma8();
    let (width, height) = gray.dimensions();
    let horizontal = (0..width).flat_map(|x| [(x, 0), (x, height - 1)]);
    let vertical = (0..height).flat_map(|y| [(0, y), (width - 1, y)]);
    let (mut dark, mut total) = (0u64, 0u64);
    for (x, y) in horizontal.chain(vertical) {
        dark += u64::from(gray.get_pixel(x, y)[0] < BLACK);
        total += 1;
    }
    dark * 2 > total
}

fn encode(image: &DynamicImage) -> Option<Vec<u8>> {
    let mut jpeg = Vec::new();
    image
        .write_with_encoder(JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY))
        .ok()?;
    Some(jpeg)
}
