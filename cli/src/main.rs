//! Linha de comando interna: repassa o comando ao núcleo. Não vai no instalador.

use std::{cell::Cell, path::PathBuf, process::ExitCode};

use tanko_core::{Choice, Command, Core, Event, Folders, Format, Internet, SendToKindle};

const USAGE: &str = "uso: tanko-cli [--mobi | --azw3 | --epub] [--perfil <id>] \
<CBZ, ZIP, EPUB, pasta ou imagem> [pasta de destino]";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1).peekable();
    let (mut format, mut profile) = (Format::default(), None);
    while let Some(option) = args.next_if(|a| a.to_string_lossy().starts_with("--")) {
        match option.to_str() {
            Some("--mobi") => format = Format::Mobi,
            Some("--azw3") => format = Format::Azw3,
            Some("--epub") => format = Format::Epub,
            Some("--perfil") => match args.next() {
                Some(id) => profile = Some(id.to_string_lossy().into_owned()),
                None => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            },
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let mut args = args.map(PathBuf::from);
    let (Some(source), dest, None) = (args.next(), args.next(), args.next()) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let Some(books) = dest.or_else(|| dirs::document_dir().map(|d| d.join("Tankō"))) else {
        eprintln!("Pasta Documentos não encontrada; informe a pasta de destino.");
        return ExitCode::from(2);
    };
    // A linha de comando não lembra o Perfil: cada execução começa do padrão.
    let temp = std::env::temp_dir().join(format!("tanko-cli-{}", std::process::id()));
    let core = Core::new(Folders {
        books,
        work: temp.join("trabalho"),
        data: temp.join("dados"),
    })
    .with_web(Internet);
    let failed = Cell::new(false);
    let mut report = |event| match event {
        Event::Added { info, .. } => eprintln!("Convertendo {}", info.name),
        Event::Progress { stage, percent, .. } => eprintln!("{percent}% {stage:?}"),
        Event::Completed {
            book,
            book_parts,
            send_to_kindle,
            missing,
            ..
        } => {
            if book_parts.is_empty() {
                eprintln!("Pronto: {}", book.display());
            }
            for part in book_parts {
                eprintln!("Pronto: {}", part.display());
            }
            if !missing.is_empty() {
                eprintln!("Páginas faltando: {}", missing.join(", "));
            }
            if send_to_kindle == Some(SendToKindle::TooLarge) {
                eprintln!("Acima de 200 MB: a página do Send to Kindle vai recusar.");
            }
        }
        Event::Failed { error, .. } | Event::Rejected { error } => {
            eprintln!("Falhou: {error:?}");
            failed.set(true);
        }
        // A linha de comando nunca sobrescreve: fica com os dois.
        Event::Conflict { id, .. } => core.execute(
            Command::ResolveConflict {
                id,
                choice: Choice::KeepBoth,
                apply_to_all: true,
            },
            |_| {},
        ),
        Event::Kindle { .. }
        | Event::Sending { .. }
        | Event::DeviceConflict { .. }
        | Event::Sent { .. }
        | Event::SendSkipped { .. }
        | Event::SendFailed { .. }
        | Event::SendFinished { .. }
        | Event::CalibreSent { .. }
        | Event::CalibreFailed { .. }
        | Event::CalibreFinished { .. }
        | Event::Waiting { .. }
        | Event::Started { .. }
        | Event::Overall { .. }
        | Event::Removed { .. }
        | Event::Located { .. }
        | Event::Edited { .. }
        | Event::Joined { .. }
        | Event::Unjoined { .. }
        | Event::Images { .. }
        | Event::Thumbnail { .. }
        | Event::CoverSearch { .. }
        | Event::PreviewFailed { .. }
        | Event::EpubEstimate { .. }
        | Event::Preview { .. }
        | Event::ImagePreviewFailed { .. }
        | Event::Measuring { .. }
        | Event::Measured { .. }
        | Event::Skipped { .. }
        | Event::Settings { .. }
        | Event::SettingsNotSaved { .. }
        | Event::NotSaved { .. }
        | Event::SavedDataDamaged
        | Event::Inspected { .. }
        | Event::ShelfCover { .. }
        | Event::Profiles { .. } => {}
    };
    if let Some(id) = profile {
        core.execute(Command::SelectProfile { id }, &mut report);
    }
    // Um Perfil recusado não pode virar um Livro no Perfil errado.
    if !failed.get() {
        core.execute(
            Command::Add {
                sources: vec![source],
                join: false,
            },
            &mut report,
        );
        core.execute(Command::ConvertQueue { format }, &mut report);
    }
    let _ = std::fs::remove_dir_all(temp);
    if failed.get() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
