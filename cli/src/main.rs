//! Linha de comando interna: repassa o comando ao núcleo. Não vai no instalador.

use std::{path::PathBuf, process::ExitCode};

use tanko_core::{Command, Core, Event, Folders};

const USAGE: &str = "uso: tanko-cli <fonte.cbz> [pasta de destino]";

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
    });
    let mut code = ExitCode::SUCCESS;
    let mut report = |event| match event {
        Event::Added { title, .. } => eprintln!("Convertendo {title}"),
        Event::Progress { done, total, .. } => eprintln!("{done}/{total}"),
        Event::Completed { book, missing, .. } => {
            eprintln!("Pronto: {}", book.display());
            if !missing.is_empty() {
                eprintln!("Páginas faltando: {}", missing.join(", "));
            }
        }
        Event::Failed { error, .. } => {
            eprintln!("Falhou: {error:?}");
            code = ExitCode::FAILURE;
        }
        Event::Waiting { .. } | Event::Started { .. } | Event::Removed { .. } => {}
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
