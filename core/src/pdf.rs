//! Leitura de PDF escaneado: cada página é uma imagem, que sai como está
//! guardada, sem renderizar a página. O JPEG é entregue byte a byte; o que o
//! PDF guarda de outro jeito vira PNG, sem perda.

use std::{
    collections::{HashMap, HashSet},
    io::{self, Read},
};

use hayro_syntax::{
    DecryptionError, Filter, LoadPdfError, Pdf,
    content::{TypedIter, ops::TypedInstruction},
    object::{
        Array, Dict, MaybeRef, Name, Object, ObjectIdentifier, Stream, String as Text,
        stream::ImageDecodeParams,
    },
    page::{Page, Resources, Rotation},
};
use image::{
    DynamicImage, GrayImage, RgbImage,
    codecs::png::{CompressionType, FilterType, PngEncoder},
    metadata::Orientation,
};

use crate::Error;

/// Teto de pontos por imagem, contra arquivos feitos para esgotar a memória.
const MAX_PIXELS: u64 = 100_000_000;
/// Quanto da página a imagem precisa cobrir para esconder o que veio antes.
const COVERS: f64 = 0.95;
const MAX_FORM_DEPTH: usize = 8;
const MAX_OUTLINE_ITEMS: usize = 10_000;
const MAX_LEVELS: usize = 16;

pub(crate) struct PdfSource {
    pdf: Pdf,
    images: Vec<Picture>,
    /// A página onde cada marcador começa e o nome dele, em ordem de página.
    chapters: Vec<(usize, String)>,
}

/// Como tirar do PDF a imagem de uma página.
struct Picture {
    id: ObjectIdentifier,
    width: u32,
    height: u32,
    bits: u8,
    color: Color,
    /// O `Decode` do PDF: a faixa de cada componente.
    decode: Vec<f32>,
    mask: Option<ObjectIdentifier>,
    orientation: Orientation,
    /// Se os bytes guardados já são o JPEG a entregar.
    jpeg: bool,
}

enum Color {
    Gray,
    Rgb,
    Cmyk,
    Indexed {
        base: Box<Color>,
        table: Vec<u8>,
    },
    /// Só o JPEG 2000 pode não dizer: vale o que estiver na imagem.
    FromImage,
}

impl Color {
    fn components(&self) -> Option<u8> {
        match self {
            Color::Gray | Color::Indexed { .. } => Some(1),
            Color::Rgb => Some(3),
            Color::Cmyk => Some(4),
            Color::FromImage => None,
        }
    }
}

impl PdfSource {
    pub(crate) fn open(data: Vec<u8>) -> Result<Self, Error> {
        // Mesmo o que abre sem senha (só com restrições) é recusado: o app não
        // remove proteção.
        if is_encrypted(&data) {
            return Err(Error::PasswordProtected);
        }
        let pdf = Pdf::new(data).map_err(|error| match error {
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) => {
                Error::PasswordProtected
            }
            error => Error::unreadable(error),
        })?;
        let pages = pdf.pages();
        let declared = catalog(&pdf)
            .and_then(|root| root.get::<Dict<'_>>(b"Pages"))
            .and_then(|tree| tree.get::<usize>(b"Count"));
        // Uma página que se perdeu não pode sumir do Livro em silêncio.
        if declared.is_some_and(|count| count > pages.len()) {
            return Err(Error::unreadable("faltam páginas no PDF"));
        }
        let mut images = Vec::with_capacity(pages.len());
        for (index, page) in pages.iter().enumerate() {
            images.push(picture(&pdf, page, index)?);
        }
        let chapters = outline(&pdf);
        Ok(Self {
            pdf,
            images,
            chapters,
        })
    }

    pub(crate) fn len(&self) -> usize {
        self.images.len()
    }

    /// O marcador em que está a página `page`.
    pub(crate) fn chapter(&self, page: usize) -> Option<String> {
        let after = self.chapters.partition_point(|(start, _)| *start <= page);
        Some(self.chapters[..after].last()?.1.clone())
    }

    /// Título e autor gravados no arquivo; vazios quando não há.
    pub(crate) fn info(&self) -> (String, String) {
        let metadata = self.pdf.metadata();
        let text =
            |field: &Option<Box<[u8]>>| field.as_deref().map(decode_text).unwrap_or_default();
        (text(&metadata.title), text(&metadata.author))
    }

    /// Os bytes da imagem da página `page`, ou `None` se ela está com defeito.
    pub(crate) fn read(&self, page: usize) -> Option<Vec<u8>> {
        let picture = self.images.get(page)?;
        let stream = self.pdf.xref().get::<Stream<'_>>(picture.id)?;
        if picture.jpeg {
            return Some(stream.raw_data().into_owned());
        }
        let mut image = pixels(&stream, picture)?;
        if let Some(mask) = picture.mask {
            self.blend(&mut image, mask);
        }
        image.apply_orientation(picture.orientation);
        let mut png = Vec::new();
        let encoder =
            PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive);
        image.write_with_encoder(encoder).ok()?;
        Some(png)
    }

    /// Aplica a transparência sobre o branco. Uma máscara que não se lê ou de
    /// outro tamanho é deixada de lado.
    fn blend(&self, image: &mut DynamicImage, id: ObjectIdentifier) {
        let Some(mask) = self.pdf.xref().get::<Stream<'_>>(id).and_then(|stream| {
            let dict = stream.dict();
            let picture = Picture {
                id,
                width: dict.get(b"Width")?,
                height: dict.get(b"Height")?,
                bits: dict.get(b"BitsPerComponent").unwrap_or(8),
                color: Color::Gray,
                decode: numbers(dict, b"Decode"),
                mask: None,
                orientation: Orientation::NoTransforms,
                jpeg: false,
            };
            Some(pixels(&stream, &picture)?.into_luma8())
        }) else {
            return;
        };
        if mask.dimensions() != (image.width(), image.height()) {
            return;
        }
        let over = |value: &mut u8, alpha: u8| {
            let (value_, alpha) = (u32::from(*value), u32::from(alpha));
            *value = ((value_ * alpha + 255 * (255 - alpha)) / 255) as u8;
        };
        match image {
            DynamicImage::ImageLuma8(gray) => {
                for (value, alpha) in gray.iter_mut().zip(mask.iter()) {
                    over(value, *alpha);
                }
            }
            DynamicImage::ImageRgb8(rgb) => {
                for (pixel, alpha) in rgb.pixels_mut().zip(mask.iter()) {
                    for value in &mut pixel.0 {
                        over(value, *alpha);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Se o PDF aponta para um dicionário de cifra. A chave fica no trailer, que
/// nunca é cifrado nem comprimido.
fn is_encrypted(data: &[u8]) -> bool {
    const KEY: &[u8] = b"/Encrypt";
    data.windows(KEY.len())
        .enumerate()
        .filter(|(_, window)| *window == KEY)
        .any(|(at, _)| {
            let rest = data[at + KEY.len()..].trim_ascii_start();
            // Uma referência ou o próprio dicionário; "/EncryptMetadata" não.
            rest.starts_with(b"<<")
                || (rest.first().is_some_and(u8::is_ascii_digit)
                    && data
                        .get(at + KEY.len())
                        .is_some_and(u8::is_ascii_whitespace))
        })
}

fn catalog(pdf: &Pdf) -> Option<Dict<'_>> {
    pdf.xref().get::<Dict<'_>>(pdf.xref().root_id())
}

/// Decodifica a imagem em cinza ou RGB de 8 bits.
fn pixels(stream: &Stream<'_>, picture: &Picture) -> Option<DynamicImage> {
    let (width, height) = (picture.width, picture.height);
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }
    // Uma linha de 16 bits com 4 componentes é o maior que os dados podem ser.
    let limit = (u64::from(width) * 8 + 1) * u64::from(height);
    if stream.filters().first() == Some(&Filter::FlateDecode) {
        let data = stream.raw_data();
        let mut inflated = flate2::read::ZlibDecoder::new(&*data).take(limit + 1);
        // Um erro aqui fica para o decodificador, que é mais tolerante.
        if io::copy(&mut inflated, &mut io::sink()).is_ok_and(|size| size > limit) {
            return None;
        }
    }
    let params = ImageDecodeParams {
        is_indexed: matches!(picture.color, Color::Indexed { .. }),
        bpc: Some(picture.bits),
        num_components: picture.color.components(),
        target_dimension: None,
        width,
        height,
    };
    let result = stream.decoded_image(&params).ok()?;
    let data = result.data;
    let (mut width, mut height, mut bits) = (width, height, picture.bits);
    let mut alpha = None;
    let mut found = None;
    if let Some(info) = result.image_data {
        (width, height, bits) = (info.width, info.height, info.bits_per_component);
        alpha = info.alpha;
        found = info.color_space;
    }
    let color = match (&picture.color, found) {
        (Color::FromImage, Some(space)) => match space {
            hayro_syntax::object::stream::ImageColorSpace::Gray => &Color::Gray,
            hayro_syntax::object::stream::ImageColorSpace::Rgb => &Color::Rgb,
            hayro_syntax::object::stream::ImageColorSpace::Cmyk => &Color::Cmyk,
            _ => return None,
        },
        (Color::FromImage, None) => return None,
        (color, _) => color,
    };
    if !matches!(bits, 1 | 2 | 4 | 8 | 16) || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }

    let components = usize::from(color.components()?);
    let (width_, height_) = (width as usize, height as usize);
    let stride = (width_ * components * usize::from(bits)).div_ceil(8);
    if data.len() < stride * height_ {
        return None;
    }
    let max = ((1u32 << bits) - 1) as f32;
    let indexed = matches!(color, Color::Indexed { .. });
    // De amostra a valor, pela faixa do `Decode`.
    let range = |component: usize| {
        let at = |i: usize| picture.decode.get(component * 2 + i).copied();
        let top = if indexed { max } else { 1.0 };
        (at(0).unwrap_or(0.0), at(1).unwrap_or(top))
    };
    let mut samples = Vec::with_capacity(width_ * height_ * components);
    for row in data.chunks(stride).take(height_) {
        for i in 0..width_ * components {
            let bit = i * usize::from(bits);
            let raw = match bits {
                16 => u32::from(u16::from_be_bytes([row[bit / 8], row[bit / 8 + 1]])),
                8 => u32::from(row[bit / 8]),
                _ => {
                    let shift = 8 - usize::from(bits) - bit % 8;
                    u32::from(row[bit / 8] >> shift) & ((1 << bits) - 1)
                }
            };
            let (low, high) = range(i % components);
            let value = low + raw as f32 * (high - low) / max;
            let value = if indexed { value } else { value * 255.0 };
            samples.push(value.round().clamp(0.0, 255.0) as u8);
        }
    }

    let (color, mut samples) = match color {
        Color::Indexed { base, table } => {
            let size = usize::from(base.components()?);
            let mut expanded = Vec::with_capacity(samples.len() * size);
            for index in samples {
                let start = usize::from(index) * size;
                expanded.extend_from_slice(table.get(start..start + size)?);
            }
            (&**base, expanded)
        }
        color => (color, samples),
    };
    if matches!(color, Color::Cmyk) {
        samples = samples
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[c, m, y, k]| {
                [c, m, y].map(|ink| (u32::from(255 - ink) * u32::from(255 - k) / 255) as u8)
            })
            .collect();
    }
    if let Some(alpha) = alpha {
        let size = samples.len() / alpha.len().max(1);
        for (pixel, alpha) in samples.chunks_mut(size.max(1)).zip(alpha) {
            for value in pixel {
                let (v, a) = (u32::from(*value), u32::from(alpha));
                *value = ((v * a + 255 * (255 - a)) / 255) as u8;
            }
        }
    }
    match color {
        Color::Gray => GrayImage::from_raw(width, height, samples).map(Into::into),
        _ => RgbImage::from_raw(width, height, samples).map(Into::into),
    }
}

/// Uma transformação do PDF, `[a b c d e f]`.
type Matrix = [f64; 6];

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Primeiro `m`, depois `then`.
fn combine(m: Matrix, then: Matrix) -> Matrix {
    let [a, b, c, d, e, f] = m;
    let [g, h, i, j, k, l] = then;
    [
        a * g + b * i,
        a * h + b * j,
        c * g + d * i,
        c * h + d * j,
        e * g + f * i + k,
        e * h + f * j + l,
    ]
}

/// O que uma página desenha.
#[derive(Default)]
struct Drawing {
    /// Cada imagem desenhada e onde.
    images: Vec<(ObjectIdentifier, Matrix)>,
    /// Texto visível ou traços antes da primeira imagem.
    under: bool,
    /// Algo que impede a página de ser só uma imagem.
    other: bool,
}

impl Drawing {
    fn mark(&mut self) {
        if self.images.is_empty() {
            self.under = true;
        } else {
            self.other = true;
        }
    }

    fn run(
        &mut self,
        mut operations: TypedIter<'_>,
        resources: &Resources<'_>,
        mut ctm: Matrix,
        mut invisible: bool,
        depth: usize,
    ) {
        let mut saved = Vec::new();
        while let Some(operation) = operations.next() {
            // Sobra trabalho: a página já não serve.
            if self.other || self.images.len() > 1 {
                return;
            }
            match operation {
                TypedInstruction::SaveState(_) => saved.push((ctm, invisible)),
                TypedInstruction::RestoreState(_) => {
                    if let Some(state) = saved.pop() {
                        (ctm, invisible) = state;
                    }
                }
                TypedInstruction::Transform(t) => {
                    let m = [t.0, t.1, t.2, t.3, t.4, t.5].map(|n| n.as_f64());
                    ctm = combine(m, ctm);
                }
                // Os modos 3 e 7 não pintam: é o texto do OCR.
                TypedInstruction::TextRenderingMode(mode) => {
                    invisible = matches!(mode.0.as_i64(), 3 | 7);
                }
                TypedInstruction::ShowText(_)
                | TypedInstruction::ShowTexts(_)
                | TypedInstruction::NextLineAndShowText(_)
                | TypedInstruction::ShowTextWithParameters(_) => {
                    if !invisible {
                        self.mark();
                    }
                }
                TypedInstruction::StrokePath(_)
                | TypedInstruction::CloseAndStrokePath(_)
                | TypedInstruction::FillPathNonZero(_)
                | TypedInstruction::FillPathNonZeroCompatibility(_)
                | TypedInstruction::FillPathEvenOdd(_)
                | TypedInstruction::FillAndStrokeNonZero(_)
                | TypedInstruction::FillAndStrokeEvenOdd(_)
                | TypedInstruction::CloseFillAndStrokeNonZero(_)
                | TypedInstruction::CloseFillAndStrokeEvenOdd(_)
                | TypedInstruction::Shading(_) => self.mark(),
                TypedInstruction::InlineImage(_) => self.other = true,
                TypedInstruction::XObject(x) => {
                    self.object(resources, x.0, ctm, invisible, depth);
                }
                _ => {}
            }
        }
    }

    fn object(
        &mut self,
        resources: &Resources<'_>,
        name: &Name<'_>,
        ctm: Matrix,
        invisible: bool,
        depth: usize,
    ) {
        let Some(stream) = resources.get_x_object(name) else {
            self.other = true;
            return;
        };
        let dict = stream.dict();
        match dict.get::<Name<'_>>(b"Subtype").as_deref() {
            Some(b"Image") => self.images.push((stream.obj_id(), ctm)),
            Some(b"Form") if depth < MAX_FORM_DEPTH => {
                let Ok(content) = stream.decoded() else {
                    self.other = true;
                    return;
                };
                let matrix = numbers(dict, b"Matrix");
                let matrix =
                    <Matrix>::try_from(matrix.iter().map(|&n| f64::from(n)).collect::<Vec<_>>())
                        .unwrap_or(IDENTITY);
                let own = dict.get::<Dict<'_>>(b"Resources").map(Resources::new);
                self.run(
                    TypedIter::new(&content),
                    own.as_ref().unwrap_or(resources),
                    combine(matrix, ctm),
                    invisible,
                    depth + 1,
                );
            }
            _ => self.other = true,
        }
    }
}

/// A imagem que é a página de número `index`, contado do zero.
fn picture(pdf: &Pdf, page: &Page<'_>, index: usize) -> Result<Picture, Error> {
    let number = (index + 1).to_string();
    let not_image = || Error::PageNotImage {
        page: number.clone(),
    };
    let unsupported = || Error::UnsupportedImage {
        name: format!("página {number}"),
    };

    let mut drawing = Drawing::default();
    drawing.run(
        page.typed_operations(),
        page.resources(),
        IDENTITY,
        false,
        0,
    );
    let &[(id, ctm)] = drawing.images.as_slice() else {
        return Err(not_image());
    };
    if drawing.other || (drawing.under && coverage(page, ctm) < COVERS) {
        return Err(not_image());
    }

    let stream = pdf.xref().get::<Stream<'_>>(id).ok_or_else(not_image)?;
    let dict = stream.dict();
    let (Some(width), Some(height)) = (dict.get::<u32>(b"Width"), dict.get::<u32>(b"Height"))
    else {
        return Err(unsupported());
    };
    let filters = stream.filters();
    let stencil = dict.get::<bool>(b"ImageMask").unwrap_or(false);
    let color = if stencil {
        Color::Gray
    } else {
        match dict.get::<Object<'_>>(b"ColorSpace") {
            Some(space) => color(page.resources(), space, 0).ok_or_else(unsupported)?,
            None if filters.contains(&Filter::JpxDecode) => Color::FromImage,
            None => return Err(unsupported()),
        }
    };
    let bilevel = stencil
        || filters
            .iter()
            .any(|f| matches!(f, Filter::CcittFaxDecode | Filter::Jbig2Decode));
    let bits = dict
        .get::<u8>(b"BitsPerComponent")
        .unwrap_or(if bilevel { 1 } else { 8 });
    let decode = numbers(dict, b"Decode");
    let mask = dict.get_ref(b"SMask").map(ObjectIdentifier::from);
    let orientation = orientation(page.rotation(), ctm);

    // Um `Decode` que troca claro e escuro não vale dentro do JPEG.
    let plain = decode.chunks(2).all(|range| range == [0.0, 1.0]);
    let untouched = dict
        .get::<Dict<'_>>(b"DecodeParms")
        .and_then(|params| params.get::<u8>(b"ColorTransform"))
        != Some(0);
    let jpeg = filters.as_slice() == [Filter::DctDecode]
        && matches!(color, Color::Gray | Color::Rgb | Color::Cmyk)
        && orientation == Orientation::NoTransforms
        && mask.is_none()
        && plain
        && untouched;

    Ok(Picture {
        id,
        width,
        height,
        bits,
        color,
        decode,
        mask,
        orientation,
        jpeg,
    })
}

fn numbers(dict: &Dict<'_>, key: &[u8]) -> Vec<f32> {
    dict.get::<Array<'_>>(key)
        .map(|array| array.iter::<f32>().collect())
        .unwrap_or_default()
}

/// `None` para os espaços de cor que o app não sabe converter.
fn color(resources: &Resources<'_>, space: Object<'_>, depth: usize) -> Option<Color> {
    if depth > 4 {
        return None;
    }
    match space {
        Object::Name(name) => match &*name {
            b"DeviceGray" | b"G" | b"CalGray" => Some(Color::Gray),
            b"DeviceRGB" | b"RGB" | b"CalRGB" => Some(Color::Rgb),
            b"DeviceCMYK" | b"CMYK" => Some(Color::Cmyk),
            _ => color(resources, resources.get_color_space(&name)?, depth + 1),
        },
        Object::Array(array) => {
            let mut items = array.flex_iter();
            let kind = items.next::<Name<'_>>()?;
            match &*kind {
                b"CalGray" => Some(Color::Gray),
                b"CalRGB" => Some(Color::Rgb),
                b"ICCBased" => {
                    let profile = items.next::<Stream<'_>>()?;
                    match profile.dict().get::<u8>(b"N")? {
                        1 => Some(Color::Gray),
                        3 => Some(Color::Rgb),
                        4 => Some(Color::Cmyk),
                        _ => None,
                    }
                }
                b"Indexed" | b"I" => {
                    let base = color(resources, items.next::<Object<'_>>()?, depth + 1)?;
                    if matches!(base, Color::Indexed { .. }) {
                        return None;
                    }
                    let _highest = items.next::<i32>()?;
                    let table = match items.next::<Object<'_>>()? {
                        Object::String(text) => text.as_bytes().to_vec(),
                        Object::Stream(stream) => stream.decoded().ok()?.into_owned(),
                        _ => return None,
                    };
                    Some(Color::Indexed {
                        base: Box::new(base),
                        table,
                    })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Que fração da página visível a imagem cobre.
fn coverage(page: &Page<'_>, ctm: Matrix) -> f64 {
    let [a, b, c, d, e, f] = ctm;
    let xs = [e, e + a, e + c, e + a + c];
    let ys = [f, f + b, f + d, f + b + d];
    let low = |v: [f64; 4]| v.into_iter().fold(f64::INFINITY, f64::min);
    let high = |v: [f64; 4]| v.into_iter().fold(f64::NEG_INFINITY, f64::max);
    let view = page.intersected_crop_box();
    let width = (high(xs).min(view.x1) - low(xs).max(view.x0)).max(0.0);
    let height = (high(ys).min(view.y1) - low(ys).max(view.y0)).max(0.0);
    let area = (view.x1 - view.x0) * (view.y1 - view.y0);
    if area > 0.0 {
        width * height / area
    } else {
        0.0
    }
}

/// Como virar a imagem para ela ficar como a página a mostra.
fn orientation(rotation: Rotation, ctm: Matrix) -> Orientation {
    let [a, b, c, d, ..] = ctm;
    let turn = |(x, y): (f64, f64)| match rotation {
        Rotation::None => (x, y),
        Rotation::Horizontal => (y, -x),
        Rotation::Flipped => (-x, -y),
        Rotation::FlippedHorizontal => (-y, x),
    };
    // Para onde, na tela (y para baixo), vão a direita e o baixo da imagem.
    let screen = |v| {
        let (x, y) = turn(v);
        (x, -y)
    };
    let right = screen((a, b));
    let down = screen((-c, -d));
    if right.0.abs() >= right.1.abs() {
        match (right.0 < 0.0, down.1 < 0.0) {
            (false, false) => Orientation::NoTransforms,
            (true, false) => Orientation::FlipHorizontal,
            (false, true) => Orientation::FlipVertical,
            (true, true) => Orientation::Rotate180,
        }
    } else {
        match (right.1 > 0.0, down.0 < 0.0) {
            (true, true) => Orientation::Rotate90,
            (false, false) => Orientation::Rotate270,
            (true, false) => Orientation::Rotate90FlipH,
            (false, true) => Orientation::Rotate270FlipH,
        }
    }
}

/// Os marcadores, com os de dentro levando o nome dos de fora. Um que não
/// aponta para uma página é ignorado.
fn outline(pdf: &Pdf) -> Vec<(usize, String)> {
    let Some(root) = catalog(pdf) else {
        return Vec::new();
    };
    let pages: HashMap<ObjectIdentifier, usize> = pdf
        .pages()
        .iter()
        .enumerate()
        .filter_map(|(index, page)| Some((page.raw().obj_id()?, index)))
        .collect();
    let mut chapters = Vec::new();
    let mut seen = HashSet::new();
    let first = root
        .get::<Dict<'_>>(b"Outlines")
        .and_then(|outlines| outlines.get::<Dict<'_>>(b"First"));
    // Uma pilha em vez de recursão: o arquivo decide o tamanho da árvore.
    let mut pending: Vec<(Dict<'_>, String, usize)> = first
        .map(|item| (item, String::new(), 0))
        .into_iter()
        .collect();
    while let Some((item, parent, level)) = pending.pop() {
        if seen.len() >= MAX_OUTLINE_ITEMS || item.obj_id().is_some_and(|id| !seen.insert(id)) {
            continue;
        }
        let title = item
            .get::<Text<'_>>(b"Title")
            .map(|title| decode_text(title.as_bytes()))
            .unwrap_or_default();
        let label = match (parent.is_empty(), title.is_empty()) {
            (_, true) => parent.clone(),
            (true, false) => title,
            (false, false) => format!("{parent} / {title}"),
        };
        // O próximo irmão fica embaixo dos filhos na pilha.
        if let Some(next) = item.get::<Dict<'_>>(b"Next") {
            pending.push((next, parent, level));
        }
        if !label.is_empty()
            && let Some(page) = target(&root, &item).and_then(|id| pages.get(&id))
        {
            chapters.push((*page, label.clone()));
        }
        if level < MAX_LEVELS
            && let Some(child) = item.get::<Dict<'_>>(b"First")
        {
            pending.push((child, label, level + 1));
        }
    }
    // Estável: na mesma página, o de dentro vem depois e vale.
    chapters.sort_by_key(|(page, _)| *page);
    chapters
}

/// A página para onde o marcador leva.
fn target(root: &Dict<'_>, item: &Dict<'_>) -> Option<ObjectIdentifier> {
    let destination = item.get::<Object<'_>>(b"Dest").or_else(|| {
        let action = item.get::<Dict<'_>>(b"A")?;
        (action.get::<Name<'_>>(b"S").as_deref() == Some(b"GoTo"))
            .then(|| action.get::<Object<'_>>(b"D"))?
    })?;
    let destination = match destination {
        Object::Name(name) => root.get::<Dict<'_>>(b"Dests")?.get::<Object<'_>>(&*name)?,
        Object::String(name) => {
            let tree = root.get::<Dict<'_>>(b"Names")?.get::<Dict<'_>>(b"Dests")?;
            named(tree, name.as_bytes(), 0)?
        }
        other => other,
    };
    let array = match destination {
        Object::Array(array) => array,
        Object::Dict(dict) => dict.get::<Array<'_>>(b"D")?,
        _ => return None,
    };
    match array.raw_iter().next()? {
        MaybeRef::Ref(reference) => Some(reference.into()),
        MaybeRef::NotRef(_) => None,
    }
}

/// Procura um destino na árvore de nomes.
fn named<'a>(node: Dict<'a>, name: &[u8], level: usize) -> Option<Object<'a>> {
    if let Some(names) = node.get::<Array<'a>>(b"Names") {
        let mut items = names.flex_iter();
        while let Some(key) = items.next::<Text<'a>>() {
            let value = items.next::<Object<'a>>()?;
            if key.as_bytes() == name {
                return Some(value);
            }
        }
    }
    if level >= MAX_LEVELS {
        return None;
    }
    let kids = node.get::<Array<'a>>(b"Kids")?;
    kids.iter::<Dict<'a>>().find_map(|kid| {
        // Os limites do nó evitam abrir a árvore inteira.
        if let Some(limits) = kid.get::<Array<'a>>(b"Limits") {
            let mut ends = limits.flex_iter();
            let (low, high) = (ends.next::<Text<'a>>()?, ends.next::<Text<'a>>()?);
            if name < low.as_bytes() || name > high.as_bytes() {
                return None;
            }
        }
        named(kid, name, level + 1)
    })
}

/// O texto de um PDF: UTF-16 ou UTF-8 com marca no começo, ou o
/// PDFDocEncoding, que nas letras é o Latin-1.
fn decode_text(bytes: &[u8]) -> String {
    match bytes {
        [0xfe, 0xff, rest @ ..] => {
            let units: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&unit| u16::from_be_bytes(unit))
                .collect();
            String::from_utf16_lossy(&units)
        }
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => bytes.iter().map(|&byte| char::from(byte)).collect(),
    }
    .trim_matches(|c: char| c == '\0' || c.is_whitespace())
    .to_string()
}
