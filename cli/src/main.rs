//! Linha de comando interna: repassa o comando ao núcleo. Não vai no instalador.

use std::{path::PathBuf, process::ExitCode};

use tanko_core::{Choice, Command, Core, Event, Folders};

const USAGE: &str = "uso: tanko-cli <CBZ, ZIP, pasta ou imagem> [pasta de destino]";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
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
        data: std::env::temp_dir().join("tanko-cli").join("dados"),
    });
    let mut code = ExitCode::SUCCESS;
    let mut report = |event| match event {
        Event::Added { title, .. } => eprintln!("Convertendo {title}"),
        Event::Progress { done, total, .. } => eprintln!("{done}/{total}"),
        Event::Completed { book, .. } => eprintln!("Pronto: {}", book.display()),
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
        Event::Started { .. }
        | Event::Removed { .. }
        | Event::Skipped { .. }
        | Event::Settings { .. } => {}
    };
    core.execute(
        Command::Add {
            sources: vec![source],
        },
        &mut report,
    );
    core.execute(Command::ConvertQueue, &mut report);
    code
}
