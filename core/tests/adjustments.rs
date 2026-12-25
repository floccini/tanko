//! Os ajustes automáticos das Páginas, vistos pelo Livro que sai.

mod support;

use std::io::Cursor;

use image::{GrayImage, ImageFormat, Luma};
use support::*;
use tanko_core::{Adjustments, Command, Event, Format};

/// Uma imagem de um tom só, com retângulos `(x, y, largura, altura, tom)`.
fn drawing(size: (u32, u32), paper: u8, shapes: &[(u32, u32, u32, u32, u8)]) -> Vec<u8> {
    let mut image = GrayImage::from_pixel(size.0, size.1, Luma([paper]));
    for &(x, y, width, height, tone) in shapes {
        for dx in x..x + width {
            for dy in y..y + height {
                image.put_pixel(dx, dy, Luma([tone]));
            }
        }
    }
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Png).unwrap();
    data.into_inner()
}

/// Um desenho cinza de 300×400, na proporção da tela, cercado de borda.
fn bordered(border: u8) -> Vec<u8> {
    drawing((360, 480), border, &[(30, 40, 300, 400, 120)])
}

fn pages(sandbox: &Sandbox, images: &[Vec<u8>]) -> Vec<GrayImage> {
    let names: Vec<String> = (0..images.len()).map(|i| format!("{i}.png")).collect();
    let entries: Vec<(&str, Vec<u8>)> = names
        .iter()
        .map(String::as_str)
        .zip(images.iter().cloned())
        .collect();
    let source = sandbox.cbz("livro.cbz", &entries);
    let events = sandbox.convert_to(&source, Format::Epub);
    read_epub(&book(&events))
        .pages
        .iter()
        .map(|jpeg| image::load_from_memory(jpeg).unwrap().into_luma8())
        .collect()
}

fn book(events: &[Event]) -> std::path::PathBuf {
    match events.last() {
        Some(Event::Completed { book, .. }) => book.clone(),
        other => panic!("o Livro não ficou pronto: {other:?}"),
    }
}

/// O tom em um ponto dado em fração da largura e da altura. Sem exatidão de
/// pixel, por causa do JPEG.
#[track_caller]
fn assert_tone(page: &GrayImage, (x, y): (f64, f64), expected: u8) {
    let at = |fraction: f64, size: u32| ((fraction * f64::from(size)) as u32).min(size - 1);
    let tone = page.get_pixel(at(x, page.width()), at(y, page.height()))[0];
    assert!(
        tone.abs_diff(expected) <= 6,
        "tom {tone} em ({x}, {y}), esperado {expected}"
    );
}

fn adjust(sandbox: &Sandbox, change: impl FnOnce(&mut Adjustments)) {
    let mut adjustments = Adjustments::default();
    change(&mut adjustments);
    sandbox.execute(Command::SetAdjustments { adjustments });
}

const CORNERS: [(f64, f64); 4] = [(0.01, 0.01), (0.99, 0.01), (0.01, 0.99), (0.99, 0.99)];

#[test]
fn empty_borders_white_or_black_are_cropped_by_default() {
    for border in [255, 0] {
        let page = &pages(&Sandbox::new(), &[bordered(border)])[0];

        for corner in CORNERS {
            assert_tone(page, corner, 120);
        }
    }
}

#[test]
fn margin_cropping_can_be_turned_off() {
    let sandbox = Sandbox::new();
    adjust(&sandbox, |a| {
        a.crop_margins = false;
        a.contrast = false;
    });

    let page = &pages(&sandbox, &[bordered(255)])[0];

    assert_tone(page, (0.01, 0.01), 255);
    assert_tone(page, (0.5, 0.5), 120);
}

/// Um desenho com um número de página solto abaixo dele.
fn numbered() -> Vec<u8> {
    drawing(
        (360, 480),
        255,
        &[(30, 20, 300, 400, 120), (170, 440, 16, 12, 0)],
    )
}

#[test]
fn page_numbers_stay_unless_asked() {
    let sandbox = Sandbox::new();
    adjust(&sandbox, |a| a.contrast = false);

    let page = &pages(&sandbox, &[numbered()])[0];

    // O número segura o corte de baixo: sobra papel ao lado dele.
    assert_tone(page, (0.5, 0.99), 0);
    assert_tone(page, (0.2, 0.99), 255);
}

#[test]
fn page_numbers_are_cropped_when_asked() {
    let sandbox = Sandbox::new();
    adjust(&sandbox, |a| a.crop_page_numbers = true);

    let page = &pages(&sandbox, &[numbered()])[0];

    for point in CORNERS.into_iter().chain([(0.5, 0.99)]) {
        assert_tone(page, point, 120);
    }
}

#[test]
fn page_numbers_beside_the_drawing_are_cropped_too() {
    let sandbox = Sandbox::new();
    adjust(&sandbox, |a| a.crop_page_numbers = true);
    let page = drawing(
        (360, 480),
        255,
        &[(40, 40, 300, 400, 120), (8, 410, 12, 14, 0)],
    );

    let page = &pages(&sandbox, &[page])[0];

    for point in CORNERS {
        assert_tone(page, point, 120);
    }
}

/// Um scan lavado: preto acinzentado, papel amarelado e um meio-tom.
fn washed(midtone: u8) -> Vec<u8> {
    drawing(
        (300, 400),
        215,
        &[(0, 0, 300, 100, 50), (0, 150, 300, 100, midtone)],
    )
}

#[test]
fn contrast_is_the_same_on_every_page_of_the_book() {
    // A segunda Página, sozinha, seria corrigida de outro jeito: não tem preto.
    let faint = drawing((300, 400), 215, &[(0, 150, 300, 100, 130)]);

    let sandbox = Sandbox::new();
    // Sem o corte, os pontos medidos ficam onde foram desenhados.
    adjust(&sandbox, |a| a.crop_margins = false);

    let pages = pages(&sandbox, &[washed(130), faint]);

    assert_tone(&pages[0], (0.5, 0.1), 0);
    assert_tone(&pages[0], (0.5, 0.9), 255);
    let midtone = pages[0].get_pixel(636, 848)[0];
    assert!(midtone < 130, "o meio-tom não escureceu: {midtone}");
    assert_tone(&pages[1], (0.5, 0.5), midtone);
    assert_tone(&pages[1], (0.5, 0.9), 255);
}

#[test]
fn contrast_can_be_turned_off() {
    let sandbox = Sandbox::new();
    adjust(&sandbox, |a| a.contrast = false);

    let page = &pages(&sandbox, &[washed(130)])[0];

    assert_tone(page, (0.5, 0.1), 50);
    assert_tone(page, (0.5, 0.5), 130);
    assert_tone(page, (0.5, 0.9), 215);
}

#[test]
fn a_washed_out_border_is_cropped_once_the_contrast_is_fixed() {
    // Papel a 215 não passa por branco antes da correção.
    let page = drawing(
        (360, 480),
        215,
        &[(30, 40, 300, 200, 50), (30, 240, 300, 200, 130)],
    );

    let page = &pages(&Sandbox::new(), &[page])[0];

    for corner in [(0.01, 0.01), (0.99, 0.01)] {
        assert_tone(page, corner, 0);
    }
}

#[test]
fn blank_pages_are_not_an_error() {
    let blank = |tone| drawing((300, 400), tone, &[]);

    let pages = pages(&Sandbox::new(), &[blank(255), blank(0), blank(200)]);

    for (page, tone) in pages.iter().zip([255, 0, 200]) {
        assert_tone(page, (0.5, 0.5), tone);
    }
}

#[test]
fn the_original_profile_ignores_the_adjustments() {
    let sandbox = Sandbox::original();
    adjust(&sandbox, |a| a.crop_page_numbers = true);

    let page = &pages(&sandbox, &[numbered()])[0];

    assert_eq!(page.dimensions(), (360, 480));
    assert_tone(page, (0.01, 0.01), 255);
    assert_tone(page, (0.5, 0.5), 120);
}

#[test]
fn the_choices_are_remembered() {
    let sandbox = Sandbox::new();
    let chosen = Adjustments {
        crop_margins: false,
        crop_page_numbers: true,
        contrast: false,
    };

    sandbox.execute(Command::SetAdjustments {
        adjustments: chosen,
    });

    match &sandbox.execute(Command::LoadSettings)[..] {
        [Event::Settings { settings, .. }] => assert_eq!(settings.adjustments, chosen),
        other => panic!("eventos inesperados: {other:?}"),
    }
}
