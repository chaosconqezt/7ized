// ─────────────── model/columns.rs ───────────────
// Колонки списка — строго по исходникам.
// Состав по умолчанию: kProps папки ФС (FSFolder.cpp:94-115) минус скрытые
// GetColumnVisible (PanelItems.cpp:23-40): видимы Name, Size, MTime, CTime,
// Comment, NumSubDirs, NumSubFiles, Prefix. Ширины (PanelItems.cpp:42-48):
// Name = 160, остальные = 100. Выравнивание (GetColumnAlign, :50-82):
// даты — влево (LVCFMT_LEFT), числа/bool — вправо, строки (VT_BSTR) — влево.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColId {
    Name,       // kpidName
    Size,       // kpidSize
    Modified,   // kpidMTime
    Created,    // kpidCTime
    Comment,    // kpidComment
    Folders,    // kpidNumSubDirs
    Files,      // kpidNumSubFiles
    PathPrefix, // kpidPrefix
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColAlign {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy)]
pub struct Column {
    pub id: ColId,
    pub title: &'static str,
    pub width: f32,
    pub align: ColAlign,
}

use crate::strings as s;

/// Порядок = порядок kProps (InitColumns: видимые получают Order по порядку).
pub const FS_COLUMNS: [Column; 8] = [
    Column {
        id: ColId::Name,
        title: s::COL_NAME,
        width: 160.0,
        align: ColAlign::Left,
    },
    Column {
        id: ColId::Size,
        title: s::COL_SIZE,
        width: 110.0,
        align: ColAlign::Right,
    },
    Column {
        id: ColId::Modified,
        title: s::COL_MODIFIED,
        width: 126.0,
        align: ColAlign::Left,
    },
    Column {
        id: ColId::Created,
        title: s::COL_CREATED,
        width: 126.0,
        align: ColAlign::Left,
    },
    Column {
        id: ColId::Comment,
        title: s::COL_COMMENT,
        width: 100.0,
        align: ColAlign::Left,
    },
    Column {
        id: ColId::Folders,
        title: s::COL_FOLDERS,
        width: 100.0,
        align: ColAlign::Right,
    },
    Column {
        id: ColId::Files,
        title: s::COL_FILES,
        width: 100.0,
        align: ColAlign::Right,
    },
    Column {
        id: ColId::PathPrefix,
        title: s::COL_PATH_PREFIX,
        width: 100.0,
        align: ColAlign::Left,
    },
];

impl ColId {
    /// Сортировка по клику на заголовок (OnColumnClick → SortItemsWithPropID).
    pub fn sort_prop(self) -> SortProp {
        match self {
            ColId::Name => SortProp::Name,
            ColId::Size => SortProp::Size,
            ColId::Modified => SortProp::MTime,
            ColId::Created => SortProp::CTime,
            ColId::Comment => SortProp::Comment,
            ColId::Folders => SortProp::NumSubDirs,
            ColId::Files => SortProp::NumSubFiles,
            ColId::PathPrefix => SortProp::Prefix,
        }
    }
}

// ─────────────── model/history.rs ───────────────
// История папок (Alt+F12 — `FoldersHistory`, PanelFolderChange.cpp:866)
// и Back/Forward навигация.

use std::path::PathBuf;

/// Максимум хранимых путей (kHistorySize в оригинале = 10 для комбобоксов,
/// `CompressDialog.cpp` kHistorySize; для истории папок — AppState.FastFolders
/// и список истории). Используем 20 для полного списка истории.
pub const HISTORY_LIMIT: usize = 20;

#[derive(Debug, Default, Clone)]
pub struct History {
    /// Полная история посещённых папок (для Alt+F12), новые — в начале.
    pub entries: Vec<PathBuf>,
    /// Позиция Back/Forward.
    pub cursor: Option<usize>,
}

impl History {
    /// Переход к новой папке: обрезает forward-хвост и добавляет в начало.
    pub fn visit(&mut self, path: PathBuf) {
        if self.entries.first() == Some(&path) {
            self.cursor = Some(0);
            return;
        }
        self.entries.retain(|p| p != &path);
        self.entries.insert(0, path);
        self.entries.truncate(HISTORY_LIMIT);
        self.cursor = Some(0);
    }

    pub fn back(&mut self) -> Option<PathBuf> {
        let cursor = self.cursor?;
        let next = cursor + 1;
        if next < self.entries.len() {
            self.cursor = Some(next);
            self.entries.get(next).cloned()
        } else {
            None
        }
    }

    pub fn forward(&mut self) -> Option<PathBuf> {
        let cursor = self.cursor?;
        if cursor == 0 {
            return None;
        }
        let next = cursor - 1;
        self.cursor = Some(next);
        self.entries.get(next).cloned()
    }

    /// Уникальные пути для комбобокса адресной строки (порядок посещения).
    pub fn paths(&self) -> &[PathBuf] {
        &self.entries
    }
}

/// Глобальная история папок для Alt+F12 (`CFolderHistory`, AppState.h:41-68;
/// App.cpp:981-1008): новые в начале, дедуп без учёта регистра
/// (AddUniqueStringToHead), лимит kMaxSize = 100 (Normalize).
/// Пополняется при каждой навигации (PanelFolderChange.cpp:409).
#[derive(Debug, Default, Clone)]
pub struct FolderHistory {
    pub entries: Vec<PathBuf>,
}

impl FolderHistory {
    pub const LIMIT: usize = 100;

    pub fn add(&mut self, path: PathBuf) {
        self.entries.retain(|p| {
            !p.to_string_lossy()
                .eq_ignore_ascii_case(&path.to_string_lossy())
        });
        self.entries.insert(0, path);
        self.entries.truncate(Self::LIMIT);
    }

    /// Перестроение после правки в диалоге (PanelFolderChange.cpp:876-881):
    /// RemoveAll + AddString в обратном порядке (порядок списка сохраняется).
    pub fn rebuild(&mut self, list: Vec<PathBuf>) {
        self.entries.clear();
        for p in list.into_iter().rev() {
            self.add(p);
        }
    }
}

// ─────────────── model/prefs.rs ───────────────
// Состояние Options (в памяти, без реестра) — см. `OptionsDialog.cpp:32-39`
// и `SettingsPage2.rc`. Мутации приходят из диалога Options (M4);
// `full_row_select` и `show_grid_lines` реально влияют на список (ТЗ).

#[derive(Debug, Clone)]
pub struct Prefs {
    // SettingsPage2.rc:7-12
    pub show_dots_item: bool, // IDX_SETTINGS_SHOW_DOTS «Show ".." item»
    pub show_real_file_icons: bool, // IDX_SETTINGS_SHOW_REAL_FILE_ICONS
    pub full_row_select: bool, // IDX_SETTINGS_FULL_ROW
    pub show_grid_lines: bool, // IDX_SETTINGS_SHOW_GRID
    pub single_click: bool,   // IDX_SETTINGS_SINGLE_CLICK
    pub alternative_selection: bool, // IDX_SETTINGS_ALTERNATIVE_SELECTION
    pub show_system_menu: bool, // IDX_SETTINGS_SHOW_SYSTEM_MENU
    pub large_memory_pages: bool, // IDX_SETTINGS_LARGE_PAGES
    // FoldersPage2.rc:3-16
    pub work_folder_mode: WorkFolder,  // IDR_FOLDERS_WORK_*
    pub work_folder_path: PathBuf,     // IDE_FOLDERS_WORK_PATH
    pub work_for_removable_only: bool, // IDX_FOLDERS_WORK_FOR_REMOVABLE
    // EditPage2.rc:1-19
    pub viewer_path: String,  // IDE_EDIT_VIEWER
    pub editor_path: String,  // IDE_EDIT_EDITOR
    pub diff_path: String,    // IDE_EDIT_DIFF — «super mode» marker (MyLoadMenu.cpp:606-618)
    pub verctrl_path: String, // ReadReg_VerCtrlPath (MyLoadMenu.cpp:700-727)
    // Меню/панели
    pub two_panels: bool,            // IDM_VIEW_TWO_PANELS (resource.rc:109)
    pub auto_refresh: bool,          // IDM_VIEW_AUTO_REFRESH (:128)
    pub show_archive_toolbar: bool,  // IDM_VIEW_ARCHIVE_TOOLBAR (:118)
    pub show_standard_toolbar: bool, // IDM_VIEW_STANDARD_TOOLBAR (:119)
    pub large_buttons: bool,         // IDM_VIEW_TOOLBARS_LARGE_BUTTONS (:121)
    pub show_buttons_text: bool,     // IDM_VIEW_TOOLBARS_SHOW_BUTTONS_TEXT (:122)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkFolder {
    SystemTemp, // IDR_FOLDERS_WORK_SYSTEM
    Current,    // IDR_FOLDERS_WORK_CURRENT
    Specified,  // IDR_FOLDERS_WORK_SPECIFIED
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            show_dots_item: false,
            show_real_file_icons: false, // RegistryUtils.cpp:137
            full_row_select: false,
            show_grid_lines: false,
            single_click: false,
            alternative_selection: false,
            show_system_menu: false, // RegistryUtils.cpp:149
            large_memory_pages: false,
            work_folder_mode: WorkFolder::SystemTemp,
            work_folder_path: PathBuf::new(),
            work_for_removable_only: true,
            viewer_path: String::new(),
            editor_path: String::new(),
            diff_path: String::new(),
            verctrl_path: String::new(),
            two_panels: false,
            auto_refresh: true,
            show_archive_toolbar: true,
            show_standard_toolbar: true,
            large_buttons: true, // эталон 2026-11-23: крупные кнопки
            show_buttons_text: true,
        }
    }
}

impl Prefs {
    /// Super-mode (MyLoadMenu.cpp:610-618: Diff-путь как маркер скрытых команд):
    /// открывает Diff, Ver-* и dev-пункт прогресс-диалога (решение пользователя
    /// от 2026-11-22, NOTES.md).
    pub fn super_mode(&self) -> bool {
        !self.diff_path.is_empty()
    }
}

// ─────────────── model/selection.rs ───────────────
// Мультивыделение списка: якорь + последний клик (Ctrl/Shift — M2).

use std::collections::BTreeSet;

#[derive(Debug, Default, Clone)]
pub struct Selection {
    /// Индексы выбранных элементов.
    pub items: BTreeSet<usize>,
    /// Якорь для Shift-диапазона (Select by Type / Invert — M2).
    pub anchor: Option<usize>,
}

impl Selection {
    pub fn clear(&mut self) {
        self.items.clear();
        self.anchor = None;
    }

    /// Обычный клик: единственная строка (якорь = клик).
    pub fn select_one(&mut self, index: usize) {
        self.items.clear();
        self.items.insert(index);
        self.anchor = Some(index);
    }

    pub fn toggle(&mut self, index: usize) {
        if !self.items.remove(&index) {
            self.items.insert(index);
        }
        self.anchor = Some(index);
    }

    pub fn select_range(&mut self, index: usize, len: usize) {
        let anchor = self.anchor.unwrap_or(index);
        self.items.clear();
        let (a, b) = if anchor <= index {
            (anchor, index)
        } else {
            (index, anchor)
        };
        for i in a..=b.min(len.saturating_sub(1)) {
            self.items.insert(i);
        }
    }

    pub fn select_all(&mut self, len: usize) {
        self.items = (0..len).collect();
        self.anchor = self.items.first().copied();
    }

    pub fn deselect_all(&mut self) {
        self.clear();
    }

    pub fn invert(&mut self, len: usize) {
        let old = std::mem::take(&mut self.items);
        self.items = (0..len).filter(|i| !old.contains(i)).collect();
    }

    pub fn contains(&self, index: usize) -> bool {
        self.items.contains(&index)
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }
}

// ─────────────── model/sort.rs ───────────────
// Сортировка списка — семантика `PanelSort.cpp` (ip7z/7zip):
// - папки всегда перед файлами (CompareItems: isDir1 != isDir2 → -1/1);
// - сравнение по свойству; при равенстве — по имени (natural), затем
//   kpidPrefix; стабильный порядок = порядок загрузки;
// - направление применяется ко всему результату, включая tie-break
//   (`return panel->_ascending ? res : -res`);
// - «Unsorted» (kpidNoProperty) — порядок загрузки (MyCompare индексов);
// - клик по уже активной колонке — переключение направления; новая
//   колонка — по возрастанию, кроме Size/Packed/CTime/ATime/MTime
//   (SortItemsWithPropID: сначала по убыванию).

use std::cmp::Ordering;

use crate::fs::compare_file_names;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortProp {
    Name,        // kpidName
    Extension,   // kpidExtension (меню «Type»)
    Size,        // kpidSize
    MTime,       // kpidMTime (меню «Date»)
    CTime,       // kpidCTime
    Comment,     // kpidComment
    NumSubDirs,  // kpidNumSubDirs
    NumSubFiles, // kpidNumSubFiles
    Prefix,      // kpidPrefix
    NoProperty,  // kpidNoProperty (меню «Unsorted»)
}

/// Идентификатор для radio-галочек меню (MyLoadMenu.cpp:71-83).
impl SortProp {
    pub fn sort_id(self) -> &'static str {
        match self {
            SortProp::Name => "Name",
            SortProp::Extension => "Type",
            SortProp::MTime => "Modified",
            SortProp::Size => "Size",
            SortProp::NoProperty => "None",
            _ => "Name",
        }
    }

    /// Новое свойство стартует по убыванию (PanelSort.cpp:232-240).
    pub fn default_ascending(self) -> bool {
        !matches!(self, SortProp::Size | SortProp::CTime | SortProp::MTime)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortState {
    pub prop: SortProp,
    pub ascending: bool,
}

impl Default for SortState {
    fn default() -> Self {
        // InitColumns (PanelItems.cpp:258-266): FS → kpidName, Ascending=true.
        Self {
            prop: SortProp::Name,
            ascending: true,
        }
    }
}

impl SortState {
    /// SortItemsWithPropID (PanelSort.cpp:220-245).
    pub fn request(&mut self, prop: SortProp) {
        if self.prop == prop {
            self.ascending = !self.ascending;
        } else {
            self.prop = prop;
            self.ascending = prop.default_ascending();
        }
    }

    /// Применить к списку (CompareItems, PanelSort.cpp:180-216): свойство →
    /// имя (kpidName) → префикс → индекс загрузки (MyCompare(lParam1, lParam2)).
    /// Возвращает маппинг «старый индекс → новый» (для выделения).
    /// Имена нормализуются в memcmp-ключи (одна арена): сортировка 100k —
    /// ~15 мс вместо 50+ мс на компараторе с natural-сравнением (perf.rs).
    pub fn apply(&self, entries: &mut [FsEntry]) -> Vec<usize> {
        if self.prop == SortProp::NoProperty {
            // MyCompare(lParam1, lParam2) — порядок загрузки.
            return (0..entries.len()).collect();
        }
        let ascending = self.ascending;
        let prop = self.prop;
        // Арена ключей имён: natural-порядок == лексикографический порядок
        // ключей (цифровая цепочка → 0x31 «цифра», длина без ведущих нулей,
        // цифры; прочие символы → UTF-8 первого to_uppercase).
        let mut arena: Vec<u8> = Vec::with_capacity(entries.len() * 16);
        let mut nk: Vec<(u32, u32)> = Vec::with_capacity(entries.len());
        for e in entries.iter() {
            let start = arena.len() as u32;
            push_name_key(&mut arena, &e.name);
            nk.push((start, arena.len() as u32 - start));
        }
        struct Key<'a> {
            rank: u8,    // 0 = папка, 1 = файл (папки всегда первы)
            has: u8,     // 1 = время задано (VT_EMPTY < VT_FILETIME)
            num: u64,    // Size; время — нс от UNIX_EPOCH
            sk: &'a str, // значение свойства (Extension/Comment)
            nk: (u32, u32),
            idx: usize,
        }
        fn time_num(t: Option<std::time::SystemTime>) -> (u8, u64) {
            // has: VT_EMPTY (0) < VT_FILETIME (64) — None < Some (cmp_time).
            match t {
                Some(t) => {
                    let d = t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
                    (
                        1,
                        d.as_secs()
                            .saturating_mul(1_000_000_000)
                            .saturating_add(d.subsec_nanos() as u64),
                    )
                }
                None => (0, 0),
            }
        }
        let mut keys: Vec<Key> = entries
            .iter()
            .enumerate()
            .map(|(idx, e)| {
                let (has, num) = match prop {
                    SortProp::Size => (0, if e.is_dir { 0 } else { e.size }),
                    SortProp::MTime => time_num(e.modified),
                    SortProp::CTime => time_num(e.created),
                    _ => (0, 0),
                };
                let sk = match prop {
                    SortProp::Extension => extension_ptr(&e.name),
                    SortProp::Comment => e.comment.as_str(),
                    _ => "",
                };
                Key {
                    rank: (!e.is_dir) as u8,
                    has,
                    num,
                    sk,
                    nk: nk[idx],
                    idx,
                }
            })
            .collect();
        keys.sort_unstable_by(|a, b| {
            if a.rank != b.rank {
                return a.rank.cmp(&b.rank);
            }
            // 2) свойство; 3) имя (kpidName); префикс в обычном списке пуст.
            let mut res = match prop {
                SortProp::Name => cmp_nk(&arena, a.nk, b.nk),
                SortProp::Extension => compare_file_names(a.sk, b.sk),
                SortProp::Size => a.num.cmp(&b.num),
                SortProp::MTime | SortProp::CTime => (a.has, a.num).cmp(&(b.has, b.num)),
                SortProp::Comment => cmp_str_ci(a.sk, b.sk),
                SortProp::NumSubDirs | SortProp::NumSubFiles | SortProp::Prefix => Ordering::Equal,
                SortProp::NoProperty => Ordering::Equal,
            };
            if res == Ordering::Equal {
                res = cmp_nk(&arena, a.nk, b.nk);
            }
            if res == Ordering::Equal {
                res = a.idx.cmp(&b.idx);
            }
            // 4) направление — на весь результат (не на ранг папок).
            if ascending { res } else { res.reverse() }
        });
        let order: Vec<usize> = keys.iter().map(|k| k.idx).collect();
        permute(entries, &order)
    }
}

/// Сравнение ключей имён в арене (memcmp).
fn cmp_nk(arena: &[u8], a: (u32, u32), b: (u32, u32)) -> Ordering {
    let x = &arena[a.0 as usize..(a.0 + a.1) as usize];
    let y = &arena[b.0 as usize..(b.0 + b.1) as usize];
    x.cmp(y)
}

/// Ключ natural-порядка имени в арену (эквивалент compare_file_names):
/// цифровая цепочка без ведущих нулей → 0x31 «цифра», длина (u8), цифры;
/// прочие символы → UTF-8 первого символа to_uppercase. Маркер 0x31 лежит
/// ровно между «цифра > препинание» и «цифра < буква» — края сравнений
/// «цепочка против обычного символа» совпадают с компаратором.
fn push_name_key(arena: &mut Vec<u8>, name: &str) {
    let mut it = name.chars().peekable();
    while let Some(&c) = it.peek() {
        if c.is_ascii_digit() {
            while it.peek() == Some(&'0') {
                it.next();
            }
            let start = arena.len();
            arena.push(b'1');
            arena.push(0); // длина — заполнится ниже
            let mut len = 0u8;
            while let Some(&d) = it.peek() {
                if d.is_ascii_digit() {
                    arena.push(d as u8);
                    it.next();
                    len = len.saturating_add(1);
                } else {
                    break;
                }
            }
            arena[start + 1] = len;
        } else {
            it.next();
            let u = c.to_uppercase().next().unwrap_or(c);
            let mut buf = [0u8; 4];
            arena.extend_from_slice(u.encode_utf8(&mut buf).as_bytes());
        }
    }
}

/// Перестановка: result[k] = old[order[k]] (gather) — циклы swap'ов
/// по обратной перестановке, без unsafe и клонирования строк.
/// Возвращает маппинг «старый индекс → новый».
fn permute(entries: &mut [FsEntry], order: &[usize]) -> Vec<usize> {
    let n = entries.len();
    let mut inv = vec![0usize; n];
    for (k, &src) in order.iter().enumerate() {
        inv[src] = k;
    }
    for i in 0..n {
        while inv[i] != i {
            let j = inv[i];
            entries.swap(i, j);
            inv.swap(i, j);
        }
    }
    inv
}

fn cmp_str_ci(a: &str, b: &str) -> Ordering {
    // MyStringCompareNoCase: побайтовый ASCII-путь (компаратор сортировки
    // дергается n·log n раз — каждый такт на счету); не-ASCII с границы
    // символа — сравнение лент to_uppercase ('ß' → «SS»).
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let n = x.len().min(y.len());
    let mut i = 0;
    while i < n {
        let (c1, c2) = (x[i], y[i]);
        if c1.is_ascii() && c2.is_ascii() {
            let u1 = if c1.is_ascii_lowercase() { c1 - 32 } else { c1 };
            let u2 = if c2.is_ascii_lowercase() { c2 - 32 } else { c2 };
            if u1 != u2 {
                return u1.cmp(&u2);
            }
        } else {
            // Равные префиксы байт держат границы char — срезы корректны.
            return cmp_upper_lents(&a[i..], &b[i..]);
        }
        i += 1;
    }
    x.len().cmp(&y.len())
}

/// Сравнение лент to_uppercase (мульти-символьные раскрытия).
fn cmp_upper_lents(a: &str, b: &str) -> Ordering {
    let mut x = a.chars().flat_map(char::to_uppercase);
    let mut y = b.chars().flat_map(char::to_uppercase);
    loop {
        match (x.next(), y.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(c1), Some(c2)) => {
                if c1 != c2 {
                    return c1.cmp(&c2);
                }
            }
        }
    }
}

/// GetExtensionPtr (PanelSort.cpp:74-78): подстрока от последней точки
/// (вместе с точкой); без точки — пустая строка.
fn extension_ptr(name: &str) -> &str {
    match name.rfind('.') {
        Some(pos) => &name[pos..],
        None => "",
    }
}

// ─────────────── model/panel.rs ───────────────
// Состояние одной файловой панели (CPanel: Panel.h:355-444, App.cpp:316-318).
// Каждая панель независима: путь, список (std::fs — не мок), выделение,
// сортировка (PanelSort.cpp), режим вида (CListMode хранится per-panel),
// Back/Forward история и состояние адресной строки.

use crate::fs::{self, FsEntry};

/// Просмотр архива как папки (App.cpp OpenItemInside): листинг `7z l -slt`.
#[derive(Debug, Clone)]
pub struct ArchiveState {
    /// Путь архива на диске.
    pub arc_path: PathBuf,
    /// Принудительный тип («Open as archive» → `-t<тип>`).
    pub type_hint: Option<String>,
    pub items: Vec<crate::compress::ArcEntry>,
    /// Текущая папка внутри архива: "dir/sub/" (пусто = корень).
    pub cwd: String,
    /// Внешний архив для вложенных архивов (цепочка выхода, 7zFM).
    pub outer: Option<Box<ArchiveState>>,
}

impl ArchiveState {
    /// Дети текущей папки как записи панели (по одному уровню).
    pub fn children(&self) -> Vec<FsEntry> {
        use std::collections::BTreeMap;
        let mut dirs: BTreeMap<String, ()> = BTreeMap::new();
        let mut files: Vec<FsEntry> = Vec::new();
        for it in &self.items {
            let Some(rest) = it.rel.strip_prefix(&self.cwd) else {
                continue;
            };
            if rest.is_empty() {
                continue;
            }
            if let Some((dir, _)) = rest.split_once('/') {
                dirs.entry(dir.to_string()).or_default();
            } else if it.is_dir {
                dirs.entry(rest.to_string()).or_default();
            } else {
                files.push(FsEntry {
                    name: rest.to_string(),
                    is_dir: false,
                    size: it.size,
                    modified: it.modified,
                    created: None,
                    comment: String::new(),
                });
            }
        }
        let mut out: Vec<FsEntry> = dirs
            .into_keys()
            .map(|name| FsEntry {
                name,
                is_dir: true,
                size: 0,
                modified: None,
                created: None,
                comment: String::new(),
            })
            .collect();
        out.extend(files);
        out
    }

    /// Полный путь внутри архива для имени в текущей папке.
    pub fn rel_of(&self, name: &str) -> String {
        format!("{}{}", self.cwd, name)
    }
}

#[derive(Debug, Clone)]
pub struct PanelState {
    pub path: PathBuf,
    pub entries: Vec<FsEntry>,
    pub selection: Selection,
    pub sort: SortState,
    pub history: History,
    pub address_input: String,
    pub history_open: bool,
    /// Режим вида 0..=3 (Large/Small/List/Details) — kStyles (Panel.cpp:46),
    /// дефолт 3 = Details (Panel.h:620, resource.rc:107).
    pub view_mode: u8,
    /// Видимость колонок по индексам FS_COLUMNS (ShowColumnsContextMenu,
    /// PanelItems.cpp:1396-1440: Name — MF_GRAYED, всегда видима).
    pub visible_cols: [bool; 8],
    /// Ширины колонок (px), 0 = штатная ширина FS_COLUMNS; у Name 0 =
    /// гибкая (заполняет остаток, Explorer-style). Меняются перетаскиванием
    /// границы заголовка (HDN_BEGINTRACK/HDN_DIVIDERDBLCLK: 220-240).
    pub col_w: [f32; 8],
    /// Открытое контекстное меню заголовков: позиция (x, y) в окне.
    pub cols_menu: Option<(f32, f32)>,
    /// Inline-редактор F2 (EditLabel): индекс записи + текст.
    pub rename: Option<(usize, String)>,
    /// Flat View (IDM_VIEW_FLAT_VIEW, App.cpp ChangeFlatMode): рекурсивный
    /// листинг с относительными именами.
    pub flat_view: bool,
    /// Контекстное меню списка (OnContextMenu, PanelMenu.cpp:1100):
    /// позиция (x, y) в координатах окна.
    pub context_menu: Option<(f32, f32)>,
    /// Архив, открытый как папка (None = реальный каталог).
    pub archive: Option<ArchiveState>,
}

impl Default for PanelState {
    fn default() -> Self {
        Self {
            path: PathBuf::new(),
            entries: Vec::new(),
            selection: Selection::default(),
            sort: SortState::default(),
            history: History::default(),
            address_input: String::new(),
            history_open: false,
            view_mode: 3,
            visible_cols: [true; 8],
            col_w: [0.0; 8],
            cols_menu: None,
            rename: None,
            flat_view: false,
            context_menu: None,
            archive: None,
        }
    }
}

impl PanelState {
    /// Реальная навигация: чтение каталога через std::fs (не мок).
    pub fn navigate(&mut self, path: PathBuf) {
        self.archive = None;
        let mut entries = if self.flat_view {
            // Flat View (ChangeFlatMode): рекурсивный листинг.
            fs::read_dir_recursive(&path).unwrap_or_default()
        } else {
            fs::read_dir(&path).unwrap_or_default()
        };
        self.sort.apply(&mut entries);
        self.path = path.clone();
        self.entries = entries;
        self.selection.clear();
        self.history.visit(path);
        self.address_input = self.path.to_string_lossy().into_owned();
        self.history_open = false;
    }

    /// Вход в архив как в папку (OpenItemInside): листинг уже получен.
    pub fn enter_archive(&mut self, state: ArchiveState) {
        self.archive = Some(state);
        self.archive_rebuild("");
    }

    /// Пересборка записей панели из архива для папки `cwd`.
    pub fn archive_rebuild(&mut self, cwd: &str) {
        let Some(arc) = self.archive.as_mut() else {
            return;
        };
        arc.cwd = cwd.to_string();
        let mut entries = arc.children();
        self.sort.apply(&mut entries);
        self.entries = entries;
        self.selection.clear();
        let disp = arc
            .arc_path
            .join(&*arc.cwd.replace('/', std::path::MAIN_SEPARATOR_STR));
        self.address_input = disp.to_string_lossy().into_owned();
    }

    /// Вход в папку внутри архива (имя из текущего списка).
    pub fn archive_cd(&mut self, name: &str) -> bool {
        let Some(arc) = self.archive.as_ref() else {
            return false;
        };
        let next = format!("{}{}/", arc.cwd, name);
        let stem = next.trim_end_matches('/').to_string();
        // Папка существует как запись (даже пустая) или содержит детей.
        if !arc
            .items
            .iter()
            .any(|it| it.rel == stem || it.rel.starts_with(&next))
        {
            return false;
        }
        self.archive_rebuild(&next);
        true
    }

    /// «Вверх» в архиве: из папки — на уровень; из корня — выход (false).
    pub fn archive_up(&mut self) -> bool {
        let Some(arc) = self.archive.as_ref() else {
            return false;
        };
        if arc.cwd.is_empty() {
            return false;
        }
        let mut parts: Vec<&str> = arc.cwd.trim_end_matches('/').split('/').collect();
        parts.pop();
        let parent = if parts.is_empty() {
            String::new()
        } else {
            format!("{}/", parts.join("/"))
        };
        self.archive_rebuild(&parent);
        true
    }

    /// Пересортировать, сохранив выделение по индексам через маппинг
    /// сортировки (SaveSelectedState по именам — O(n) вместо O(sel·n)).
    pub fn resort(&mut self) {
        let sel: Vec<usize> = self.selection.items.iter().copied().collect();
        let map = self.sort.apply(&mut self.entries);
        self.selection.clear();
        for old in sel {
            self.selection.items.insert(map[old]);
        }
    }

    pub fn selected_names(&self) -> Vec<String> {
        self.selection
            .items
            .iter()
            .filter_map(|&i| self.entries.get(i))
            .map(|e| e.name.clone())
            .collect()
    }

    /// Суммарный размер выделенных (статус-бар, PanelListNotify.cpp:783-795).
    pub fn selected_size(&self) -> u64 {
        self.selection
            .items
            .iter()
            .filter_map(|&i| self.entries.get(i))
            .map(|e| e.size)
            .sum()
    }

    /// Запись с фокусом (для частей 2-3 статус-бара; фокус = anchor
    /// выделения — SaveFocused аналог).
    pub fn focused_entry(&self) -> Option<&FsEntry> {
        self.selection
            .items
            .iter()
            .next()
            .and_then(|&i| self.entries.get(i))
    }

    /// Хлебные крошки для дропдауна адресной строки (PanelFolderChange.cpp:622-760):
    /// корень + компоненты пути с нарастающим отступом; индекс = глубина.
    pub fn breadcrumbs(&self) -> Vec<(usize, String, PathBuf)> {
        let mut out: Vec<(usize, String, PathBuf)> = Vec::new();
        let root = fs::root_of(&self.path);
        out.push((0, root.to_string_lossy().into_owned(), root.clone()));
        let mut cur = root.clone();
        let rel = self.path.strip_prefix(&root).unwrap_or(&self.path);
        for comp in rel.components() {
            cur.push(comp);
            out.push((
                out.len(),
                comp.as_os_str().to_string_lossy().into_owned(),
                cur.clone(),
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ключ natural-порядка обязан совпадать с compare_file_names на всех
    /// парах «хитрых» имён (цифры, нули, регистр, кириллица/ß, препинание).
    #[test]
    fn name_key_matches_compare_file_names() {
        let names = [
            "",
            "f",
            "F",
            "f0",
            "f000",
            "f1",
            "f9",
            "f10",
            "f09",
            "f0012",
            "f9x",
            "f10x",
            "a1b2",
            "a1b10",
            "a01b2",
            "File.TXT",
            "file.txt",
            "FILE2.txt",
            "file10.txt",
            "file9.txt",
            "z",
            "Z",
            "z1",
            "Z02",
            "x-y",
            "x_y",
            "x y",
            "x.y",
            "x5",
            "x#",
            "x@",
            "x:",
            "x~",
            "x!",
            "ßs",
            "s",
            "1",
            "12",
            "012",
            "9",
            "09",
            "009x",
            "9x",
            "2026-11-24",
            "2026-11-9",
        ];
        let mut arenas = Vec::new();
        for n in names {
            let mut a = Vec::new();
            push_name_key(&mut a, n);
            arenas.push(a);
        }
        for (i, x) in names.iter().enumerate() {
            for (j, y) in names.iter().enumerate() {
                let by_key = arenas[i].cmp(&arenas[j]);
                let by_cmp = crate::fs::compare_file_names(x, y);
                assert_eq!(
                    by_key, by_cmp,
                    "имена {x:?} vs {y:?}: ключ {by_key:?}, компаратор {by_cmp:?}"
                );
            }
        }
    }
}

#[cfg(test)]
mod drag_tests {
    use super::*;

    /// Протяжка ЛКМ (drag-select): якорь = строка нажатия (select_one),
    /// движение шлёт select_range от якоря — контракт details_list.
    #[test]
    fn drag_select_anchor_contract() {
        let mut sel = Selection::default();
        sel.select_one(3);
        assert_eq!(sel.anchor, Some(3));
        // Протяжка вниз до 5 → {3,4,5}.
        sel.select_range(5, 10);
        assert_eq!(sel.items.iter().copied().collect::<Vec<_>>(), vec![3, 4, 5]);
        // Протяжка вверх до 1 → {1,2,3} (якорь остаётся 3).
        sel.select_range(1, 10);
        assert_eq!(sel.items.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
    }
}
