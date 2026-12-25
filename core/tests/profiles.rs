mod support;

use std::io::Cursor;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use support::{Sandbox, image, jpeg, read_mobi, without_density};
use tanko_core::{Error, Event, Profile};

fn encode(image: &RgbImage, format: ImageFormat) -> Vec<u8> {
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, format).unwrap();
    data.into_inner()
}

/// Converte as imagens e devolve as Páginas como saíram no Livro.
fn pages(sandbox: &Sandbox, images: &[(&str, Vec<u8>)]) -> Vec<DynamicImage> {
    let source = sandbox.cbz("f.cbz", images);
    let book = match sandbox.convert(&source).pop() {
        Some(Event::Completed { book, .. }) => book,
        other => panic!("esperava um Livro, veio {other:?}"),
    };
    read_mobi(&book)
        .pages
        .iter()
        .map(|page| image::load_from_memory(page).unwrap())
        .collect()
}

/// Os Perfis oferecidos e o escolhido.
fn listed(events: Vec<Event>) -> (Vec<Profile>, String) {
    match events.as_slice() {
        [Event::Profiles { profiles, selected }] => (profiles.clone(), selected.clone()),
        other => panic!("esperava os Perfis, veio {other:?}"),
    }
}

fn close(image: &DynamicImage, x: u32, y: u32, expected: [u8; 3]) {
    let pixel = image.to_rgb8().get_pixel(x, y).0;
    assert!(
        pixel.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 8),
        "em ({x}, {y}) veio {pixel:?}, esperava {expected:?}"
    );
}

#[test]
fn paperwhite_2026_is_the_default_and_no_kindle_is_marked_tested() {
    let (profiles, selected) = listed(Sandbox::new().execute(tanko_core::Command::ListProfiles));

    assert_eq!(selected, "paperwhite-2026");
    let paperwhite = profiles.iter().find(|p| p.id == selected).unwrap();
    assert_eq!(paperwhite.screen, Some((1272, 1696)));
    for profile in profiles.iter().filter(|p| p.screen.is_some()) {
        assert!(!profile.tested, "{}", profile.name);
    }
}

#[test]
fn pages_have_the_size_of_the_chosen_screen() {
    for (profile, screen) in [
        (None, (1272, 1696)),
        (Some("paperwhite-2021"), (1236, 1648)),
        (Some("paperwhite-2018"), (1072, 1448)),
    ] {
        let sandbox = Sandbox::new();
        if let Some(id) = profile {
            sandbox.select(id);
        }

        let pages = pages(&sandbox, &[("1.jpg", jpeg(100))]);

        assert_eq!((pages[0].width(), pages[0].height()), screen);
    }
}

#[test]
fn a_small_image_is_enlarged_without_distortion_over_white() {
    let sandbox = Sandbox::new();
    sandbox.select("paperwhite-2018");

    // Um quadrado vira 1072×1072, com 188 pixels sobrando em cima e embaixo.
    let pages = pages(&sandbox, &[("1.png", image(128, 50, 50, ImageFormat::Png))]);

    let page = &pages[0];
    close(page, 536, 180, [255; 3]);
    close(page, 536, 196, [128; 3]);
    close(page, 2, 724, [128; 3]);
    close(page, 1069, 724, [128; 3]);
    close(page, 536, 1252, [128; 3]);
    close(page, 536, 1268, [255; 3]);
}

#[test]
fn the_space_left_is_black_when_the_page_border_is_black() {
    let bordered = RgbImage::from_fn(100, 100, |x, y| {
        let edge = x < 5 || y < 5 || x >= 95 || y >= 95;
        Rgb([if edge { 0 } else { 200 }; 3])
    });
    let sandbox = Sandbox::new();
    sandbox.select("paperwhite-2018");

    let pages = pages(&sandbox, &[("1.png", encode(&bordered, ImageFormat::Png))]);

    close(&pages[0], 536, 10, [0; 3]);
    close(&pages[0], 536, 1440, [0; 3]);
    close(&pages[0], 536, 724, [200; 3]);
}

#[test]
fn color_becomes_gray_only_on_screens_without_color() {
    let red = encode(
        &RgbImage::from_pixel(60, 80, Rgb([220, 30, 30])),
        ImageFormat::Png,
    );
    let gray = Sandbox::new();
    let color = Sandbox::new();
    color.select("colorsoft");

    let gray = pages(&gray, &[("1.png", red.clone())]);
    let color = pages(&color, &[("1.png", red)]);

    assert!(!gray[0].color().has_color());
    close(&color[0], 600, 800, [220, 30, 30]);
}

#[test]
fn a_rotated_photo_is_turned_upright_before_fitting() {
    // EXIF com uma única marca: orientação 6 (girar 90° à direita).
    let exif: &[u8] =
        b"\xff\xe1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    let plain = image(128, 80, 60, ImageFormat::Jpeg);
    let rotated = [&plain[..2], exif, &plain[2..]].concat();

    let pages = pages(&Sandbox::new(), &[("1.jpg", rotated)]);

    // De pé (60×80), preenche a tela 3:4 inteira.
    close(&pages[0], 636, 4, [128; 3]);
    close(&pages[0], 636, 1691, [128; 3]);
}

#[test]
fn original_keeps_jpeg_intact_and_only_changes_the_type_of_the_rest() {
    let sandbox = Sandbox::original();
    let red = encode(
        &RgbImage::from_pixel(40, 50, Rgb([220, 30, 30])),
        ImageFormat::Png,
    );
    let source = sandbox.cbz("o.cbz", &[("1.jpg", jpeg(10)), ("2.png", red)]);

    let book = match sandbox.convert(&source).pop() {
        Some(Event::Completed { book, .. }) => book,
        other => panic!("esperava um Livro, veio {other:?}"),
    };

    let mobi = read_mobi(&book);
    assert_eq!(mobi.pages[0], without_density(&jpeg(10)));
    let second = image::load_from_memory(&mobi.pages[1]).unwrap();
    assert_eq!((second.width(), second.height()), (40, 50));
    close(&second, 20, 25, [220, 30, 30]);
}

#[test]
fn the_chosen_profile_is_remembered_and_an_unknown_one_is_refused() {
    let sandbox = Sandbox::new();

    let (_, selected) = listed(sandbox.select("scribe"));
    assert_eq!(selected, "scribe");

    assert_eq!(
        sandbox.select("kobo"),
        [Event::Rejected {
            error: Error::UnknownProfile {
                name: "kobo".into()
            }
        }]
    );
    let (_, selected) = listed(sandbox.execute(tanko_core::Command::ListProfiles));
    assert_eq!(selected, "scribe");
}
