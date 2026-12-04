//! Дерево меню, построенное из `docs/inventory.md` (M0).
//! Каждый пункт — со ссылкой `файл:строка` на исходник (ref/7zip).
//!
//! Динамические части (как в оригинале):
//! - File: shell-глаголы сверху (ContextMenu.cpp:585-1150), только при
//!   выделении (ContextMenu.cpp:607-610); super-mode пункты (MyLoadMenu.cpp:610-727).
//! - View: Time-попап с датой и примерами времени (MyLoadMenu.cpp:443-505).
//! - Favorites: 10 закладок + 10 быстрых папок (MyLoadMenu.cpp:508-555).

use crate::fs::{self, TimeLevel};
use crate::model::Prefs;

// ─────────────────────────── Команды (IDM_*, resource.h) ───────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cmd {
    // File (resource.h:42-69)
    Open,
    OpenInside,
    OpenInsideOne,
    OpenInsideParser,
    OpenOutside,
    FileView,
    FileEdit,
    Rename,
    CopyTo,
    MoveTo,
    Delete,
    Split,
    Combine,
    Properties,
    Comment,
    Crc32,
    Crc64,
    Xxh64,
    Md5,
    Sha1,
    Sha256,
    Sha384,
    Sha512,
    Sha3_256,
    Blake2sp,
    HashAll,
    Diff,
    CreateFolder,
    CreateFile,
    Link,
    AltStreams,
    Exit,
    // Версионный контроль (resource.h:63-66, MyLoadMenu.cpp:573-580)
    VerEdit,
    VerCommit,
    VerRevert,
    VerDiff,
    // Shell-глаголы (ContextMenu.cpp:273-283) — интеграция в shell:
    // присутствуют, но серые/нефункциональные (ТЗ, «Скоуп»).
    VerbOpen,
    VerbOpenAs(&'static str),
    VerbExtract,
    VerbExtractHere,
    VerbExtractTo,
    VerbTest,
    VerbCompress,
    VerbCompressEmail,
    VerbCompressTo7z,
    VerbCompressTo7zEmail,
    VerbCompressToZip,
    VerbCompressToZipEmail,
    VerbHash(&'static str), // CRC-32 … *, ContextMenu.cpp:296-308
    VerbHashSha256File,
    VerbHashTest,
    // Edit (resource.h:71-77)
    SelectAll,
    DeselectAll,
    InvertSelection,
    Select,
    Deselect,
    SelectByType,
    DeselectByType,
    // View (resource.h:79-108)
    ViewLargeIcons,
    ViewSmallIcons,
    ViewList,
    ViewDetails,
    SortByName,
    SortByType,
    SortByDate,
    SortBySize,
    SortNone,
    FlatView,
    TwoPanels,
    TimeLevel(usize),
    TimeUtc,
    ToolbarArchive,
    ToolbarStandard,
    ToolbarLargeButtons,
    ToolbarShowText,
    OpenRootFolder,
    OpenParentFolder,
    FoldersHistory,
    Refresh,
    AutoRefresh,
    // Favorites (MyLoadMenu.cpp:27-28, 515-546)
    SetBookmark(u8),
    OpenBookmark(u8),
    // Tools (resource.h:113-116)
    Options,
    Benchmark,
    #[allow(dead_code)] // M4: диалог Benchmark, показ при super-mode
    Benchmark2,
    TempDir,
    // Help (resource.h:118-119)
    HelpContents,
    About,
    // Dev-пункт проверки вёрстки прогресс-диалога (решение 2026-11-22, NOTES.md)
    ProgressTest,
    /// UI-внутренняя: закрыть контекстное меню списка (ПКМ). Не из .rc.
    Dismiss,
}

// ─────────────────────────── Узлы дерева ───────────────────────────

#[derive(Debug, Clone)]
pub struct Item {
    pub text: String,
    /// Акселератор после «\t» (Ctrl+X, F2, …).
    pub accel: Option<String>,
    /// Mnemonic-символ (подчёркнутая буква) — M5.
    #[allow(dead_code)]
    pub mnemonic: Option<char>,
    pub cmd: Cmd,
    pub enabled: bool,
    /// Галочка (MFS_CHECKED) или radio.
    pub checked: bool,
    pub radio: bool,
    /// Пометка портирования (рисуется в столбце галочек) — 2026-11-24.
    pub marker: Marker,
}

/// Пометка пункта меню: контроль портирования (2026-11-24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    /// Функция реально работает — без пометки.
    None,
    /// Фейк/заглушка — «✗»: ещё не портировано (пункт кликабелен).
    Fake,
    /// Нет на текущей платформе — «•», пункт неактивен.
    NoPlatform,
}

/// Команды, которые уже реально работают (без «✗»). Всё остальное —
/// заглушки («(UI only)», серые Verb*, статус-строки) до портирования
/// на консольный 7z.
pub fn cmd_real(cmd: &Cmd) -> bool {
    use Cmd::*;
    matches!(
        cmd,
        Open | OpenInside
            | OpenInsideOne
            | OpenInsideParser
            | OpenOutside
            | FileView
            | FileEdit
            | Rename
            | CopyTo
            | MoveTo
            | Delete
            | Split
            | Combine
            | Properties
            | Comment
            | CreateFolder
            | CreateFile
            | Link
            | Diff
            | Exit
            | SelectAll
            | DeselectAll
            | InvertSelection
            | Select
            | Deselect
            | SelectByType
            | DeselectByType
            | ViewLargeIcons
            | ViewSmallIcons
            | ViewList
            | ViewDetails
            | SortByName
            | SortByType
            | SortByDate
            | SortBySize
            | SortNone
            | FlatView
            | TwoPanels
            | TimeLevel(_)
            | TimeUtc
            | ToolbarArchive
            | ToolbarStandard
            | ToolbarLargeButtons
            | ToolbarShowText
            | OpenRootFolder
            | OpenParentFolder
            | FoldersHistory
            | Refresh
            | AutoRefresh
            | SetBookmark(_)
            | OpenBookmark(_)
            | Options
            | Benchmark
            | TempDir
            | About
            | Crc32
            | Crc64
            | Xxh64
            | Md5
            | Sha1
            | Sha256
            | Sha384
            | Sha512
            | Sha3_256
            | Blake2sp
            | HashAll
            | VerbHash(_)
            | VerbHashTest
            | VerbHashSha256File
            | VerbTest
            | VerbExtract
            | VerbExtractHere
            | VerbExtractTo
            | VerbCompress
            | VerbCompressEmail
            | VerbCompressTo7z
            | VerbCompressTo7zEmail
            | VerbCompressToZip
            | VerbCompressToZipEmail
            | VerbOpen
            | VerbOpenAs(_)
            | VerEdit
            | VerCommit
            | VerRevert
            | VerDiff
            | HelpContents
            | Benchmark2
            | Dismiss
            | ProgressTest
    )
}

/// Команды, которых нет на текущей платформе: «•» + неактивно.
/// Email — MAPI (Windows), Alternate streams — NTFS (Windows).
pub fn cmd_platform_ok(cmd: &Cmd) -> bool {
    use Cmd::*;
    cfg!(windows) || !matches!(cmd, AltStreams)
}

/// Проставляет пометки рекурсивно (пункты + подменю).
fn mark_items(nodes: &mut [Node]) {
    for n in nodes {
        match n {
            Node::Item(item) => {
                if !cmd_platform_ok(&item.cmd) {
                    item.marker = Marker::NoPlatform;
                    item.enabled = false;
                } else if !cmd_real(&item.cmd) {
                    item.marker = Marker::Fake;
                }
            }
            Node::Sub { items, .. } => mark_items(items),
            Node::Sep => {}
        }
    }
}

impl Item {
    fn new(cmd: Cmd, text: &str) -> Self {
        let (text, accel, mnemonic) = parse_label(text);
        Self {
            text,
            accel: accel.map(str::to_string),
            mnemonic,
            cmd,
            enabled: true,
            checked: false,
            radio: false,
            marker: Marker::None,
        }
    }

    fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    fn disabled_if(mut self, cond: bool) -> Self {
        if cond {
            self.enabled = false;
        }
        self
    }

    fn checked_if(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }

    fn radio(mut self) -> Self {
        self.radio = true;
        self
    }
}

/// Разбор метки вида `&Open\tEnter`: текст, акселератор, mnemonic.
fn parse_label(label: &str) -> (String, Option<&str>, Option<char>) {
    let (text, accel) = match label.split_once('\t') {
        Some((t, a)) => (t, Some(a)),
        None => (label, None),
    };
    let mut out = String::with_capacity(text.len());
    let mut mnemonic = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => out.push('&'),
                Some(other) => {
                    if mnemonic.is_none() {
                        mnemonic = Some(other);
                    }
                    out.push(other);
                }
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    (out, accel, mnemonic)
}

#[derive(Debug, Clone)]
pub enum Node {
    Item(Item),
    Sep,
    /// Подменю. mnemonic — M5 (подчёркивание).
    #[allow(dead_code)]
    Sub {
        title: String,
        mnemonic: Option<char>,
        items: Vec<Node>,
    },
}

fn sub(title: &str, items: Vec<Node>) -> Node {
    let (title, _accel, mnemonic) = parse_label(title);
    Node::Sub {
        title,
        mnemonic,
        items,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuId {
    File,
    Edit,
    View,
    Favorites,
    Tools,
    Help,
}

#[derive(Debug, Clone)]
pub struct TopMenu {
    #[allow(dead_code)] // маршрутизация акселераторов — M2
    pub id: MenuId,
    pub title: String,
    #[allow(dead_code)] // M5: подчёркивание mnemonic
    pub mnemonic: Option<char>,
    pub items: Vec<Node>,
}

// ─────────────────────────── Контекст сборки ───────────────────────────

pub struct MenuCtx<'a> {
    pub prefs: &'a Prefs,
    /// Выделенные имена (для shell-глаголов); пусто → блок отсутствует.
    pub selected_names: &'a [String],
    /// Первый выделенный элемент — папка?
    pub first_is_dir: bool,
    /// Имя текущей папки (для имён «Add to X.7z» при множественном выделении).
    pub folder_name: &'a str,
    /// Текущий режим вида (0..=3: Large/Small/List/Details).
    pub view_mode: u8,
    /// Текущая сортировка: «Name»/«Type»/«Modified»/«Size»/«None».
    pub sort_id: &'a str,
    /// Быстрые папки Favorites (10 шт., пустые = «-»).
    pub fast_folders: &'a [String],
    /// Число выделенных элементов (numItems, CFileMenu::Load:628-680).
    pub num_selected: usize,
    /// Ровно один выделенный ФАЙЛ в FS-папке (isOneFsFile, :634).
    pub one_fs_file: bool,
    /// Папка только для чтения (readOnly, :636-650: Rename/MoveTo/Delete/
    /// Comment/CreateFolder/CreateFile серые).
    pub read_only: bool,
    /// Flat View включён (галочка, :431).
    pub flat_view: bool,
    /// Уровень таймстемпа Time-попапа (radio, :494).
    pub time_level: usize,
    /// UTC-галочка Time-попапа (:503-504).
    pub time_utc: bool,
    /// Super-mode (diff_path задан) — MyLoadMenu.cpp:606-618.
    pub super_mode: bool,
    /// VerCtrl-путь задан (Ver Edit/… добавляются, :700-727).
    pub verctrl: bool,
}

// ─────────────────────────── Сборка ───────────────────────────

/// Полное дерево меню-бара. Все тексты — из исходников (см. комментарии).
pub fn build(ctx: &MenuCtx) -> Vec<TopMenu> {
    let mut menus = vec![
        TopMenu {
            id: MenuId::File,
            title: "&File".into(), // resource.rc:35
            mnemonic: Some('F'),
            items: file_menu(ctx),
        },
        TopMenu {
            id: MenuId::Edit,
            title: "&Edit".into(), // resource.rc:80
            mnemonic: Some('E'),
            items: edit_menu(),
        },
        TopMenu {
            id: MenuId::View,
            title: "&View".into(), // resource.rc:95
            mnemonic: Some('V'),
            items: view_menu(ctx),
        },
        TopMenu {
            id: MenuId::Favorites,
            title: "F&avorites".into(), // resource.rc:134
            mnemonic: Some('A'),
            items: favorites_menu(ctx),
        },
        TopMenu {
            id: MenuId::Tools,
            title: "&Tools".into(), // resource.rc:142
            mnemonic: Some('T'),
            items: tools_menu(ctx),
        },
        TopMenu {
            id: MenuId::Help,
            title: "&Help".into(), // resource.rc:154
            mnemonic: Some('H'),
            items: help_menu(),
        },
    ];
    // Пометки портирования («✗»/«•») — 2026-11-24.
    for m in &mut menus {
        mark_items(&mut m.items);
    }
    menus
}

/// File: shell-блок (при выделении) + super-mode + шаблон resource.rc:35-79.
fn file_menu(ctx: &MenuCtx) -> Vec<Node> {
    let mut items = Vec::new();

    // ——— Shell-глаголы (ContextMenu.cpp:585-1150) — под «7-Zip ▸»: структура
    // ПКМ по эталону 7zFM (image-7/8, 2026-11-24). По скоупу — серые. ———
    if !ctx.selected_names.is_empty() {
        let mut shell = Vec::new();
        let names = ctx.selected_names;
        let first = &names[0];
        let stem = strip_known_archive_ext(first);
        let single_non_dir = names.len() == 1 && !ctx.first_is_dir;

        if single_non_dir && need_extract(first) {
            // Open as ▸, затем Open archive (порядок эталона image-8; ContextMenu.cpp:741-780)
            shell.push(open_as_submenu());
            shell.push(Node::Item(
                Item::new(Cmd::VerbOpen, "Open archive"), // IDS_CONTEXT_OPEN, Explorer/resource2.rc:7
            ));
        }
        if names.iter().all(|n| need_extract(n)) {
            let to_name = if names.len() == 1 {
                stem.clone()
            } else {
                ctx.folder_name.to_string()
            };
            shell.push(Node::Item(
                Item::new(Cmd::VerbExtract, "Extract files..."), // IDS_CONTEXT_EXTRACT, :8
            ));
            shell.push(Node::Item(
                Item::new(Cmd::VerbExtractHere, "Extract Here"), // IDS_CONTEXT_EXTRACT_HERE, :11
            ));
            shell.push(Node::Item(Item::new(
                Cmd::VerbExtractTo,
                &format!("Extract to {to_name}\\"), // IDS_CONTEXT_EXTRACT_TO «Extract to {0}», :12
            )));
            shell.push(Node::Item(
                Item::new(Cmd::VerbTest, "Test archive"), // IDS_CONTEXT_TEST, :10
            ));
        }
        let arc_stem = if names.len() == 1 {
            stem.clone()
        } else {
            ctx.folder_name.to_string()
        };
        // IDS_CONTEXT_COMPRESS, :9 — включён (M3: диалог «Add to Archive»).
        shell.push(Node::Item(Item::new(
            Cmd::VerbCompress,
            "Add to archive...",
        )));
        shell.push(Node::Item(Item::new(
            Cmd::VerbCompressEmail,
            "Compress and email...", // IDS_CONTEXT_COMPRESS_EMAIL, :14
        )));
        shell.push(Node::Item(Item::new(
            Cmd::VerbCompressTo7z,
            &format!("Add to {arc_stem}.7z"), // IDS_CONTEXT_COMPRESS_TO «Add to {0}», :13
        )));
        shell.push(Node::Item(Item::new(
            Cmd::VerbCompressTo7zEmail,
            &format!("Compress to {arc_stem}.7z and email"), // IDS_CONTEXT_COMPRESS_TO_EMAIL, :15
        )));
        shell.push(Node::Item(Item::new(
            Cmd::VerbCompressToZip,
            &format!("Add to {arc_stem}.zip"),
        )));
        shell.push(Node::Item(Item::new(
            Cmd::VerbCompressToZipEmail,
            &format!("Compress to {arc_stem}.zip and email"),
        )));
        // CRC SHA ▸ (ContextMenu.cpp:1064-1128; в 7zFM не скрывается, :1035)
        shell.push(sub(
            "CRC SHA",
            vec![
                Node::Item(Item::new(Cmd::VerbHash("CRC32"), "CRC-32")),
                Node::Item(Item::new(Cmd::VerbHash("CRC64"), "CRC-64")),
                Node::Item(Item::new(Cmd::VerbHash("XXH64"), "XXH64")),
                Node::Item(Item::new(Cmd::VerbHash("MD5"), "MD5")),
                Node::Item(Item::new(Cmd::VerbHash("SHA1"), "SHA-1")),
                Node::Item(Item::new(Cmd::VerbHash("SHA256"), "SHA-256")),
                Node::Item(Item::new(Cmd::VerbHash("SHA384"), "SHA-384")),
                Node::Item(Item::new(Cmd::VerbHash("SHA512"), "SHA-512")),
                Node::Item(Item::new(Cmd::VerbHash("SHA3-256"), "SHA3-256")),
                Node::Item(Item::new(Cmd::VerbHash("BLAKE2sp"), "BLAKE2sp")),
                Node::Item(Item::new(Cmd::VerbHash("*"), "*")),
                Node::Sep, // ContextMenu.cpp:1091-1093
                Node::Item(Item::new(
                    Cmd::VerbHashSha256File,
                    &format!("SHA-256 -> {arc_stem}.sha256"), // ContextMenu.cpp:1116-1117
                )),
                Node::Item(Item::new(Cmd::VerbHashTest, "Test archive : Checksum")), // ContextMenu.cpp:1121-1124
            ],
        ));
        items.push(sub("7-Zip", shell));
    }

    // ——— Super-mode (Diff-путь задан): MyLoadMenu.cpp:606-727 ———
    // IDM_DIFF скрыт без diffPath (:614-616); IDM_OPEN_INSIDE_ONE/PARSER
    // не скрываются (гейт закомментирован, :617-624).
    if ctx.super_mode {
        items.push(Node::Item(Item::new(Cmd::Diff, "Di&ff"))); // resource.rc:70
        // Dev-пункт проверки вёрстки прогресс-диалога (решение 2026-11-22).
        items.push(Node::Item(Item::new(
            Cmd::ProgressTest,
            "Progress Dialog...",
        )));
    }
    // Ver-контроль добавляется при заданном VerCtrlPath (:700-727).
    if ctx.verctrl && ctx.num_selected == 1 && !ctx.read_only {
        items.push(Node::Item(Item::new(Cmd::VerEdit, "Ver Edit (&1)"))); // MyLoadMenu.cpp:575
        items.push(Node::Item(Item::new(Cmd::VerCommit, "Ver Commit"))); // :576
        items.push(Node::Item(Item::new(Cmd::VerRevert, "Ver Revert"))); // :577
        items.push(Node::Item(Item::new(Cmd::VerDiff, "Ver Diff (&0)"))); // :578
    }

    // ——— Шаблон resource.rc:37-78 (CFileMenu::Load, MyLoadMenu.cpp:583-715) ———
    items.push(Node::Item(Item::new(Cmd::Open, "&Open\tEnter"))); // :37
    items.push(Node::Item(Item::new(
        Cmd::OpenInside,
        "Open &Inside\tCtrl+PgDn",
    ))); // :38
    items.push(Node::Item(Item::new(Cmd::OpenInsideOne, "Open Inside *"))); // :39
    items.push(Node::Item(Item::new(
        Cmd::OpenInsideParser,
        "Open Inside #",
    ))); // :40
    items.push(Node::Item(Item::new(
        Cmd::OpenOutside,
        "Open O&utside\tShift+Enter",
    ))); // :41
    items.push(Node::Item(Item::new(Cmd::FileView, "&View\tF3"))); // :42
    items.push(Node::Item(Item::new(Cmd::FileEdit, "&Edit\tF4"))); // :43
    items.push(Node::Sep); // :44
    items.push(Node::Item(
        Item::new(Cmd::Rename, "Rena&me\tF2").disabled_if(ctx.read_only), // :45, :640
    ));
    items.push(Node::Item(Item::new(Cmd::CopyTo, "&Copy To...\tF5"))); // :46
    items.push(Node::Item(
        Item::new(Cmd::MoveTo, "&Move To...\tF6").disabled_if(ctx.read_only), // :47, :641
    ));
    items.push(Node::Item(
        Item::new(Cmd::Delete, "&Delete\tDel").disabled_if(ctx.read_only), // :48, :642
    ));
    items.push(Node::Sep); // :49
    // Split/Combine — только для одного выделенного файла (:634).
    items.push(Node::Item(
        Item::new(Cmd::Split, "&Split file...").disabled_if(!ctx.one_fs_file), // :50
    ));
    items.push(Node::Item(
        Item::new(Cmd::Combine, "Com&bine files...").disabled_if(!ctx.one_fs_file), // :51
    ));
    items.push(Node::Sep); // :52
    items.push(Node::Item(Item::new(
        Cmd::Properties,
        "P&roperties\tAlt+Enter",
    ))); // :53
    items.push(Node::Item(
        Item::new(Cmd::Comment, "Comme&nt...\tCtrl+Z").disabled_if(ctx.read_only), // :54, :643
    ));
    items.push(sub(
        // Заголовок — «CRC» (resource.rc:56); «Calculate checksum» закомментирован
        // (:55). Решение 2026-11-22: по исходнику.
        "CRC",
        vec![
            Node::Item(Item::new(Cmd::Crc32, "CRC-32")),      // :58
            Node::Item(Item::new(Cmd::Crc64, "CRC-64")),      // :59
            Node::Item(Item::new(Cmd::Xxh64, "XXH64")),       // :60
            Node::Item(Item::new(Cmd::Md5, "MD5")),           // :61
            Node::Item(Item::new(Cmd::Sha1, "SHA-1")),        // :62
            Node::Item(Item::new(Cmd::Sha256, "SHA-256")),    // :63
            Node::Item(Item::new(Cmd::Sha384, "SHA-384")),    // :64
            Node::Item(Item::new(Cmd::Sha512, "SHA-512")),    // :65
            Node::Item(Item::new(Cmd::Sha3_256, "SHA3-256")), // :66
            Node::Item(Item::new(Cmd::Blake2sp, "BLAKE2sp")), // :67
            Node::Item(Item::new(Cmd::HashAll, "*")),         // :68
        ],
    ));
    items.push(Node::Sep); // :71
    items.push(Node::Item(
        Item::new(Cmd::CreateFolder, "Create Folder\tF7").disabled_if(ctx.read_only), // :72, :644
    ));
    items.push(Node::Item(
        Item::new(Cmd::CreateFile, "Create File\tCtrl+N").disabled_if(ctx.read_only), // :73, :645
    ));
    items.push(Node::Sep); // :74
    // Link — только при одном выделенном элементе (:675).
    items.push(Node::Item(
        Item::new(Cmd::Link, "&Link...").disabled_if(ctx.num_selected != 1), // :75, :675
    ));
    // Alternate streams — только NTFS (:677-678); в реплике всегда серый.
    items.push(Node::Item(
        Item::new(Cmd::AltStreams, "&Alternate streams").disabled(), // :76
    ));
    items.push(Node::Sep); // :77
    items.push(Node::Item(Item::new(Cmd::Exit, "E&xit\tAlt+F4"))); // :78
    items
}

/// Open-as ▸ (ContextMenu.cpp:753-780): дети = kOpenTypes[1..]
/// («*», «#», «#:e», «7z», «zip», «cab», «rar», ContextMenu.cpp:530-540).
fn open_as_submenu() -> Node {
    sub(
        "Open archive", // IDS_CONTEXT_OPEN — заголовок подменю (ContextMenu.cpp:761)
        vec![
            Node::Item(Item::new(Cmd::VerbOpenAs("*"), "*")),
            Node::Item(Item::new(Cmd::VerbOpenAs("#"), "#")),
            Node::Item(Item::new(Cmd::VerbOpenAs("#:e"), "#:e")),
            Node::Item(Item::new(Cmd::VerbOpenAs("7z"), "7z")),
            Node::Item(Item::new(Cmd::VerbOpenAs("zip"), "zip")),
            Node::Item(Item::new(Cmd::VerbOpenAs("cab"), "cab")),
            Node::Item(Item::new(Cmd::VerbOpenAs("rar"), "rar")),
        ],
    )
}

/// Edit (resource.rc:80-94). Cut/Copy/Paste закомментированы — отсутствуют.
fn edit_menu() -> Vec<Node> {
    vec![
        Node::Item(Item::new(Cmd::SelectAll, "Select &All\tShift+[Grey +]")), // :86
        Node::Item(Item::new(Cmd::DeselectAll, "Deselect All\tShift+[Grey -]")), // :87
        Node::Item(Item::new(Cmd::InvertSelection, "&Invert Selection\tGrey *")), // :88
        Node::Item(Item::new(Cmd::Select, "Select...\tGrey +")),              // :89
        Node::Item(Item::new(Cmd::Deselect, "Deselect...\tGrey -")),          // :90
        // :91 MENUBARBREAK — вертикальный разделитель колонок (M2).
        Node::Item(Item::new(Cmd::SelectByType, "Select by Type\tAlt+[Grey+]")), // :92
        Node::Item(Item::new(
            Cmd::DeselectByType,
            "Deselect by Type\tAlt+[Grey -]",
        )), // :93
    ]
}

/// View (resource.rc:95-133).
fn view_menu(ctx: &MenuCtx) -> Vec<Node> {
    let mut icons = [
        Item::new(Cmd::ViewLargeIcons, "Lar&ge Icons\tCtrl+1"), // :97
        Item::new(Cmd::ViewSmallIcons, "S&mall Icons\tCtrl+2"), // :98
        Item::new(Cmd::ViewList, "&List\tCtrl+3"),              // :99
        Item::new(Cmd::ViewDetails, "&Details\tCtrl+4"),        // :100
    ];
    for (i, item) in icons.iter_mut().enumerate() {
        item.radio = true; // CheckRadioItem, MyLoadMenu.cpp:417-419
        item.checked = i as u8 == ctx.view_mode;
    }
    let mut sort = [
        Item::new(Cmd::SortByName, "Name\tCtrl+F3"),   // :102
        Item::new(Cmd::SortByType, "Type\tCtrl+F4"),   // :103
        Item::new(Cmd::SortByDate, "Date\tCtrl+F5"),   // :104
        Item::new(Cmd::SortBySize, "Size\tCtrl+F6"),   // :105
        Item::new(Cmd::SortNone, "Unsorted\tCtrl+F7"), // :106
    ];
    for item in sort.iter_mut() {
        item.radio = true; // MyLoadMenu.cpp:421-424
    }
    match ctx.sort_id {
        "Name" => sort[0].checked = true,
        "Type" => sort[1].checked = true,
        "Modified" => sort[2].checked = true,
        "Size" => sort[3].checked = true,
        _ => sort[4].checked = true,
    }

    // Time-попап: заголовок = текущая дата (MyLoadMenu.cpp:453-462), пункты =
    // текущее время на 5 уровнях + UTC (:464-505). ID пунктов 761..765.
    let time_items: Vec<Node> = fs::TIME_LEVELS
        .iter()
        .enumerate()
        .map(|(i, level)| {
            Node::Item(
                Item::new(Cmd::TimeLevel(i), &fs::now_text(*level)) // radio: :494
                    .radio()
                    .checked_if(i == ctx.time_level),
            )
        })
        .chain(std::iter::once(Node::Item(
            Item::new(Cmd::TimeUtc, "UTC").checked_if(ctx.time_utc), // :503-504
        )))
        .collect();

    vec![
        Node::Item(icons[0].clone()),
        Node::Item(icons[1].clone()),
        Node::Item(icons[2].clone()),
        Node::Item(icons[3].clone()),
        Node::Sep, // :101
        Node::Item(sort[0].clone()),
        Node::Item(sort[1].clone()),
        Node::Item(sort[2].clone()),
        Node::Item(sort[3].clone()),
        Node::Item(sort[4].clone()),
        Node::Sep, // :107
        Node::Item(
            Item::new(Cmd::FlatView, "Flat View") // :108
                .checked_if(ctx.flat_view), // MyLoadMenu.cpp:431
        ),
        Node::Item(
            Item::new(Cmd::TwoPanels, "&2 Panels\tF9") // :109
                .checked_if(ctx.prefs.two_panels), // MyLoadMenu.cpp:430
        ),
        sub(&fs::now_text(TimeLevel::Day), time_items), // :111 «2017» → дата
        sub(
            "Toolbars", // :116
            vec![
                Node::Item(
                    Item::new(Cmd::ToolbarArchive, "Archive Toolbar") // :118
                        .checked_if(ctx.prefs.show_archive_toolbar),
                ),
                Node::Item(
                    Item::new(Cmd::ToolbarStandard, "Standard Toolbar") // :119
                        .checked_if(ctx.prefs.show_standard_toolbar),
                ),
                Node::Sep, // :120
                Node::Item(
                    Item::new(Cmd::ToolbarLargeButtons, "Large Buttons") // :121
                        .checked_if(ctx.prefs.large_buttons),
                ),
                Node::Item(
                    Item::new(Cmd::ToolbarShowText, "Show Buttons Text") // :122
                        .checked_if(ctx.prefs.show_buttons_text),
                ),
            ],
        ),
        Node::Item(Item::new(Cmd::OpenRootFolder, "Open Root Folder\t\\")), // :124
        Node::Item(Item::new(Cmd::OpenParentFolder, "Up One Level\tBackspace")), // :125
        Node::Item(Item::new(
            Cmd::FoldersHistory,
            "Folders History...\tAlt+F12",
        )), // :126
        Node::Item(Item::new(Cmd::Refresh, "&Refresh\tCtrl+R")),            // :127
        Node::Item(
            Item::new(Cmd::AutoRefresh, "Auto Refresh") // :128
                .checked_if(ctx.prefs.auto_refresh),
        ),
    ]
}

/// Favorites (resource.rc:134-141 + MyLoadMenu.cpp:508-555).
fn favorites_menu(ctx: &MenuCtx) -> Vec<Node> {
    let bookmarks: Vec<Node> = (0..10u8)
        .map(|i| {
            Node::Item(Item::new(
                Cmd::SetBookmark(i),
                &format!("Bookmark {i}\tAlt+Shift+{i}"), // MyLoadMenu.cpp:515-521
            ))
        })
        .collect();
    let mut items = vec![
        sub("&Add folder to Favorites as", bookmarks), // resource.rc:136
        Node::Sep,                                     // resource.rc:140
    ];
    for i in 0..10u8 {
        let path = ctx
            .fast_folders
            .get(i as usize)
            .map(|p| {
                if p.is_empty() {
                    "-".to_string() // MyLoadMenu.cpp:535-536
                } else {
                    truncate_middle(p, 100) // MyLoadMenu.cpp:525-533
                }
            })
            .unwrap_or_else(|| "-".into());
        items.push(Node::Item(Item::new(
            Cmd::OpenBookmark(i),
            &format!("{path}\tAlt+{i}"), // MyLoadMenu.cpp:538-541
        )));
    }
    items
}

/// Tools (resource.rc:142-153).
fn tools_menu(ctx: &MenuCtx) -> Vec<Node> {
    let mut items = vec![
        Node::Item(Item::new(Cmd::Options, "&Options...")), // :144
        Node::Sep,                                          // :145
        Node::Item(Item::new(Cmd::Benchmark, "&Benchmark")), // :146
    ];
    // «Benchmark 2» (:148) — super-mode (MyLoadMenu.cpp:626-630):
    // тот же бенчмарк 7z, но со всеми методами (`b -mm=*`).
    if ctx.super_mode {
        items.push(Node::Item(Item::new(Cmd::Benchmark2, "Benchmark 2")));
    }
    items.push(Node::Sep); // :150
    items.push(Node::Item(Item::new(
        Cmd::TempDir,
        "Delete Temporary Files...", // :151
    )));
    items
}

/// Help (resource.rc:154-160).
fn help_menu() -> Vec<Node> {
    vec![
        Node::Item(Item::new(Cmd::HelpContents, "&Contents...\tF1")), // :156
        Node::Sep,                                                    // :158
        Node::Item(Item::new(Cmd::About, "&About 7-Zip...")),         // :159
    ]
}

// ─────────────────────────── Вспомогательное ───────────────────────────

/// DoNeedExtract (ContextMenu.cpp:548-552): false для текстовых/медиа/исходников.
fn need_extract(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return true; // без расширения — извлекаем
    };
    if stem.is_empty() {
        return true;
    }
    !EXTRACT_EXCLUDE_EXTENSIONS
        .iter()
        .any(|e| e.eq_ignore_ascii_case(ext))
}

/// kExtractExcludeExtensions (ContextMenu.cpp:494-523).
static EXTRACT_EXCLUDE_EXTENSIONS: &[&str] = &[
    "3gp", "aac", "ans", "ape", "asc", "asm", "asp", "aspx", "avi", "awk", "bas", "bat", "bmp",
    "c", "cs", "cls", "clw", "cmd", "cpp", "csproj", "css", "ctl", "cxx", "def", "dep", "dlg",
    "dsp", "dsw", "eps", "f", "f77", "f90", "f95", "fla", "flac", "frm", "gif", "h", "hpp", "hta",
    "htm", "html", "hxx", "ico", "idl", "inc", "ini", "inl", "java", "jpeg", "jpg", "js", "la",
    "lnk", "log", "mak", "manifest", "wmv", "mov", "mp3", "mp4", "mpe", "mpeg", "mpg", "m4a",
    "ofr", "ogg", "pac", "pas", "pdf", "php", "php3", "php4", "php5", "phptml", "pl", "pm", "png",
    "ps", "py", "pyo", "ra", "rb", "rc", "reg", "rka", "rm", "rtf", "sed", "sh", "shn", "shtml",
    "sln", "sql", "srt", "swa", "tcl", "tex", "tiff", "tta", "txt", "vb", "vcproj", "vbs", "mkv",
    "wav", "webm", "wma", "wv", "xml", "xsd", "xsl", "xslt",
];

/// Имя архива для «Add to X.7z»: отрезаем известное расширение архива.
pub fn strip_known_archive_ext(name: &str) -> String {
    const ARC_EXTS: &[&str] = &[
        "7z", "zip", "rar", "tar", "gz", "tgz", "bz2", "tbz2", "xz", "txz", "wim", "swm", "iso",
        "cab", "arj", "lzh", "lha", "z", "001",
    ];
    if let Some((stem, ext)) = name.rsplit_once('.')
        && ARC_EXTS.iter().any(|e| e.eq_ignore_ascii_case(ext))
    {
        return stem.to_string();
    }
    name.to_string()
}

/// Расширение имени — известный тип архива (для вложенных архивов).
pub fn is_archive_ext(name: &str) -> bool {
    strip_known_archive_ext(name) != name
}

/// Обрезка длинного пути с « ... » посередине (MyLoadMenu.cpp:525-533).
fn truncate_middle(s: &str, max: usize) -> String {
    let count = s.chars().count();
    if count <= max {
        return s.to_string();
    }
    let half = max / 2;
    let head: String = s.chars().take(half).collect();
    let tail: String = s.chars().skip(count - (max - half)).collect();
    format!("{head} ... {tail}")
}
