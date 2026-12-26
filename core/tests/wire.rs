//! O formato dos eventos como a tela os recebe, e o arquivo de configurações
//! de versões anteriores.

mod support;

use serde_json::json;
use support::Sandbox;
use tanko_core::{Command, DoublePages, Event, ReadingDirection};

#[test]
fn the_screen_receives_the_settings_under_the_names_it_reads() {
    let sandbox = Sandbox::new();

    let events = sandbox.execute(Command::LoadSettings);

    assert_eq!(
        serde_json::to_value(&events[0]).unwrap()["settings"],
        json!({
            "format": "mobi",
            "destination": null,
            "calibreFolder": null,
            "profile": "",
            "readingDirection": "rtl",
            "doublePages": "split",
            "skipAuthorSearch": false,
            "adjustments": {
                "cropMargins": true,
                "cropPageNumbers": false,
                "contrast": true
            }
        })
    );
}

#[test]
fn settings_saved_by_an_earlier_version_are_kept() {
    let sandbox = Sandbox::new();
    std::fs::create_dir_all(sandbox.data()).unwrap();
    std::fs::write(
        sandbox.data().join("configuracoes.json"),
        br#"{ "reading_direction": "ltr", "double_pages": "splitAndRotate" }"#,
    )
    .unwrap();

    let events = sandbox.execute(Command::LoadSettings);

    let [Event::Settings { settings, .. }] = events.as_slice() else {
        panic!("esperava as configurações, veio {events:?}");
    };
    assert_eq!(settings.reading_direction, ReadingDirection::LeftToRight);
    assert_eq!(settings.double_pages, DoublePages::SplitAndRotate);
}
