//! Linha de comando interna: repassa o comando ao núcleo. Não vai no instalador.

use std::{path::PathBuf, process::ExitCode};

use tanko_core::{Choice, Command, Core, Event, Folders, Format, SendToKindle};

const USAGE: &str =
    "uso: tanko-cli [--mobi | --azw3 | --epub] <CBZ, ZIP, pasta ou imagem> [pasta de destino]";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from).peekable();
    let format = match args.peek().and_then(|arg| arg.to_str()) {
        Some("--mobi") => Some(Format::Mobi),
        Some("--azw3") => Some(Format::Azw3),
        Some("--epub") => Some(Format::Epub),
        _ => None,
    };
    if format.is_some() {
        args.next();
    }
    let (Some(source), dest, None) = (args.next(), args.next(), args.next()) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let Some(books) = dest.or_else(|| dirs::document_dir().map(|d| d.join("Tankō"))) else {
        eprintln!("Pasta Documentos não encontrada; informe a pasta de destino.");
        return ExitCode::from(2);
    };
    let core = Core::new(Folders {
        books,
        work: std::env::temp_dir().join("tanko-cli"),
        // A linha de comando não guarda escolhas.
        data: std::env::temp_dir().join("tanko-cli"),
    });
    let mut code = ExitCode::SUCCESS;
    let format = format.unwrap_or_default();
    let mut report = |event| match event {
        Event::Added { title, .. } => eprintln!("Convertendo {title}"),
        Event::Progress { done, total, .. } => eprintln!("{done}/{total}"),
        Event::Completed {
            book,
            send_to_kindle,
            ..
        } => {
            eprintln!("Pronto: {}", book.display());
            if send_to_kindle == Some(SendToKindle::TooLarge) {
                eprintln!("Acima de 200 MB: a página do Send to Kindle vai recusar.");
            }
        }
        Event::Failed { error, .. } => {
            eprintln!("Falhou: {error:?}");
            code = ExitCode::FAILURE;
        }
        Event::Rejected { error } => {
            eprintln!("Falhou: {error:?}");
            code = ExitCode::FAILURE;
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
        // A linha de comando não usa configurações.
        Event::Started { .. }
        | Event::Removed { .. }
        | Event::Skipped { .. }
        | Event::Settings { .. }
        | Event::SettingsNotSaved { .. } => {}
    };
    core.execute(
        Command::Add {
            sources: vec![source],
        },
        &mut report,
    );
    core.execute(Command::ConvertQueue { format }, &mut report);
    code
}
