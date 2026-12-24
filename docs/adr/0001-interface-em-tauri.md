# Interface em Tauri, conversão em Rust

O app terá Fila editável, ordenação por arraste e preview de Páginas, e será usado por outras pessoas além do autor. Por isso a interface usa Tauri (HTML/CSS/JS), em vez de `egui`, aceitando uma segunda linguagem no projeto em troca de uma interface mais rica. Toda a conversão fica em Rust, fora da camada de interface.
