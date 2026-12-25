//! Linha de comando interna: repassa o comando ao núcleo. Não vai no instalador.

use std::{path::PathBuf, process::ExitCode};

use tanko_core::{Command, Core, Event, Folders};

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
    // A linha de comando não continua sessões: os dados são só desta execução.
    let temp = std::env::temp_dir().join("tanko-cli");
    let data = temp.join(format!("dados-{}", std::process::id()));
    let core = Core::new(Folders {
        books,
        work: temp,
        data: data.clone(),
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
        Event::NotSaved { .. }
        | Event::SavedDataDamaged
        | Event::Located { .. }
        | Event::Started { .. }
        | Event::Removed { .. } => {}
    };
    core.execute(
        Command::Add {
            sources: vec![source],
        },
        &mut report,
    );
    core.execute(Command::ConvertQueue, &mut report);
    let _ = std::fs::remove_dir_all(data);
    code
}
