//! Núcleo do Tankō: todo o comportamento que não é tela.
//!
//! A interface pública são os [`Command`]s recebidos e os [`Event`]s emitidos.
//! As pastas são informadas por quem usa o núcleo.
//!
//! A Fila e os Concluídos são gravados a cada mudança; [`Command::Restore`] os
//! traz de volta.

mod adjust;
mod author;
mod book;
mod calibre;
mod converter;
mod cover;
mod destination;
mod device;
mod ebook;
mod epub;
mod error;
mod format;
mod metadata;
mod mtp;
mod natural;
mod page;
mod parallel;
mod pdf;
mod preview;
mod profile;
mod queue;
mod rar;
mod reading;
mod settings;
mod sevenz;
mod source;
mod split;
mod store;

use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    fs,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{Condvar, Mutex, MutexGuard, PoisonError, mpsc},
    thread,
    time::{Duration, SystemTime},
};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use serde::{Deserialize, Serialize};

pub use adjust::Adjustments;
pub use author::{Internet, Web};
pub use book::Stage;
pub use destination::Choice;
use destination::Destination;
use device::{Drive, Kindle};
pub use device::{Mounted, Usb, Volume};
pub use error::Error;
pub use format::Format;
pub use metadata::Details;
pub use mtp::{Mtp, Plugged};
pub use profile::Profile;
pub use reading::{DoublePages, ReadingDirection};
pub use settings::Settings;
use source::{Pages, Source};

/// Onde o núcleo grava.
#[derive(Debug, Clone)]
pub struct Folders {
    /// Pasta padrão dos Livros prontos.
    pub books: PathBuf,
    /// Área de trabalho, para arquivos intermediários.
    pub work: PathBuf,
    /// Dados do app que ficam entre uma sessão e outra.
    pub data: PathBuf,
}

/// Identifica um Livro na Fila ou nos Concluídos, também depois de reabrir.
pub type BookId = u64;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Command {
    /// Traz de volta a sessão anterior, um Livro por vez, e apaga as sobras de
    /// uma conversão interrompida. Nada é convertido sozinho.
    Restore,
    /// Põe na Fila o que foi solto ou escolhido em um mesmo gesto. Cada arquivo
    /// ou pasta é uma Fonte e vira um Livro; as imagens soltas juntas formam uma
    /// só. As Fontes entram em ordem natural.
    ///
    /// Uma pasta com CBZ ou ZIP em qualquer nível não é um Livro: entra cada
    /// arquivo, cada subpasta só de imagens e, juntas, as imagens soltas ao lado
    /// dos arquivos, menos a arte chamada `cover`, `folder` ou `poster`.
    ///
    /// Com `join`, o que entrou já entra como uma Junção: responde só com
    /// [`Event::Joined`], sem um [`Event::Added`] para cada Fonte. O `replaces`
    /// pode trazer ids que nunca foram anunciados.
    Add {
        sources: Vec<PathBuf>,
        #[serde(default)]
        join: bool,
    },
    /// Diz quais das Fontes são pastas que dariam dois ou mais Livros, sem pôr
    /// nada na Fila, para o usuário escolher se junta. Responde com
    /// [`Event::Inspected`] e depois com um [`Event::ShelfCover`] por Livro.
    Inspect { sources: Vec<PathBuf> },
    /// Tira um Livro da Fila ou dos Concluídos. Não vale para o que está sendo
    /// convertido. Nenhum arquivo é apagado.
    Remove { id: BookId },
    /// Esvazia os Concluídos. Nenhum arquivo é apagado.
    ClearDone,
    /// Aponta onde está agora a Fonte de um Livro que mudou de lugar. Vários
    /// caminhos são as imagens soltas de uma mesma Fonte.
    Locate { id: BookId, sources: Vec<PathBuf> },
    /// Corrige título, série e volume de um Livro que espera na Fila. Um título
    /// vazio volta a ser o nome da Fonte. Responde com [`Event::Edited`].
    Edit { id: BookId, details: Details },
    /// Escolhe a Capa. Responde com [`Event::Edited`], ou com
    /// [`Event::Rejected`] se o arquivo escolhido não for uma imagem.
    SetCover { id: BookId, cover: CoverChoice },
    /// Faz a Junção de dois ou mais Livros que esperam na Fila: um só Livro,
    /// com cada Fonte como Capítulo, em ordem natural dos nomes. Juntar uma
    /// Junção acrescenta as Fontes dela. Responde com [`Event::Joined`].
    Join { ids: Vec<BookId> },
    /// Muda a ordem das Fontes de uma Junção, dadas pelo `id` de
    /// [`Part`]. A lista precisa ter todas, uma vez cada. Responde com
    /// [`Event::Edited`].
    Reorder { id: BookId, parts: Vec<BookId> },
    /// Desfaz uma Junção que ainda não foi convertida: os Livros voltam como
    /// eram. Responde com [`Event::Unjoined`].
    Unjoin { id: BookId },
    /// Marca ou desmarca "Não dividir" em uma imagem da Fonte de um Livro que
    /// espera na Fila (a chave vem de [`Event::Images`]): marcada, a Página
    /// dupla sai inteira e girada. Responde com [`Event::Edited`].
    #[serde(rename_all = "camelCase")]
    SetKeepWhole {
        id: BookId,
        image: String,
        keep_whole: bool,
    },
    /// Pede as imagens da Fonte de um Livro; a resposta é [`Event::Images`].
    ListImages { id: BookId },
    /// Pede o preview de uma imagem da Fonte de um Livro (a chave vem de
    /// [`Event::Images`]) com o Perfil, o Sentido de leitura, as Páginas duplas
    /// e os ajustes guardados. Não grava nada. A resposta é [`Event::Preview`]
    /// ou [`Event::ImagePreviewFailed`]. Ela não espera o Livro inteiro ser
    /// medido (ver [`Command::MeasurePreview`]): até lá, sai com o que uma
    /// amostra diz do Livro. `session` é um número que cresce a cada vez que o
    /// preview é aberto.
    PreviewImage {
        id: BookId,
        image: String,
        session: u64,
    },
    /// Mede o Livro inteiro para o preview `session`, em lotes, enquanto as
    /// imagens são pedidas. Emite [`Event::Measuring`] a cada lote e
    /// [`Event::Measured`] no fim: daí em diante o preview é igual ao que a
    /// conversão grava.
    MeasurePreview { id: BookId, session: u64 },
    /// Fecha o preview `session` e os anteriores: o que ainda estiver sendo
    /// preparado é abandonado sem resposta.
    ClosePreview { session: u64 },
    /// Pede a miniatura de uma opção de Capa; sem `cover`, a da Capa atual. A
    /// resposta é [`Event::Thumbnail`].
    Thumbnail {
        id: BookId,
        #[serde(default)]
        cover: Option<CoverChoice>,
    },
    /// Estima o tamanho do EPUB de um Livro que espera na Fila, com o Perfil e
    /// os ajustes guardados. Não grava nada; a resposta é
    /// [`Event::EpubEstimate`].
    EstimateEpub { id: BookId },
    /// Converte os Livros que esperam na Fila, um de cada vez, com o Perfil
    /// escolhido. A falha de um não impede os outros. Quem entrar durante a
    /// conversão fica para a próxima.
    ConvertQueue { format: Format },
    /// Como [`Command::ConvertQueue`], só com os Livros pedidos, na ordem da Fila.
    ConvertSelected { ids: Vec<BookId>, format: Format },
    /// Converte um Livro da Fila sem as imagens corrompidas, no Formato
    /// pedido. Havendo uma conversão em andamento, ele entra no fim dela.
    ConvertAnyway { id: BookId, format: Format },
    /// Pede as configurações; a resposta é [`Event::Settings`].
    LoadSettings,
    /// Lembra o Formato escolhido.
    SetFormat { format: Format },
    /// Lembra os ajustes de "Avançado". Responde com [`Event::Settings`], ou
    /// com [`Event::Rejected`] se não der para gravar.
    SetAdjustments { adjustments: Adjustments },
    /// Lembra o Sentido de leitura, que vale para o Livro inteiro.
    SetReadingDirection { direction: ReadingDirection },
    /// Lembra o tratamento das Páginas duplas.
    #[serde(rename_all = "camelCase")]
    SetDoublePages { double_pages: DoublePages },
    /// Liga ou desliga a busca do autor e da Capa na internet. Ligada, ela vale
    /// para os Livros que entram depois, e responde com [`Event::Edited`].
    SetAuthorSearch { enabled: bool },
    /// Escolhe a pasta de destino, que fica lembrada; `None` volta à padrão.
    /// Vale a partir da próxima conversão.
    SetDestination { folder: Option<PathBuf> },
    /// Procura um Kindle ligado por cabo; a resposta é [`Event::Kindle`].
    DetectKindle,
    /// Copia para o Kindle os Livros dos Concluídos pedidos que são MOBI ou
    /// AZW3; os outros são ignorados. Cada um responde com [`Event::Sending`] e
    /// depois [`Event::Sent`], [`Event::SendSkipped`] ou [`Event::SendFailed`];
    /// no fim vem [`Event::SendFinished`]. Sem Kindle, [`Event::Rejected`].
    SendByCable { ids: Vec<BookId> },
    /// Escolhe a pasta de adição automática do Calibre, que fica lembrada;
    /// `None` esquece. Não pode ser a pasta de destino. Responde com
    /// [`Event::Settings`] ou [`Event::Rejected`].
    SetCalibreFolder { folder: Option<PathBuf> },
    /// Copia para a pasta do Calibre os arquivos dos Livros dos Concluídos
    /// pedidos, com todas as Partes. Cada um responde com
    /// [`Event::CalibreSent`] ou [`Event::CalibreFailed`]; no fim vem
    /// [`Event::CalibreFinished`]. Sem pasta escolhida, [`Event::Rejected`].
    SendToCalibre { ids: Vec<BookId> },
    /// Responde a um [`Event::Conflict`] ou [`Event::DeviceConflict`]. Com `apply_to_all`, a escolha vale
    /// para os próximos conflitos da mesma conversão.
    #[serde(rename_all = "camelCase")]
    ResolveConflict {
        id: BookId,
        choice: Choice,
        apply_to_all: bool,
    },
    /// Pede os Perfis; a resposta é [`Event::Profiles`].
    ListProfiles,
    /// Escolhe o Perfil, que fica lembrado. Responde com [`Event::Profiles`].
    SelectProfile { id: String },
}

/// De onde vem a Capa de um Livro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "camelCase")]
pub enum CoverChoice {
    /// A da internet; sem ela, a primeira imagem da Fonte. É o padrão.
    Automatic,
    /// Uma imagem da Fonte, pela chave dada em [`Event::Images`].
    Page { image: String },
    /// Um arquivo de imagem do usuário, que é copiado.
    File { path: PathBuf },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    /// As pastas com vários Livros, na resposta a [`Command::Inspect`].
    Inspected {
        folders: Vec<Shelf>,
    },
    /// A imagem de um dos Livros de uma pasta: um JPEG pequeno, em base64, ou
    /// nada se ela não pôde ser lida.
    ShelfCover {
        folder: PathBuf,
        /// A posição em [`Shelf::books`].
        book: usize,
        jpeg: Option<String>,
    },
    /// Também emitido quando a Fonte já esperava na Fila, com o mesmo `id`.
    Added {
        id: BookId,
        /// O arquivo ou a pasta da Fonte; a primeira imagem, se são soltas.
        source: PathBuf,
        #[serde(flatten)]
        info: Info,
    },
    Removed {
        id: BookId,
    },
    /// A Fonte do Livro mudou; ele volta a esperar na Fila.
    Located {
        id: BookId,
        source: PathBuf,
        #[serde(flatten)]
        info: Info,
    },
    /// Vários Livros viraram um, que fica no lugar do primeiro deles.
    Joined {
        id: BookId,
        /// Os Livros que deixaram de existir.
        replaces: Vec<BookId>,
        source: PathBuf,
        #[serde(flatten)]
        info: Info,
    },
    /// A Junção `id` foi desfeita; os Livros entram no lugar dela.
    Unjoined {
        id: BookId,
        books: Vec<Restored>,
    },
    /// A busca da Capa na internet começou (`active`) ou acabou, com ou sem
    /// resultado. A Capa nova, se houver, chega antes do fim.
    CoverSearch {
        id: BookId,
        active: bool,
    },
    /// Os dados, a Capa ou a ordem de um Livro mudaram.
    Edited {
        id: BookId,
        #[serde(flatten)]
        info: Info,
    },
    /// As imagens da Fonte de um Livro, em ordem de leitura.
    Images {
        id: BookId,
        images: Vec<ImageRef>,
    },
    Thumbnail {
        id: BookId,
        /// A opção pedida.
        cover: Option<CoverChoice>,
        /// Um JPEG pequeno, em base64.
        jpeg: String,
    },
    /// A Fonte ou a imagem pedida não pôde ser lida. O Livro continua como
    /// estava.
    PreviewFailed {
        id: BookId,
        cover: Option<CoverChoice>,
        error: Error,
    },
    /// Uma imagem da Fonte e o que a conversão faria com ela.
    Preview {
        id: BookId,
        image: String,
        /// A imagem como está na Fonte, em base64.
        original: String,
        /// O tipo dela, como `image/png`.
        mime: &'static str,
        /// Os JPEGs das Páginas que saem dela, em base64, na ordem de leitura.
        pages: Vec<String>,
        /// Se a imagem está marcada com "Não dividir"; `None` quando a opção
        /// não vale para ela.
        #[serde(rename = "keepWhole")]
        keep_whole: Option<bool>,
        /// Se é o que a conversão grava. Sem isto, o Livro ainda está sendo
        /// medido e o contraste pode mudar um pouco.
        exact: bool,
    },
    /// Essa imagem não pode ser mostrada. As outras continuam valendo.
    ImagePreviewFailed {
        id: BookId,
        image: String,
        error: Error,
    },
    /// Quanto do Livro já foi medido para o preview.
    Measuring {
        id: BookId,
        done: usize,
        total: usize,
    },
    /// O Livro inteiro foi medido; vale pedir de novo o que veio sem `exact`.
    Measured {
        id: BookId,
    },
    /// Sem `estimate` quando a Fonte não pôde ser lida; a conversão é quem
    /// explica o motivo.
    EpubEstimate {
        id: BookId,
        estimate: Option<Estimate>,
    },
    /// O Livro voltou a esperar a vez, a pedido de [`Command::ConvertAnyway`].
    Waiting {
        id: BookId,
    },
    Started {
        id: BookId,
    },
    /// A etapa do Livro e quanto dele já foi feito, de 0 a 100. A porcentagem
    /// não volta, e só chega a 100 com o Livro gravado.
    Progress {
        id: BookId,
        stage: Stage,
        percent: u8,
    },
    /// Quanto da conversão inteira já foi feito, quando ela tem mais de um
    /// Livro. Um Livro que falhou ou foi pulado conta como acabado.
    Overall {
        percent: u8,
    },
    Completed {
        id: BookId,
        book: PathBuf,
        /// Os arquivos do Livro quando ele saiu em Partes, em ordem, e `book` é
        /// o primeiro; vazio quando é um arquivo só.
        #[serde(rename = "bookParts")]
        book_parts: Vec<PathBuf>,
        /// Imagens que ficaram de fora: o Livro tem Páginas faltando.
        missing: Vec<String>,
        /// Preenchido quando o Livro é um EPUB.
        #[serde(rename = "sendToKindle")]
        send_to_kindle: Option<SendToKindle>,
    },
    Failed {
        id: BookId,
        error: Error,
    },
    /// Parte dos dados guardados estava estragada e não voltou.
    SavedDataDamaged,
    /// A mudança na Fila vale agora, mas não vai sobreviver ao fechamento.
    NotSaved {
        error: Error,
    },
    /// O arquivo do Livro já existe. A conversão espera um
    /// [`Command::ResolveConflict`], que pode ser enviado de dentro de quem
    /// recebe este evento. Sem resposta, ela não continua.
    Conflict {
        id: BookId,
        book: PathBuf,
    },
    /// O usuário pulou este Livro; ele continua na Fila.
    Skipped {
        id: BookId,
    },
    Profiles {
        profiles: Vec<Profile>,
        selected: String,
    },
    Kindle {
        connected: bool,
    },
    /// Quantos bytes do Livro já foram para o Kindle.
    Sending {
        id: BookId,
        done: u64,
        total: u64,
    },
    /// O Kindle já tem um arquivo com o nome do Livro. O envio espera um
    /// [`Command::ResolveConflict`], como em [`Event::Conflict`].
    DeviceConflict {
        id: BookId,
        book: PathBuf,
    },
    /// O Livro está no Kindle. `cover` diz se a miniatura da Capa foi junto.
    Sent {
        id: BookId,
        cover: bool,
    },
    SendSkipped {
        id: BookId,
    },
    SendFailed {
        id: BookId,
        error: Error,
    },
    /// O envio acabou. Com o Kindle ainda ligado, já é seguro desconectar.
    SendFinished {
        sent: usize,
        connected: bool,
    },
    /// O Livro está na pasta do Calibre. Se o Calibre já o adicionou, o app
    /// não sabe.
    CalibreSent {
        id: BookId,
    },
    CalibreFailed {
        id: BookId,
        error: Error,
    },
    CalibreFinished {
        sent: usize,
    },
    /// Um comando que não é de um Livro não pôde ser cumprido.
    Rejected {
        error: Error,
    },
    Settings {
        settings: Settings,
        /// A pasta onde os Livros são gravados: a escolhida ou a padrão.
        folder: PathBuf,
    },
    /// A escolha do Formato vale agora, mas não ficou guardada.
    SettingsNotSaved {
        error: Error,
    },
}

/// Uma pasta que daria vários Livros.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shelf {
    pub folder: PathBuf,
    /// Os nomes dos Livros, um por Fonte, na ordem em que entrariam na Fila.
    pub books: Vec<String>,
    /// O que a Junção deles seria.
    pub joined: ShelfJoin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShelfJoin {
    /// O nome com que o Livro apareceria no Kindle.
    pub name: String,
    /// Os Capítulos, em ordem de leitura, pela posição em [`Shelf::books`].
    /// A Capa é a do primeiro.
    pub chapters: Vec<usize>,
}

/// O que se sabe de um Livro antes de convertê-lo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Info {
    #[serde(flatten)]
    pub details: Details,
    /// O nome com que o Livro aparece no Kindle, feito dos dados acima.
    pub name: String,
    /// A chave da imagem da Fonte escolhida para a Capa.
    pub cover: Option<String>,
    /// Identifica o arquivo do usuário escolhido para a Capa.
    #[serde(rename = "ownCover")]
    pub own_cover: Option<String>,
    /// Identifica a capa achada na internet. Vale quando não há outra
    /// escolhida; sem nenhuma, a Capa é a primeira imagem.
    #[serde(rename = "webCover")]
    pub web_cover: Option<String>,
    /// As Fontes reunidas, em ordem; vazio quando o Livro não é uma Junção.
    pub parts: Vec<Part>,
}

/// Uma Fonte de uma Junção.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub id: BookId,
    pub name: String,
    pub source: PathBuf,
}

/// Um Livro que voltou à Fila quando uma Junção foi desfeita.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Restored {
    pub id: BookId,
    pub source: PathBuf,
    #[serde(flatten)]
    pub info: Info,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImageRef {
    /// O que [`Command::SetCover`] recebe.
    pub key: String,
    /// O caminho dentro da Fonte, para mostrar.
    pub name: String,
}

/// Se a página do Send to Kindle aceita o EPUB gerado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SendToKindle {
    Accepted,
    TooLarge,
}

/// O tamanho previsto de um EPUB, antes da conversão. É aproximado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Estimate {
    pub bytes: u64,
    /// Em quantos arquivos ele deve sair.
    pub parts: usize,
    /// Perto o bastante do limite para o erro da estimativa fazer diferença:
    /// `parts` é o maior número provável.
    pub unsure: bool,
}

impl Estimate {
    fn new(size: &book::Size, limit: u64) -> Self {
        let parts = |limit| {
            let cover = size.blocks.first().map_or(0, |block| block.bytes);
            split::plan(&size.blocks, split::budget(limit, cover)).len()
        };
        let (likely, worst) = (parts(limit), parts(limit / 10 * 9));
        Self {
            bytes: size.bytes,
            parts: worst,
            unsure: worst > likely,
        }
    }
}

/// Tudo o que muda as Páginas de um Livro: o tamanho previsto e o preview.
#[derive(PartialEq)]
struct PagesKey {
    source: Source,
    /// Um arquivo trocado no mesmo lugar é estimado de novo.
    modified: Option<SystemTime>,
    profile: &'static str,
    adjustments: Adjustments,
    direction: ReadingDirection,
    double_pages: DoublePages,
}

/// Limite por arquivo da página. Em milhões de bytes, a leitura mais cautelosa
/// de "200 MB".
const SEND_TO_KINDLE_LIMIT: u64 = 200 * 1000 * 1000;

/// `None` quando o Livro não é um EPUB. Se o tamanho não puder ser lido, o
/// Livro continua pronto e quem decide é a própria página.
fn send_to_kindle(files: &[PathBuf], format: Format, limit: u64) -> Option<SendToKindle> {
    (format == Format::Epub).then(|| {
        let too_large = |file: &PathBuf| file.metadata().is_ok_and(|m| m.len() > limit);
        if files.iter().any(too_large) {
            SendToKindle::TooLarge
        } else {
            SendToKindle::Accepted
        }
    })
}

/// A pergunta em aberto sobre um arquivo que já existe.
#[derive(Default)]
struct Question {
    id: Option<BookId>,
    answer: Option<(Choice, bool)>,
}

/// Os comandos podem chegar de várias threads: a Fila aceita mudanças enquanto
/// converte.
pub struct Core {
    folders: Folders,
    queue: Mutex<queue::Queue>,
    damaged: bool,
    question: Mutex<Question>,
    answered: Condvar,
    /// A vez de perguntar, entre a conversão e o envio.
    asking: Mutex<()>,
    /// Um envio ao Kindle de cada vez.
    sending: Mutex<()>,
    /// Uma entrega ao Calibre de cada vez.
    delivering: Mutex<()>,
    saving: Mutex<()>,
    /// Quem está estimando e quem espera a vez.
    estimating: parallel::Turns,
    /// As estimativas já feitas nesta sessão, para o aviso voltar na hora.
    estimates: Mutex<Vec<(PagesKey, Estimate)>>,
    previews: preview::Previews,
    /// Sem isto, o núcleo não sai para a internet.
    web: Option<Box<dyn Web>>,
    /// Sem isto, o núcleo não procura aparelhos.
    usb: Option<Box<dyn Usb>>,
    mtp: Option<Box<dyn Mtp>>,
    /// Os Livros com busca em andamento, que a conversão espera.
    searching: Mutex<HashMap<BookId, usize>>,
    /// Quantos Livros são convertidos ao mesmo tempo, no máximo.
    parallel: usize,
    /// O tamanho que nenhum arquivo EPUB pode passar.
    limit: u64,
}

/// Marca os Livros em busca até ela acabar, mesmo por um pânico.
struct Searching<'a> {
    core: &'a Core,
    ids: HashSet<BookId>,
}

impl<'a> Searching<'a> {
    fn new(core: &'a Core, ids: &[BookId]) -> Self {
        let ids: HashSet<BookId> = ids.iter().copied().collect();
        let mut searching = core.searching();
        for &id in &ids {
            *searching.entry(id).or_default() += 1;
        }
        drop(searching);
        Self { core, ids }
    }

    fn done(&mut self, id: BookId) {
        if !self.ids.remove(&id) {
            return;
        }
        let mut searching = self.core.searching();
        if let Some(count) = searching.get_mut(&id) {
            *count -= 1;
            if *count == 0 {
                searching.remove(&id);
            }
        }
    }
}

impl Drop for Searching<'_> {
    fn drop(&mut self) {
        for id in self.ids.clone() {
            self.done(id);
        }
    }
}

/// Libera a conversão do Livro e avisa que a Capa dele não muda mais.
fn finish(searching: &mut Searching, id: BookId, on_event: &mut dyn FnMut(Event)) {
    searching.done(id);
    on_event(Event::CoverSearch { id, active: false });
}

/// O que se procura para um Livro: o nome da série e o volume.
fn search_key(details: &Details) -> Option<(String, Option<u32>)> {
    Some((author::search_name(details)?, details.volume))
}

/// O que vale para todos os Livros de uma conversão.
struct Choices {
    profile: &'static Profile,
    destination: Destination,
    settings: Settings,
    /// A resposta dada para todos os conflitos. A trava também é a vez de
    /// perguntar.
    for_all: Mutex<Option<Choice>>,
}

/// A porcentagem da conversão inteira: a média dos Livros dela.
#[derive(Default)]
struct Overall {
    /// Os Livros que já começaram, cada um com a sua porcentagem.
    started: HashMap<BookId, u8>,
    last: Option<u8>,
}

impl Overall {
    fn set(&mut self, id: BookId, percent: u8) {
        self.started.insert(id, percent);
    }

    /// `waiting` são os Livros que ainda esperam a vez nesta conversão.
    fn report(&mut self, waiting: &[BookId], on_event: &mut dyn FnMut(Event)) {
        // Quem voltou para a espera conta de novo do começo.
        for id in waiting {
            self.started.remove(id);
        }
        let books = self.started.len() + waiting.len();
        if books < 2 {
            return;
        }
        let done: usize = self.started.values().map(|&p| usize::from(p)).sum();
        // Um Livro que entra no meio não faz a porcentagem voltar.
        let percent = ((done / books) as u8).max(self.last.unwrap_or(0));
        if self.last != Some(percent) {
            self.last = Some(percent);
            on_event(Event::Overall { percent });
        }
    }
}

/// O que chega de quem está convertendo.
enum Message {
    /// Com quem avisar que o evento foi entregue.
    Event(Box<Event>, mpsc::SyncSender<()>),
    Finished(BookId),
}

/// A ponta de um Livro em andamento. Ao sair de escopo, mesmo por um pânico,
/// libera a vaga dele.
struct Worker(mpsc::Sender<Message>, BookId);

impl Worker {
    /// Entrega o evento e espera ele ser tratado. Falha quando quem recebe os
    /// eventos já se foi: aí não há a quem avisar, e uma pergunta não fica
    /// esperando resposta.
    fn report(&self, event: Event) -> bool {
        let (delivered, wait) = mpsc::sync_channel(1);
        self.0
            .send(Message::Event(Box::new(event), delivered))
            .is_ok()
            && wait.recv().is_ok()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.0.send(Message::Finished(self.1));
    }
}

/// Libera a Fila se a conversão for interrompida por um pânico.
struct Run<'a>(&'a Core);

impl Drop for Run<'_> {
    fn drop(&mut self) {
        // No fim normal, `Queue::next` já a liberou, e outra conversão pode
        // ter começado desde então.
        if std::thread::panicking() {
            self.0.queue().abort();
        }
    }
}

impl Core {
    pub fn new(folders: Folders) -> Self {
        let (entries, damaged) = store::load(&folders.data);
        Self {
            folders,
            queue: Mutex::new(queue::Queue::restored(entries)),
            damaged,
            question: Mutex::default(),
            answered: Condvar::new(),
            asking: Mutex::default(),
            sending: Mutex::default(),
            delivering: Mutex::default(),
            saving: Mutex::default(),
            estimating: parallel::Turns::default(),
            estimates: Mutex::default(),
            previews: preview::Previews::default(),
            web: None,
            usb: None,
            mtp: None,
            searching: Mutex::default(),
            parallel: parallel::books(),
            limit: SEND_TO_KINDLE_LIMIT,
        }
    }

    /// Troca o limite de Livros convertidos ao mesmo tempo, que sem isto
    /// depende do processador.
    pub fn with_parallel_books(mut self, books: usize) -> Self {
        self.parallel = books.max(1);
        self
    }

    /// Troca o limite do Send to Kindle, em bytes: um EPUB maior sai em Partes.
    pub fn with_send_to_kindle_limit(mut self, bytes: u64) -> Self {
        self.limit = bytes;
        self
    }

    /// Deixa o núcleo procurar na internet a Capa e o autor que o arquivo não
    /// diz.
    pub fn with_web(mut self, web: impl Web + 'static) -> Self {
        self.web = Some(Box::new(web));
        self
    }

    /// Deixa o núcleo procurar um Kindle ligado por cabo.
    pub fn with_usb(mut self, usb: impl Usb + 'static) -> Self {
        self.usb = Some(Box::new(usb));
        self
    }

    /// Deixa o núcleo procurar também um Kindle que usa MTP (os mais novos).
    pub fn with_mtp(mut self, mtp: impl Mtp + 'static) -> Self {
        self.mtp = Some(Box::new(mtp));
        self
    }

    /// Completa o autor e a capa da internet dos Livros que esperam sem eles,
    /// avisando de quais a Capa ainda pode mudar.
    fn search_online(&self, ids: &[BookId], on_event: &mut dyn FnMut(Event)) {
        if self.web.is_none() || settings::load(&self.folders.data).skip_author_search {
            return;
        }
        let without_cover: Vec<BookId> = {
            let queue = self.queue();
            let waits = |id: &BookId| {
                queue.get(*id).is_some_and(|entry| {
                    entry.book.is_none()
                        && entry.web_cover.is_none()
                        && search_key(&entry.details).is_some()
                })
            };
            ids.iter().copied().filter(waits).collect()
        };
        for &id in &without_cover {
            on_event(Event::CoverSearch { id, active: true });
        }
        let mut finished = HashSet::new();
        self.look_up(ids, &mut |event| {
            if let Event::CoverSearch { id, .. } = event {
                finished.insert(id);
            }
            on_event(event);
        });
        // Sem resposta, a busca para no meio: os que faltavam acabam aqui.
        for id in without_cover {
            if !finished.contains(&id) {
                on_event(Event::CoverSearch { id, active: false });
            }
        }
    }

    /// Cada nome é procurado uma vez, e a falta de resposta encerra a busca.
    fn look_up(&self, ids: &[BookId], on_event: &mut dyn FnMut(Event)) {
        let Some(web) = &self.web else { return };
        let mut searching = Searching::new(self, ids);
        // O autor tirado do nome da Fonte dá lugar ao da obra reconhecida.
        let wants_author = |entry: &queue::Entry| {
            !entry.edited
                && (entry.details.author.is_empty()
                    || metadata::author_from_name(&entry.details, &entry.source))
        };
        let mut works = HashMap::new();
        let mut covers = Vec::new();
        // Os autores primeiro: as capas são downloads demorados.
        for &id in ids {
            let wanted = self
                .queue()
                .get(id)
                .filter(|entry| entry.book.is_none())
                .filter(|entry| wants_author(entry) || entry.web_cover.is_none())
                .and_then(|entry| search_key(&entry.details));
            let Some(key) = wanted else {
                finish(&mut searching, id, on_event);
                continue;
            };
            if !works.contains_key(&key.0) {
                let Ok(work) = author::find(web.as_ref(), &key.0) else {
                    return;
                };
                works.insert(key.0.clone(), work);
            }
            let Some(work) = works[&key.0].clone() else {
                finish(&mut searching, id, on_event);
                continue;
            };
            // O usuário pode ter mexido no Livro enquanto a resposta vinha.
            self.correct_if(id, on_event, |entry| {
                let changes = wants_author(entry) && entry.details.author != work.author;
                if changes {
                    entry.details.author = work.author.clone();
                }
                changes
            });
            match work.id {
                Some(number) => covers.push((id, key, number, work.titles)),
                None => searching.done(id),
            }
        }
        let mut images = HashMap::new();
        for (id, key, work, titles) in covers {
            let image = match images.entry((work, key.1)) {
                Entry::Occupied(found) => found.into_mut(),
                Entry::Vacant(slot) => {
                    let names: Vec<&str> = std::iter::once(&key.0)
                        .chain(&titles)
                        .map(String::as_str)
                        .collect();
                    let Ok(image) = cover::find(web.as_ref(), &names, work, key.1) else {
                        return;
                    };
                    // O que não abrir como imagem não serve.
                    slot.insert(image.filter(|image| page::thumbnail("Capa", image, None).is_ok()))
                }
            };
            if let Some(image) = image {
                self.correct_if(id, on_event, |entry| {
                    // A série ou o volume podem ter mudado no meio do download.
                    if entry.web_cover.is_some() || search_key(&entry.details) != Some(key) {
                        return false;
                    }
                    entry.web_cover = cover::store(&self.folders.data, image).ok();
                    entry.web_cover.is_some()
                });
            }
            finish(&mut searching, id, on_event);
        }
    }

    /// Executa um comando. A falha de um Livro chega como [`Event::Failed`].
    pub fn execute(&self, command: Command, mut on_event: impl FnMut(Event)) {
        match command {
            Command::Restore => self.restore(&mut on_event),
            Command::Add { sources, join } => {
                let sources = Source::group(sorted(sources))
                    .into_iter()
                    .flat_map(Source::unpack);
                let added = if join {
                    self.add_joined(sources.collect(), &mut on_event)
                } else {
                    let mut added = Vec::new();
                    for source in sources {
                        // Fora da trava: ler a Fonte pode demorar.
                        let details = Details::read(&source);
                        let (entry, saved) = self.change(|queue| queue.add(&source, details));
                        added.push(entry.id);
                        on_event(added_event(&entry));
                        report(saved, &mut on_event);
                    }
                    added
                };
                // Depois de todos aparecerem: a internet pode demorar.
                self.search_online(&added, &mut on_event);
            }
            Command::Remove { id } => {
                let (removed, saved) = self.change(|queue| queue.remove(id));
                if removed {
                    on_event(Event::Removed { id });
                }
                report(saved, &mut on_event);
            }
            Command::ClearDone => {
                let (ids, saved) = self.change(queue::Queue::clear_done);
                for id in ids {
                    on_event(Event::Removed { id });
                }
                report(saved, &mut on_event);
            }
            Command::Locate { id, sources } => {
                let Some(source) = Source::group(sources).into_iter().next() else {
                    return;
                };
                let details = Details::read(&source);
                let (located, saved) = self.change(|queue| queue.locate(id, &source, details));
                match located {
                    Some(queue::Located::Moved(entry)) => on_event(Event::Located {
                        id,
                        source: entry.source.path().to_path_buf(),
                        info: entry.info(),
                    }),
                    Some(queue::Located::Duplicate) => on_event(Event::Removed { id }),
                    None => {}
                }
                report(saved, &mut on_event);
                self.search_online(&[id], &mut on_event);
            }
            Command::Edit { id, details } => {
                let mut another = false;
                self.correct(id, &mut on_event, |entry| {
                    let before = search_key(&entry.details);
                    entry.details = details.cleaned(&entry.source);
                    entry.edited = true;
                    // Outra série ou outro volume têm outra capa.
                    another = search_key(&entry.details) != before;
                    if another {
                        entry.web_cover = None;
                    }
                });
                if another {
                    self.search_online(&[id], &mut on_event);
                }
            }
            Command::SetCover { id, cover } => self.set_cover(id, cover, &mut on_event),
            Command::Inspect { sources } => self.inspect(sources, &mut on_event),
            Command::Join { ids } => {
                if let Some(id) = self.join(&ids, &mut on_event) {
                    self.search_online(&[id], &mut on_event);
                }
            }
            Command::Reorder { id, parts } => {
                self.correct(id, &mut on_event, |entry| entry.reorder(&parts));
            }
            Command::Unjoin { id } => self.unjoin(id, &mut on_event),
            Command::SetKeepWhole {
                id,
                image,
                keep_whole,
            } => self.correct(id, &mut on_event, |entry| {
                if keep_whole {
                    entry.whole.insert(image);
                } else {
                    entry.whole.remove(&image);
                }
            }),
            Command::ListImages { id } => self.list_images(id, &mut on_event),
            Command::PreviewImage { id, image, session } => {
                self.preview_image(id, image, session, &mut on_event);
            }
            Command::MeasurePreview { id, session } => {
                self.measure_preview(id, session, &mut on_event);
            }
            Command::ClosePreview { session } => self.previews.close(session),
            Command::Thumbnail { id, cover } => self.thumbnail(id, cover, &mut on_event),
            Command::EstimateEpub { id } => self.estimate_epub(id, &mut on_event),
            Command::ConvertQueue { format } => {
                let ours = self.queue().run_pending(format, None);
                if ours {
                    self.run(&mut on_event);
                }
            }
            Command::ConvertSelected { ids, format } => {
                let ours = self.queue().run_pending(format, Some(&ids));
                if ours {
                    self.run(&mut on_event);
                }
            }
            Command::ConvertAnyway { id, format } => {
                if !self.queue().is_pending(id) {
                    return;
                }
                // Antes de entrar na conversão, para não chegar depois do início.
                on_event(Event::Waiting { id });
                let ours = self.queue().run_anyway(id, format);
                if ours {
                    self.run(&mut on_event);
                }
            }
            Command::LoadSettings => on_event(self.settings(settings::load(&self.folders.data))),
            Command::SetFormat { format } => on_event(self.set_format(format)),
            Command::SetReadingDirection { direction } => {
                on_event(self.choose(|settings| settings.reading_direction = direction));
            }
            Command::SetDoublePages { double_pages } => {
                on_event(self.choose(|settings| settings.double_pages = double_pages));
            }
            Command::SetAdjustments { adjustments } => {
                on_event(self.choose(|settings| settings.adjustments = adjustments));
            }
            Command::SetAuthorSearch { enabled } => {
                on_event(self.choose(|settings| settings.skip_author_search = !enabled));
            }
            Command::SetDestination { folder } => match self.set_destination(folder) {
                Ok(settings) => on_event(self.settings(settings)),
                Err(error) => on_event(Event::Rejected { error }),
            },
            Command::DetectKindle => on_event(Event::Kindle {
                connected: self.kindle_connected(),
            }),
            Command::SendByCable { ids } => self.send_by_cable(&ids, &mut on_event),
            Command::SetCalibreFolder { folder } => match self.set_calibre_folder(folder) {
                Ok(settings) => on_event(self.settings(settings)),
                Err(error) => on_event(Event::Rejected { error }),
            },
            Command::SendToCalibre { ids } => self.send_to_calibre(&ids, &mut on_event),
            Command::ResolveConflict {
                id,
                choice,
                apply_to_all,
            } => self.answer(id, choice, apply_to_all),
            Command::ListProfiles => on_event(self.profiles()),
            Command::SelectProfile { id } => on_event(match self.select_profile(id) {
                Ok(()) => self.profiles(),
                Err(error) => Event::Rejected { error },
            }),
        }
    }

    fn correct(
        &self,
        id: BookId,
        on_event: &mut dyn FnMut(Event),
        change: impl FnOnce(&mut queue::Entry),
    ) {
        self.correct_if(id, on_event, |entry| {
            change(entry);
            true
        });
    }

    /// Como [`Self::correct`], mas só avisa se `change` disser que mudou algo.
    fn correct_if(
        &self,
        id: BookId,
        on_event: &mut dyn FnMut(Event),
        change: impl FnOnce(&mut queue::Entry) -> bool,
    ) {
        let mut changed = false;
        let (entry, saved) =
            self.change(|queue| queue.correct(id, |entry| changed = change(entry)));
        if let Some(entry) = entry.filter(|_| changed) {
            on_event(Event::Edited {
                id,
                info: entry.info(),
            });
        }
        report(saved, on_event);
    }

    fn set_cover(&self, id: BookId, choice: CoverChoice, on_event: &mut dyn FnMut(Event)) {
        match choice {
            CoverChoice::Automatic => self.correct(id, on_event, |entry| {
                (entry.cover, entry.own_cover) = (None, None);
            }),
            CoverChoice::Page { image } => self.correct(id, on_event, |entry| {
                (entry.cover, entry.own_cover) = (Some(image), None);
            }),
            CoverChoice::File { path } => {
                let image = fs::read(&path)
                    .ok()
                    .filter(|image| page::thumbnail("Capa", image, None).is_ok());
                let Some(image) = image else {
                    let name = path.file_name().unwrap_or_default();
                    let name = name.to_string_lossy().into_owned();
                    let error = Error::UnsupportedImage { name };
                    return on_event(Event::Rejected { error });
                };
                let mut failed = None;
                self.correct_if(id, on_event, |entry| {
                    match cover::store(&self.folders.data, &image) {
                        Ok(name) => (entry.cover, entry.own_cover) = (None, Some(name)),
                        Err(error) => failed = Some(error),
                    }
                    failed.is_none()
                });
                if let Some(error) = failed {
                    on_event(Event::Rejected { error });
                }
            }
        }
    }

    /// A Junção dos Livros pedidos; `None` se não há o que juntar.
    fn join(&self, ids: &[BookId], on_event: &mut dyn FnMut(Event)) -> Option<BookId> {
        let (joined, saved) = self.change(|queue| queue.join(ids));
        let id = joined.map(|(entry, replaces)| {
            let id = entry.id;
            on_event(joined_event(entry, replaces));
            id
        });
        report(saved, on_event);
        id
    }

    /// Põe as Fontes na Fila já como um Livro só: quem ouve não vê os Livros
    /// separados antes da Junção, e uma conversão não os pega no meio. Devolve
    /// o que entrou.
    fn add_joined(&self, sources: Vec<Source>, on_event: &mut dyn FnMut(Event)) -> Vec<BookId> {
        // Fora da trava: ler as Fontes pode demorar.
        let read: Vec<_> = sources
            .into_iter()
            .map(|source| {
                let details = Details::read(&source);
                (source, details)
            })
            .collect();
        let ((entries, joined), saved) = self.change(|queue| {
            let entries: Vec<_> = read
                .into_iter()
                .map(|(source, details)| queue.add(&source, details))
                .collect();
            let ids: Vec<BookId> = entries.iter().map(|entry| entry.id).collect();
            (entries, queue.join(&ids))
        });
        let added = match joined {
            Some((entry, replaces)) => {
                let id = entry.id;
                on_event(joined_event(entry, replaces));
                vec![id]
            }
            // Com um Livro só não há o que juntar.
            None => entries
                .iter()
                .map(|entry| {
                    on_event(added_event(entry));
                    entry.id
                })
                .collect(),
        };
        report(saved, on_event);
        added
    }

    fn inspect(&self, sources: Vec<PathBuf>, on_event: &mut dyn FnMut(Event)) {
        let mut folders = Vec::new();
        let mut covers = Vec::new();
        for path in sorted(sources) {
            if !path.is_dir() {
                continue;
            }
            let sources = Source::Path(path.clone()).unpack();
            if sources.len() < 2 {
                continue;
            }
            // Os ids só distinguem as Fontes entre si: nada entra na Fila.
            let parts: Vec<source::Part> = (0..)
                .zip(&sources)
                .map(|(id, source)| {
                    queue::Entry::waiting(id, source.clone(), Details::read(source))
                })
                .flat_map(|entry| entry.parts())
                .collect();
            let mut joined = parts.clone();
            queue::reading_order(&mut joined, |part| &part.source);
            folders.push(Shelf {
                folder: path.clone(),
                books: parts.iter().map(|part| part.details.name()).collect(),
                joined: ShelfJoin {
                    name: Details::joined(&joined).name(),
                    chapters: joined.iter().map(|part| part.id as usize).collect(),
                },
            });
            covers.push((path, sources));
        }
        on_event(Event::Inspected { folders });
        // Os nomes já estão na tela: as imagens chegam uma a uma.
        let direction = settings::load(&self.folders.data).reading_direction;
        for (folder, sources) in covers {
            for (book, source) in sources.iter().enumerate() {
                let jpeg = preview(|| page_thumbnail(&mut Pages::open(source)?, 0, direction));
                on_event(Event::ShelfCover {
                    folder: folder.clone(),
                    book,
                    jpeg: jpeg.ok().map(|jpeg| BASE64.encode(jpeg)),
                });
            }
        }
    }

    fn unjoin(&self, id: BookId, on_event: &mut dyn FnMut(Event)) {
        let (entries, saved) = self.change(|queue| queue.unjoin(id));
        if let Some(entries) = entries {
            let books = entries.iter().map(|entry| Restored {
                id: entry.id,
                source: entry.source.path().to_path_buf(),
                info: entry.info(),
            });
            on_event(Event::Unjoined {
                id,
                books: books.collect(),
            });
            // Agora dá para dizer qual Fonte sumiu e localizá-la.
            for entry in entries.iter().filter(|e| !e.source.exists()) {
                on_event(Event::Failed {
                    id: entry.id,
                    error: Error::SourceNotFound,
                });
            }
        }
        report(saved, on_event);
    }

    fn list_images(&self, id: BookId, on_event: &mut dyn FnMut(Event)) {
        let Some(source) = self.queue().get(id).map(|e| e.source.clone()) else {
            return;
        };
        on_event(match preview(|| Pages::open(&source)) {
            Ok(pages) => Event::Images {
                id,
                images: (0..pages.len())
                    .map(|i| {
                        let (key, name) = pages.key(i);
                        ImageRef { key, name }
                    })
                    .collect(),
            },
            Err(error) => Event::PreviewFailed {
                id,
                cover: None,
                error,
            },
        });
    }

    fn thumbnail(&self, id: BookId, asked: Option<CoverChoice>, on_event: &mut dyn FnMut(Event)) {
        let Some(entry) = self.queue().get(id).cloned() else {
            return;
        };
        let direction = settings::load(&self.folders.data).reading_direction;
        let copy = |name: &str| fs::read(cover::path(&self.folders.data, name)).ok();
        let jpeg = preview(|| {
            let (external, image) = match &asked {
                None => (entry.external_cover().and_then(copy), entry.cover.as_ref()),
                Some(CoverChoice::Automatic) => (entry.web_cover.as_deref().and_then(copy), None),
                Some(CoverChoice::Page { image }) => (None, Some(image)),
                Some(CoverChoice::File { path }) => {
                    let data = fs::read(path).map_err(|_| Error::SourceNotFound)?;
                    (Some(data), None)
                }
            };
            if let Some(data) = external {
                return page::thumbnail("Capa", &data, None);
            }
            let mut pages = Pages::open(&entry.source)?;
            let found = image.and_then(|key| (0..pages.len()).find(|&i| pages.key(i).0 == *key));
            // Uma Capa que saiu da Fonte dá lugar à primeira, como na conversão.
            if matches!(asked, Some(CoverChoice::Page { .. })) && found.is_none() {
                return Err(Error::SourceNotFound);
            }
            page_thumbnail(&mut pages, found.unwrap_or(0), direction)
        });
        on_event(match jpeg {
            Ok(jpeg) => Event::Thumbnail {
                id,
                cover: asked,
                jpeg: BASE64.encode(jpeg),
            },
            Err(error) => Event::PreviewFailed {
                id,
                cover: asked,
                error,
            },
        });
    }

    fn estimate_epub(&self, id: BookId, on_event: &mut dyn FnMut(Event)) {
        let entry = self.queue().get(id).filter(|e| e.book.is_none()).cloned();
        let Some(entry) = entry else {
            return on_event(Event::EpubEstimate { id, estimate: None });
        };
        let (profile, key) = self.pages_key(entry.source);
        // Sem esperar a vez: quem já tem resposta não fica atrás das outras.
        let mut estimate = self.estimated(&key);
        if estimate.is_none() {
            let size = parallel::size(&key.source);
            let _turn = self.estimating.wait(size, self.parallel);
            // O mesmo pedido pode ter sido respondido enquanto este esperava.
            estimate = self.estimated(&key);
            if estimate.is_none() {
                let options = book::Options {
                    profile,
                    adjustments: key.adjustments,
                    format: Format::Epub,
                    direction: key.direction,
                    double_pages: key.double_pages,
                    skip_corrupt: true,
                };
                // Uma falha não é guardada: a próxima vez tenta de novo.
                estimate = preview(|| book::estimate_epub(&key.source, &options))
                    .ok()
                    .map(|size| Estimate::new(&size, self.limit));
                if let Some(estimate) = estimate {
                    self.estimates().push((key, estimate));
                }
            }
        }
        on_event(Event::EpubEstimate { id, estimate });
    }

    /// O Perfil escolhido e o que identifica as Páginas da Fonte agora.
    fn pages_key(&self, source: Source) -> (&'static Profile, PagesKey) {
        let settings = settings::load(&self.folders.data);
        let profile = self.selected_profile();
        let key = PagesKey {
            profile: profile.id,
            adjustments: settings.adjustments,
            direction: settings.reading_direction,
            double_pages: settings.double_pages,
            modified: source.path().metadata().and_then(|m| m.modified()).ok(),
            source,
        };
        (profile, key)
    }

    fn estimated(&self, key: &PagesKey) -> Option<Estimate> {
        let estimates = self.estimates();
        let found = estimates.iter().find(|(made, _)| made == key);
        found.map(|&(_, estimate)| estimate)
    }

    fn estimates(&self) -> MutexGuard<'_, Vec<(PagesKey, Estimate)>> {
        self.estimates
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn restore(&self, on_event: &mut dyn FnMut(Event)) {
        let entries = {
            let queue = self.queue();
            // Durante uma conversão, o que está no disco não é sobra.
            if !queue.is_running() {
                // A pasta escolhida e a do Calibre também podem ter ficado com
                // uma sobra.
                let destination = self.destination().dir;
                let calibre = settings::load(&self.folders.data).calibre_folder;
                let mut folders = vec![self.folders.books.as_path(), &destination];
                folders.extend(calibre.as_deref());
                book::remove_leftovers(&self.folders.work, &folders);
            }
            queue.entries().to_vec()
        };
        if self.damaged {
            on_event(Event::SavedDataDamaged);
        }
        for entry in entries {
            let (id, info) = (entry.id, entry.info());
            // A Fonte pode ter sumido, ou voltado, desde a última sessão.
            let error = match entry.error {
                _ if entry.book.is_none() && !entry.source.exists() => Some(Error::SourceNotFound),
                Some(Error::SourceNotFound) => None,
                error => error,
            };
            on_event(Event::Added {
                id,
                source: entry.source.path().to_path_buf(),
                info,
            });
            if let Some(book) = entry.book {
                on_event(Event::Completed {
                    id,
                    book,
                    book_parts: entry.book_parts,
                    missing: entry.missing,
                    send_to_kindle: entry.send_to_kindle,
                });
            } else if let Some(error) = error {
                on_event(Event::Failed { id, error });
            }
        }
    }

    /// Muda a Fila e grava, sem deixar outra mudança entrar no meio.
    fn change<T>(&self, change: impl FnOnce(&mut queue::Queue) -> T) -> (T, Result<(), Error>) {
        let mut queue = self.queue();
        let result = change(&mut queue);
        let saved = store::save(&self.folders.data, queue.entries());
        // Com dados estragados, não se sabe quais cópias ainda têm dono.
        if saved.is_ok() && !self.damaged {
            cover::sweep(&self.folders.data, queue.entries());
        }
        (result, saved)
    }

    /// Grava uma mudança nas configurações e devolve como ficaram.
    fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> (Settings, Result<(), Error>) {
        // Uma gravação de cada vez, para uma não desfazer a outra.
        let _saving = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        let mut settings = settings::load(&self.folders.data);
        change(&mut settings);
        let saved = settings::save(&self.folders.data, &settings);
        (settings, saved)
    }

    fn set_format(&self, format: Format) -> Event {
        match self.update_settings(|settings| settings.format = format) {
            (settings, Ok(())) => self.settings(settings),
            (_, Err(error)) => Event::SettingsNotSaved { error },
        }
    }

    /// Para as escolhas que a conversão lê do disco: sem gravar, não valem.
    fn choose(&self, change: impl FnOnce(&mut Settings)) -> Event {
        match self.update_settings(change) {
            (settings, Ok(())) => self.settings(settings),
            (_, Err(error)) => Event::Rejected { error },
        }
    }

    /// Converte os Livros da conversão aberta na Fila, até acabarem.
    fn run(&self, on_event: &mut dyn FnMut(Event)) {
        let _run = Run(self);
        // As mesmas escolhas para a Fila inteira.
        let settings = settings::load(&self.folders.data);
        let choices = Choices {
            profile: self.selected_profile(),
            // Lida uma vez: mudar a pasta no meio não divide a conversão.
            destination: self.destination(),
            settings,
            for_all: Mutex::new(None),
        };
        thread::scope(|scope| {
            // Os eventos saem todos daqui, um de cada vez; quem converte espera
            // o seu ser entregue. O canal nasce aqui para se fechar também num
            // pânico, e ninguém ficar esperando.
            let (sender, messages) = mpsc::channel();
            // Os Livros em andamento e a memória que se espera de cada um.
            let mut active: HashMap<BookId, u64> = HashMap::new();
            let budget = parallel::memory_budget();
            // A memória do próximo, para não reler a Fonte a cada volta.
            let mut measured: Option<(BookId, u64)> = None;
            let mut overall = Overall::default();
            loop {
                while active.len() < self.parallel {
                    let busy: Vec<BookId> = active.keys().copied().collect();
                    let pick = {
                        let mut queue = self.queue();
                        // A busca da Capa é esperada, para o Livro não sair
                        // sem ela.
                        let searching = self.searching();
                        queue.candidate(|id| searching.contains_key(&id), &busy)
                    };
                    let (id, source) = match pick {
                        queue::Pick::Book(id, source) => (id, source),
                        queue::Pick::Wait => break,
                        queue::Pick::Over => return,
                    };
                    let memory = match measured {
                        Some((of, memory)) if of == id => memory,
                        _ => parallel::memory(&source),
                    };
                    measured = Some((id, memory));
                    // Um Livro sozinho sempre cabe.
                    let used: u64 = active.values().sum();
                    if !active.is_empty() && used.saturating_add(memory) > budget {
                        break;
                    }
                    let Some(next) = self.queue().start(id) else {
                        continue;
                    };
                    active.insert(id, memory);
                    on_event(Event::Started { id });
                    overall.set(id, 0);
                    overall.report(&self.queue().waiting_in_run(), on_event);
                    let (worker, choices) = (Worker(sender.clone(), id), &choices);
                    scope.spawn(move || {
                        self.make_one(next, choices, &mut |event| {
                            let asked = match &event {
                                Event::Conflict { id, .. } => Some(*id),
                                _ => None,
                            };
                            if !worker.report(event)
                                && let Some(id) = asked
                            {
                                self.answer(id, Choice::Skip, false);
                            }
                        });
                    });
                }
                // A espera tem fim para ver o que muda sem avisar: a busca de
                // uma Capa que acabou, um Livro que entrou na conversão.
                match messages.recv_timeout(Duration::from_millis(50)) {
                    Ok(Message::Event(event, delivered)) => {
                        let progress = match &*event {
                            Event::Progress { id, percent, .. } => Some((*id, *percent)),
                            _ => None,
                        };
                        on_event(*event);
                        if let Some((id, percent)) = progress {
                            // Os 100 de um Livro só contam quando ele termina.
                            overall.set(id, percent.min(99));
                            overall.report(&self.queue().waiting_in_run(), on_event);
                        }
                        let _ = delivered.send(());
                    }
                    Ok(Message::Finished(id)) => {
                        active.remove(&id);
                        overall.set(id, 100);
                        overall.report(&self.queue().waiting_in_run(), on_event);
                    }
                    Err(_) => {}
                }
            }
        });
    }

    /// Converte um Livro e guarda como ele ficou.
    fn make_one(&self, next: queue::Next, choices: &Choices, on_event: &mut dyn FnMut(Event)) {
        let id = next.id;
        let settings = &choices.settings;
        let options = book::Options {
            profile: choices.profile,
            adjustments: settings.adjustments,
            format: next.format,
            direction: settings.reading_direction,
            double_pages: settings.double_pages,
            skip_corrupt: next.skip_corrupt,
        };
        let result = self
            .convert(&next, &options, choices, on_event)
            .map(|made| {
                made.map(|book::Made { files, missing }| queue::Done {
                    send_to_kindle: send_to_kindle(&files, next.format, self.limit),
                    book: files[0].clone(),
                    book_parts: if files.len() > 1 { files } else { Vec::new() },
                    missing,
                })
            });
        let ((), saved) = self.change(|queue| queue.finish(id, &result));
        on_event(match result {
            Ok(Some(queue::Done {
                book,
                book_parts,
                missing,
                send_to_kindle,
            })) => Event::Completed {
                id,
                book,
                book_parts,
                missing,
                send_to_kindle,
            },
            Ok(None) => Event::Skipped { id },
            Err(error) => Event::Failed { id, error },
        });
        report(saved, on_event);
    }

    fn convert(
        &self,
        next: &queue::Next,
        options: &book::Options,
        choices: &Choices,
        on_event: &mut dyn FnMut(Event),
    ) -> Result<Option<book::Made>, Error> {
        let id = next.id;
        // O progresso e a pergunta usam o mesmo destino dos eventos.
        let on_event = std::cell::RefCell::new(on_event);
        let external_cover = next
            .external_cover
            .as_deref()
            .map(|name| cover::path(&self.folders.data, name));
        // Um pânico ao ler uma Fonte estranha é falha só deste Livro.
        catch_unwind(AssertUnwindSafe(|| {
            book::make(
                &self.folders,
                &converter::KindlingMobi,
                &choices.destination,
                &book::Book {
                    source: &next.source,
                    details: &next.details,
                    cover: next.cover.as_deref(),
                    external_cover: external_cover.as_deref(),
                    whole: &next.whole,
                },
                options,
                self.limit,
                &mut |stage, percent| {
                    (on_event.borrow_mut())(Event::Progress { id, stage, percent })
                },
                &mut |book| {
                    // Uma pergunta de cada vez, e a resposta "para todos" vale
                    // para quem estava esperando a vez de perguntar.
                    let mut for_all = choices
                        .for_all
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    for_all.unwrap_or_else(|| {
                        let (choice, apply_to_all) = self.ask(
                            id,
                            Event::Conflict {
                                id,
                                book: book.to_path_buf(),
                            },
                            &mut **on_event.borrow_mut(),
                        );
                        if apply_to_all {
                            *for_all = Some(choice);
                        }
                        choice
                    })
                },
            )
        }))
        .unwrap_or_else(|panic| {
            Err(Error::Converter {
                detail: converter::panic_message(&*panic),
            })
        })
    }

    fn answer(&self, id: BookId, choice: Choice, apply_to_all: bool) {
        let mut question = self.question();
        // Uma resposta atrasada, de outra pergunta, não vale.
        if question.id == Some(id) {
            question.answer = Some((choice, apply_to_all));
            self.answered.notify_all();
        }
    }

    /// Faz a pergunta e espera a resposta.
    fn ask(&self, id: BookId, event: Event, on_event: &mut dyn FnMut(Event)) -> (Choice, bool) {
        let _asking = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        *self.question() = Question {
            id: Some(id),
            answer: None,
        };
        // Sem a trava: a resposta pode vir de dentro deste aviso.
        on_event(event);
        let mut question = self
            .answered
            .wait_while(self.question(), |q| q.answer.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        question.id = None;
        question.answer.take().unwrap_or((Choice::Skip, false))
    }

    fn drive(&self) -> Option<Drive<'_>> {
        Drive::find(self.usb.as_deref()?)
    }

    /// Se há um Kindle no cabo, sem abrir uma conversa com o MTP.
    fn kindle_connected(&self) -> bool {
        self.drive().is_some() || self.mtp.as_deref().is_some_and(mtp::connected)
    }

    /// A unidade USB vem antes: é a que não depende de mais ninguém.
    fn kindle(&self) -> Result<Box<dyn Kindle + '_>, Error> {
        if let Some(drive) = self.drive() {
            return Ok(Box::new(drive));
        }
        let mtp = self.mtp.as_deref().ok_or(Error::NoKindle)?;
        Ok(Box::new(mtp::Device::open(mtp)?))
    }

    fn send_by_cable(&self, ids: &[BookId], on_event: &mut dyn FnMut(Event)) {
        let _sending = self.sending.lock().unwrap_or_else(PoisonError::into_inner);
        let books: Vec<(BookId, PathBuf)> = {
            let queue = self.queue();
            let kindle_format = |book: &Path| {
                book.extension().is_some_and(|extension| {
                    extension.eq_ignore_ascii_case(Format::Mobi.extension())
                        || extension.eq_ignore_ascii_case(Format::Azw3.extension())
                })
            };
            ids.iter()
                .filter_map(|&id| Some((id, queue.get(id)?.book.clone()?)))
                .filter(|(_, book)| kindle_format(book))
                .collect()
        };
        let mut kindle = match self.kindle() {
            Ok(kindle) => kindle,
            Err(error) => return on_event(Event::Rejected { error }),
        };
        kindle.remove_leftovers();
        let (mut for_all, mut sent) = (None, 0);
        for (id, book) in books {
            if !kindle.refresh() {
                on_event(Event::SendFailed {
                    id,
                    error: Error::DeviceDisconnected,
                });
                continue;
            }
            let total = book.metadata().map_or(0, |m| m.len());
            on_event(Event::Sending { id, done: 0, total });
            // A pergunta e o progresso usam o mesmo destino dos eventos.
            let events = std::cell::RefCell::new(&mut *on_event);
            let result = device::send(
                &mut *kindle,
                &book,
                for_all,
                &mut |existing| {
                    let question = Event::DeviceConflict {
                        id,
                        book: existing.to_path_buf(),
                    };
                    let (choice, apply_to_all) = self.ask(id, question, &mut **events.borrow_mut());
                    if apply_to_all {
                        for_all = Some(choice);
                    }
                    choice
                },
                &mut |done, total| (events.borrow_mut())(Event::Sending { id, done, total }),
            );
            on_event(match result {
                Ok(Some(_)) => {
                    sent += 1;
                    let cover = converter::thumbnail(&book).is_some_and(|(name, image)| {
                        kindle.install_thumbnail(&name, &image).is_ok()
                    });
                    Event::Sent { id, cover }
                }
                Ok(None) => Event::SendSkipped { id },
                Err(error) => Event::SendFailed { id, error },
            });
        }
        let connected = kindle.refresh();
        // Fecha a conversa MTP antes de dizer que já pode desconectar.
        drop(kindle);
        on_event(Event::SendFinished { sent, connected });
    }

    fn destination(&self) -> Destination {
        self.destination_for(settings::load(&self.folders.data).destination)
    }

    fn destination_for(&self, chosen: Option<PathBuf>) -> Destination {
        match chosen {
            Some(dir) => Destination { dir, create: false },
            None => Destination {
                dir: self.folders.books.clone(),
                create: true,
            },
        }
    }

    fn settings(&self, settings: Settings) -> Event {
        Event::Settings {
            folder: self.destination_for(settings.destination.clone()).dir,
            settings,
        }
    }

    fn set_destination(&self, folder: Option<PathBuf>) -> Result<Settings, Error> {
        if let Some(folder) = &folder {
            destination::check(folder)?;
        }
        let _saving = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        let mut settings = settings::load(&self.folders.data);
        let chosen = self.destination_for(folder.clone()).dir;
        if let Some(watched) = &settings.calibre_folder
            && calibre::same_folder(&chosen, watched)
        {
            return Err(Error::CalibreFolderIsDestination);
        }
        settings.destination = folder;
        settings::save(&self.folders.data, &settings)?;
        Ok(settings)
    }

    fn set_calibre_folder(&self, folder: Option<PathBuf>) -> Result<Settings, Error> {
        if let Some(folder) = &folder {
            destination::check(folder)?;
        }
        let _saving = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        let mut settings = settings::load(&self.folders.data);
        if let Some(folder) = &folder
            && calibre::same_folder(
                folder,
                &self.destination_for(settings.destination.clone()).dir,
            )
        {
            return Err(Error::CalibreFolderIsDestination);
        }
        settings.calibre_folder = folder;
        settings::save(&self.folders.data, &settings)?;
        Ok(settings)
    }

    fn send_to_calibre(&self, ids: &[BookId], on_event: &mut dyn FnMut(Event)) {
        let _delivering = self
            .delivering
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(folder) = settings::load(&self.folders.data).calibre_folder else {
            return on_event(Event::Rejected {
                error: Error::NoCalibreFolder,
            });
        };
        let books: Vec<(BookId, Vec<PathBuf>)> = {
            let queue = self.queue();
            ids.iter()
                .filter_map(|&id| {
                    let entry = queue.get(id)?;
                    let book = entry.book.clone()?;
                    let files = if entry.book_parts.is_empty() {
                        vec![book]
                    } else {
                        entry.book_parts.clone()
                    };
                    Some((id, files))
                })
                .collect()
        };
        destination::remove_temporaries(&folder);
        let mut sent = 0;
        for (id, files) in books {
            on_event(match calibre::deliver(&files, &folder) {
                Ok(()) => {
                    sent += 1;
                    Event::CalibreSent { id }
                }
                Err(error) => Event::CalibreFailed { id, error },
            });
        }
        on_event(Event::CalibreFinished { sent });
    }

    fn searching(&self) -> MutexGuard<'_, HashMap<BookId, usize>> {
        self.searching
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn question(&self) -> MutexGuard<'_, Question> {
        self.question.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn queue(&self) -> MutexGuard<'_, queue::Queue> {
        // A trava nunca cobre código que pode falhar no meio de uma mudança.
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Um Perfil que deixou de existir vale como o padrão.
    fn selected_profile(&self) -> &'static Profile {
        profile::find(&settings::load(&self.folders.data).profile).unwrap_or_else(profile::default)
    }

    fn profiles(&self) -> Event {
        Event::Profiles {
            profiles: profile::PROFILES.to_vec(),
            selected: self.selected_profile().id.into(),
        }
    }

    fn select_profile(&self, id: String) -> Result<(), Error> {
        if profile::find(&id).is_none() {
            return Err(Error::UnknownProfile { name: id });
        }
        self.update_settings(|settings| settings.profile = id).1
    }
}

/// Um pânico ao ler uma Fonte estranha é falha só desta prévia.
/// A miniatura de uma imagem da Fonte como ficaria de Capa.
fn page_thumbnail(
    pages: &mut Pages,
    page: usize,
    direction: ReadingDirection,
) -> Result<Vec<u8>, Error> {
    // Uma Fonte sem imagens não tem o que mostrar.
    if pages.len() == 0 {
        return Err(Error::SourceNotFound);
    }
    let (name, data) = pages.read(page)?;
    // Só a imagem em paisagem pede saber como é o resto do livro.
    let whole = page::is_landscape(&data) && book::is_landscape_book(pages);
    page::thumbnail(&name, &data, (!whole).then_some(direction))
}

fn added_event(entry: &queue::Entry) -> Event {
    Event::Added {
        id: entry.id,
        source: entry.source.path().to_path_buf(),
        info: entry.info(),
    }
}

fn joined_event(entry: queue::Entry, replaces: Vec<BookId>) -> Event {
    Event::Joined {
        id: entry.id,
        replaces,
        source: entry.source.path().to_path_buf(),
        info: entry.info(),
    }
}

/// Os caminhos de um gesto em ordem natural.
fn sorted(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.sort_by(|a, b| natural::compare_paths(&a.to_string_lossy(), &b.to_string_lossy()));
    paths
}

fn preview<T>(read: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    catch_unwind(AssertUnwindSafe(read)).unwrap_or(Err(Error::UnsupportedSource))
}

fn report(saved: Result<(), Error>, on_event: &mut dyn FnMut(Event)) {
    if let Err(error) = saved {
        on_event(Event::NotSaved { error });
    }
}
