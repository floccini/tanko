//! Linha de comando interna: repassa o comando ao núcleo. Não vai no instalador.

use std::{cell::Cell, path::PathBuf, process::ExitCode};

use tanko_core::{Command, Core, Event, Folders};

const USAGE: &str = "uso: tanko-cli [--perfil <id>] <fonte.cbz> [pasta de destino]";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1).peekable();
    let profile = if args.next_if(|a| a == "--perfil").is_some() {
        let Some(id) = args.next() else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        Some(id.to_string_lossy().into_owned())
    } else {
        None
    };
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
    });
    let failed = Cell::new(false);
    let select = profile.map(|id| Command::SelectProfile { id });
    let mut on_event = |event| match event {
        Event::Started { title } => eprintln!("Convertendo {title}"),
        Event::Progress { done, total } => eprintln!("{done}/{total}"),
        Event::Completed { book } => eprintln!("Pronto: {}", book.display()),
        Event::Failed { error } => {
            eprintln!("Falhou: {error:?}");
            failed.set(true);
        }
        Event::Profiles { .. } => {}
    };
    if let Some(select) = select {
        core.execute(select, &mut on_event);
    }
    // Um Perfil recusado não pode virar um Livro no Perfil errado.
    if !failed.get() {
        core.execute(Command::Convert { source }, &mut on_event);
    }
    let _ = std::fs::remove_dir_all(temp);
    if failed.get() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
