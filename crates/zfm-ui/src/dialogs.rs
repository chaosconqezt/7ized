// ─────────────── dialogs/mod.rs ───────────────
// Диалоги (M3/M4): Add to Archive, Extract, Options, Progress, Copy/Move,
// Rename, Delete, Split, Combine, Properties, Checksum, Folders History,
// About, Benchmark и др. — по `docs/inventory.md` §5-7.
//
// M1: каталог существует, модалки не открываются (роутинг в `app.rs`).

/// Идентификаторы модальных оверлеев (роутинг в app.rs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogId {
    AddToArchive,
    Extract,
    Options,
    Progress,
    CopyMove,
    Rename,
    Delete,
    Split,
    Combine,
    Properties,
    Checksum,
    FoldersHistory,
    About,
    Benchmark,
    Password,
    SelectMask,
}

// ─────────────── dialogs/add_archive.rs ───────────────
// Диалог «Add to Archive» (IDD_COMPRESS, UI/GUI/CompressDialog.rc;
// логика — CompressDialog.cpp, порт в `model/compress.rs`).
//
// Поведение: матрица форматов 7z/Zip/GZip/BZip2/xz/Tar — выбор формата
// перестраивает комбо уровней/методов/словарей/слов/солида/потоков и
// группы Options/Encryption (kFF_*); любое изменение пересчитывает
// «Memory usage for Compressing/Decompressing»; OK — валидация (OnOK:
// пароли, память, путь) → Outcome::Ok с путём архива; Cancel — закрыть.

use iced::widget::{
    checkbox, column, container, mouse_area, pick_list, radio, row, scrollable, text, text_input,
};
use iced::{Element, Length, Padding};

use crate::theme::{self, TEXT_SIZE};
use crate::widgets::no_hand;
use zfm_core::compress::{self, FormatInfo, MemUse, Method, ValidationError};

pub const ADD_W: f32 = 660.0;
pub const ADD_H: f32 = 540.0;

/// Состояние диалога (Info + выбранное в комбо).
#[derive(Debug, Clone)]
pub struct AddArchiveState {
    pub folder: String,
    pub name: String,
    pub format: usize,
    pub level: usize,
    pub method: usize,
    pub dict: usize,
    pub order: usize,
    pub solid: usize,
    pub threads: usize,
    pub mem_use: usize,
    pub sfx: bool,
    pub shared: bool,
    pub del_after: bool,
    pub enc_names: bool,
    pub show_password: bool,
    pub password1: String,
    pub password2: String,
    /// 0 = ZipCrypto, 1 = AES-256 (только Zip).
    pub enc_method: usize,
    pub update_mode: usize,
    pub path_mode: usize,
    pub volume: String,
    pub params: String,
    /// Текст ошибки валидации (красная строка над кнопками).
    pub error: String,
}

#[derive(Debug, Clone)]
pub enum AddMsg {
    Name(String),
    Password1(String),
    Password2(String),
    Volume(String),
    Params(String),
    Format(usize),
    Level(usize),
    Method(usize),
    Dict(usize),
    Order(usize),
    Solid(usize),
    Threads(usize),
    MemUse(usize),
    EncMethod(usize),
    UpdateMode(usize),
    PathMode(usize),
    Sfx,
    Shared,
    DelAfter,
    EncNames,
    ShowPassword,
    Ok,
    Cancel,
    /// Перехват колеса на подложке модалки (без действия).
    Backdrop,
}

/// Итог обработки события (app.rs применяет).
pub enum Outcome {
    None,
    /// OK прошёл валидацию: закрыть + статус «Compressing to … (UI only)».
    Ok {
        arc_path: String,
    },
    /// Валидация не прошла — диалог остаётся (error уже в состоянии).
    Invalid,
    /// Cancel / Esc — закрыть без действий.
    Cancel,
}

pub const UPDATE_MODES: [&str; 4] = [
    "Add and replace files",
    "Update existing files",
    "Refresh existing files",
    "Synchronize existing files",
];
pub const PATH_MODES: [&str; 3] = ["Relative paths", "Full paths", "Absolute paths"];
pub const ENC_METHODS: [&str; 2] = ["ZipCrypto", "AES-256"];

impl AddArchiveState {
    pub fn new(folder: String, name: String) -> Self {
        Self {
            folder,
            name,
            format: compress::format_index(compress::Format::SevenZip),
            level: 0, // подставится «5 - Normal» после синхронизации
            method: 0,
            dict: 0,
            order: 0,
            solid: 0,
            threads: 0,
            mem_use: 0,
            sfx: false,
            shared: false,
            del_after: false,
            enc_names: true,
            show_password: false,
            password1: String::new(),
            password2: String::new(),
            enc_method: 0,
            update_mode: 0,
            path_mode: 0,
            volume: String::new(),
            params: String::new(),
            error: String::new(),
        }
        .with_default_level()
    }

    /// Дефолт уровня — 5 «Normal» (SetLevel2: level = 5).
    fn with_default_level(mut self) -> Self {
        let items = compress::level_items(self.info());
        self.level = items.iter().position(|(v, _)| *v == 5).unwrap_or(0);
        self
    }

    pub fn info(&self) -> &'static FormatInfo {
        &compress::FORMATS[self.format]
    }

    pub fn level_value(&self) -> u8 {
        compress::level_items(self.info())
            .get(self.level)
            .map(|(v, _)| *v)
            .unwrap_or(5)
    }

    pub fn method_items(&self) -> Vec<(Option<Method>, String)> {
        let level = self.level_value();
        if level == 0 && self.info().format != compress::Format::Tar {
            return Vec::new(); // Store: комбо метода пусто (SetMethod2)
        }
        compress::method_items(self.info(), self.sfx)
    }

    pub fn resolved_method(&self) -> Option<Method> {
        self.method_items().get(self.method).and_then(|(m, _)| *m)
    }

    /// Фактический метод (GetMethod→BEST_METHOD): auto = первый метод
    /// списка (SetMethod2 m==0; 7z→LZMA2, Zip/GZip→Deflate, …).
    pub fn effective_method(&self) -> Option<Method> {
        self.resolved_method()
            .or_else(|| compress::auto_method(self.info(), self.sfx))
    }

    pub fn dict_items(&self) -> Vec<Option<u64>> {
        match self.effective_method() {
            Some(m) => compress::dict_items(m, self.level_value()),
            None => Vec::new(),
        }
    }

    pub fn resolved_dict(&self) -> u64 {
        let items = self.dict_items();
        let auto = self
            .effective_method()
            .map(|m| compress::auto_dict(m, self.level_value()))
            .unwrap_or(0);
        items
            .get(self.dict.min(items.len().saturating_sub(1)))
            .copied()
            .unwrap_or(None)
            .unwrap_or(auto)
    }

    pub fn order_items(&self) -> Vec<Option<u32>> {
        match self.effective_method() {
            Some(m) => compress::order_items(m),
            None => Vec::new(),
        }
    }

    pub fn resolved_order(&self) -> u32 {
        let items = self.order_items();
        let auto = self
            .effective_method()
            .map(|m| compress::auto_order(m, self.level_value()))
            .unwrap_or(1);
        items
            .get(self.order.min(items.len().saturating_sub(1)))
            .copied()
            .unwrap_or(None)
            .unwrap_or(auto)
    }

    pub fn solid_items(&self) -> Vec<Option<u64>> {
        compress::solid_items(self.info(), self.level_value())
    }

    pub fn resolved_threads(&self) -> u32 {
        let max = compress::thread_max(self.info(), self.resolved_method());
        let cpus = compress::cpu_count().min(max).max(1);
        if self.threads == 0 {
            cpus
        } else {
            (self.threads as u32).min(max).max(1)
        }
    }

    pub fn mem_use_items(&self) -> Vec<MemUse> {
        compress::mem_use_items()
    }

    /// (сжатие, распаковка) по текущим параметрам.
    pub fn mem(&self) -> (u64, u64) {
        compress::mem_usage(
            self.info(),
            self.effective_method(),
            self.level_value(),
            self.resolved_dict(),
            self.resolved_threads(),
        )
    }

    /// Лимит (Get_MemUse_Bytes): выбранный MemUse или auto 80%.
    pub fn mem_limit(&self) -> u64 {
        let (_, reduced, _) = compress::ram_info();
        let items = self.mem_use_items();
        let mu = items.get(self.mem_use).copied().unwrap_or(MemUse::Auto80);
        compress::mem_use_bytes(mu, reduced).max(1)
    }

    /// Строка «N MB / limit / RAM» (PrintMemUsage IDT_COMPRESS_MEMORY_VALUE).
    pub fn mem_comp_display(&self) -> String {
        let (comp, _) = self.mem();
        let mut s = compress::mem_display(comp);
        if self.info().flags & compress::flags::MEM_USE != 0 {
            let (ram, reduced, auto) = compress::ram_info();
            let items = self.mem_use_items();
            let mu = items.get(self.mem_use).copied().unwrap_or(MemUse::Auto80);
            let limit = match mu {
                MemUse::Auto80 => auto,
                _ => compress::mem_use_bytes(mu, reduced),
            };
            s.push_str(&format!(" / {}", compress::mem_display(limit)));
            s.push_str(&format!(" / {}", compress::mem_display(ram)));
        }
        s
    }

    pub fn mem_de_display(&self) -> String {
        let (_, de) = self.mem();
        compress::mem_display(de)
    }

    /// Итоговое имя архива (папка + имя) и проверка (OnOK).
    pub fn check(&self) -> Result<String, ValidationError> {
        let is_zip = self.info().format == compress::Format::Zip;
        let aes = is_zip && self.enc_method == 1;
        let (comp, _) = self.mem();
        compress::validate(
            &self.name,
            is_zip,
            aes,
            &self.password1,
            &self.password2,
            self.show_password,
            comp,
            self.mem_limit(),
        )?;
        let mut path = self.folder.clone();
        if !path.is_empty() && !path.ends_with('/') && !path.ends_with('\\') {
            path.push('/');
        }
        path.push_str(self.name.trim());
        Ok(path)
    }
}

/// Обработка события диалога (без побочных эффектов приложения).
pub fn add_update(state: &mut AddArchiveState, msg: AddMsg) -> Outcome {
    state.error.clear();
    match msg {
        AddMsg::Name(v) => state.name = v,
        AddMsg::Password1(v) => state.password1 = v,
        AddMsg::Password2(v) => state.password2 = v,
        AddMsg::Volume(v) => state.volume = v,
        AddMsg::Params(v) => state.params = v,
        AddMsg::Format(i) => {
            state.format = i.min(compress::FORMATS.len() - 1);
            // Смена формата: метод/словарь/слово — сброс на auto
            // (FormatChanged → SetMethod2 без сохранения).
            state.method = 0;
            state.dict = 0;
            state.order = 0;
            state.solid = 0;
            // Замена расширения (SetArchiveName2).
            let ext = if state.sfx { "exe" } else { state.info().ext };
            state.name = compress::replace_arc_ext(&state.name, ext);
        }
        AddMsg::Level(i) => {
            state.level = i;
            state.dict = 0;
            state.order = 0;
        }
        AddMsg::Method(i) => {
            state.method = i;
            state.dict = 0;
            state.order = 0;
        }
        AddMsg::Dict(i) => state.dict = i,
        AddMsg::Order(i) => state.order = i,
        AddMsg::Solid(i) => state.solid = i,
        AddMsg::Threads(i) => state.threads = i,
        AddMsg::MemUse(i) => state.mem_use = i,
        AddMsg::EncMethod(i) => state.enc_method = i,
        AddMsg::UpdateMode(i) => state.update_mode = i,
        AddMsg::PathMode(i) => state.path_mode = i,
        AddMsg::Sfx => {
            state.sfx = !state.sfx;
            // CheckSFXNameChange: .exe ↔ расширение формата.
            let ext = if state.sfx { "exe" } else { state.info().ext };
            state.name = compress::replace_arc_ext(&state.name, ext);
        }
        AddMsg::Shared => state.shared = !state.shared,
        AddMsg::DelAfter => state.del_after = !state.del_after,
        AddMsg::EncNames => state.enc_names = !state.enc_names,
        AddMsg::ShowPassword => state.show_password = !state.show_password,
        AddMsg::Ok => {
            return match state.check() {
                Ok(arc_path) => Outcome::Ok { arc_path },
                Err(e) => {
                    state.error = e.message();
                    Outcome::Invalid
                }
            };
        }
        AddMsg::Cancel => return Outcome::Cancel,
        // Колесо по подложке — перехват, без действия.
        AddMsg::Backdrop => {}
    }
    Outcome::None
}

// ─────────────────────────── Вид ───────────────────────────

fn add_label<'a, M: Clone + 'a>(t: &str) -> Element<'a, M> {
    // '&' — mnemonic .rc; в M5 будет подчёркивание, пока — без '&'.
    text(t.replace('&', ""))
        .size(TEXT_SIZE)
        .color(theme::TEXT)
        .wrapping(text::Wrapping::None)
        .into()
}

#[allow(clippy::too_many_arguments)]
fn combo<'a, M: Clone + 'a>(
    items: &[String],
    selected: usize,
    enabled: bool,
    on_pick: impl Fn(usize) -> M + Copy + 'a,
) -> Element<'a, M> {
    if items.is_empty() || !enabled {
        return container(add_label(if items.is_empty() {
            ""
        } else {
            &items[selected.min(items.len() - 1)]
        }))
        .width(Length::Fixed(150.0))
        .height(Length::Fixed(22.0))
        .padding(Padding::new(3.0).left(6.0))
        .style(|_| container::Style {
            background: Some(theme::CHROME_BG.into()),
            border: theme::border1(theme::BORDER_LIGHT),
            text_color: Some(theme::TEXT_DISABLED),
            ..Default::default()
        })
        .into();
    }
    let items_owned = items.to_vec();
    let sel = items_owned[selected.min(items_owned.len() - 1)].clone();
    let lookup = items_owned.clone();
    no_hand(
        iced::widget::pick_list(items_owned, Some(sel), move |s| {
            // Текст → индекс (первое совпадение).
            let idx = lookup.iter().position(|x| *x == s).unwrap_or(0);
            on_pick(idx)
        })
        .width(Length::Fixed(150.0))
        .text_size(TEXT_SIZE),
    )
}

fn add_field<'a, M: Clone + 'a>(
    value: &str,
    on_input: impl Fn(String) -> M + Copy + 'a,
) -> Element<'a, M> {
    text_input("", value)
        .size(TEXT_SIZE)
        .padding(4.0)
        .width(Length::Fill)
        .on_input(on_input)
        .into()
}

pub fn add_view<'a, M: Clone + 'a>(
    state: &AddArchiveState,
    map: impl Fn(AddMsg) -> M + Copy + 'a,
) -> Element<'a, M> {
    let info = state.info();
    let level_items: Vec<String> = compress::level_items(info)
        .into_iter()
        .map(|(_, s)| s)
        .collect();
    let method_items: Vec<String> = state.method_items().into_iter().map(|(_, s)| s).collect();
    let dict_items: Vec<String> = state
        .dict_items()
        .iter()
        .map(|v| match v {
            Some(v) => compress::dict_display(*v),
            None => format!("*  {}", compress::dict_display(state.resolved_dict())),
        })
        .collect();
    let order_items: Vec<String> = state
        .order_items()
        .iter()
        .map(|v| match v {
            Some(v) => v.to_string(),
            None => format!("*  {}", state.resolved_order()),
        })
        .collect();
    let solid_items: Vec<String> = state
        .solid_items()
        .iter()
        .map(|v| match v {
            None => {
                let auto =
                    compress::auto_solid(info, state.effective_method(), state.resolved_dict());
                format!("*  {}", compress::size_display(auto))
            }
            Some(compress::K_SOLID_NO) => "Non-solid".to_string(),
            Some(compress::K_SOLID_FULL) => "Solid".to_string(),
            // Значения solid_items — размеры блока (2^20..2^36), НЕ log2.
            Some(size) => compress::size_display(*size),
        })
        .collect();
    let mem_items: Vec<String> = state
        .mem_use_items()
        .iter()
        .map(|m| compress::mem_use_display(*m))
        .collect();
    let threads_max = compress::thread_max(info, state.effective_method());
    let threads_items: Vec<String> = {
        let mut v = vec![format!("*  {}", state.resolved_threads())];
        for t in 1..=threads_max.min(32) {
            v.push(t.to_string());
        }
        v
    };
    let enc_enabled = info.flags & compress::flags::ENCRYPT != 0;
    let enc_names_enabled = info.flags & compress::flags::ENCRYPT_FILE_NAMES != 0;
    let sfx_enabled = info.flags & compress::flags::SFX != 0;
    let mem_enabled = info.flags & compress::flags::MEM_USE != 0;

    // ——— Левая колонка ———
    let left = column![
        add_label("Archive &format:"),
        combo(
            &compress::FORMATS
                .iter()
                .map(|f| f.name.to_string())
                .collect::<Vec<_>>(),
            state.format,
            true,
            move |i| map(AddMsg::Format(i)),
        ),
        add_label("Compression &level:"),
        combo(&level_items, state.level, true, move |i| map(
            AddMsg::Level(i)
        )),
        add_label("Compression &method:"),
        combo(
            &method_items,
            state.method,
            !method_items.is_empty(),
            move |i| map(AddMsg::Method(i))
        ),
        add_label("&Dictionary size:"),
        combo(&dict_items, state.dict, !dict_items.is_empty(), move |i| {
            map(AddMsg::Dict(i))
        }),
        add_label("&Word size:"),
        combo(
            &order_items,
            state.order,
            !order_items.is_empty(),
            move |i| map(AddMsg::Order(i))
        ),
        add_label("&Solid Block size:"),
        combo(
            &solid_items,
            state.solid,
            !solid_items.is_empty(),
            move |i| map(AddMsg::Solid(i)),
        ),
        add_label("Number of CPU &threads:"),
        row![
            combo(
                &threads_items,
                state.threads,
                info.flags & compress::flags::MULTI_THREAD != 0,
                move |i| map(AddMsg::Threads(i))
            ),
            add_label(&format!("/ {}", compress::cpu_count())),
        ]
        .spacing(6),
        add_label("Memory usage for Compressing:"),
        combo(&mem_items, state.mem_use, mem_enabled, move |i| map(
            AddMsg::MemUse(i)
        )),
        text(state.mem_comp_display())
            .size(TEXT_SIZE)
            .color(theme::TEXT)
            .wrapping(text::Wrapping::None),
        add_label("Memory usage for Decompressing:"),
        text(state.mem_de_display())
            .size(TEXT_SIZE)
            .color(theme::TEXT)
            .wrapping(text::Wrapping::None),
        add_label("Split to &volumes, bytes:"),
        add_field(&state.volume, move |v| map(AddMsg::Volume(v))),
        add_label("Parameters:"),
        add_field(&state.params, move |v| map(AddMsg::Params(v))),
    ]
    .spacing(4);

    // ——— Правая колонка ———
    let right = column![
        add_label("&Update mode:"),
        combo(
            &UPDATE_MODES
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
            state.update_mode,
            true,
            move |i| map(AddMsg::UpdateMode(i)),
        ),
        add_label("Path mode:"),
        combo(
            &PATH_MODES.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            state.path_mode,
            true,
            move |i| map(AddMsg::PathMode(i)),
        ),
        add_label("Options"),
        no_hand(
            checkbox(state.sfx)
                .label("Create SFX archive")
                .text_size(TEXT_SIZE)
                .on_toggle_maybe(sfx_enabled.then_some(move |_| map(AddMsg::Sfx)))
        ),
        no_hand(
            checkbox(state.shared)
                .label("Compress shared files")
                .text_size(TEXT_SIZE)
                .on_toggle(move |_| map(AddMsg::Shared))
        ),
        no_hand(
            checkbox(state.del_after)
                .label("Delete files after compression")
                .text_size(TEXT_SIZE)
                .on_toggle(move |_| map(AddMsg::DelAfter))
        ),
        add_label("Encryption"),
        add_label("Enter &password:"),
        iced::widget::text_input("", &state.password1)
            .size(TEXT_SIZE)
            .padding(4.0)
            .width(Length::Fill)
            .on_input(move |v| map(AddMsg::Password1(v))),
        add_label("Reenter password:"),
        iced::widget::text_input("", &state.password2)
            .size(TEXT_SIZE)
            .padding(4.0)
            .width(Length::Fill)
            .on_input(move |v| map(AddMsg::Password2(v))),
        no_hand(
            checkbox(state.show_password)
                .label("Show Password")
                .text_size(TEXT_SIZE)
                .on_toggle(move |_| map(AddMsg::ShowPassword))
        ),
        add_label("&Encryption method:"),
        combo(
            &ENC_METHODS
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
            state.enc_method,
            enc_enabled,
            move |i| map(AddMsg::EncMethod(i)),
        ),
        no_hand(
            checkbox(state.enc_names)
                .label("Encrypt file names")
                .text_size(TEXT_SIZE)
                .on_toggle_maybe(enc_names_enabled.then_some(move |_| map(AddMsg::EncNames)),)
        ),
    ]
    .spacing(4);

    let error_line = if state.error.is_empty() {
        text("")
    } else {
        text(state.error.clone())
            .size(TEXT_SIZE)
            .color(theme::ERROR)
    };

    let buttons = row![
        mouse_area(
            container(add_label("OK"))
                .width(Length::Fixed(72.0))
                .height(Length::Fixed(22.0))
                .padding(Padding::new(3.0))
                .style(|_| container::Style {
                    background: Some(theme::chrome_bg()),
                    border: theme::border1(theme::BORDER),
                    ..Default::default()
                }),
        )
        .on_press(map(AddMsg::Ok)),
        mouse_area(
            container(add_label("Cancel"))
                .width(Length::Fixed(72.0))
                .height(Length::Fixed(22.0))
                .padding(Padding::new(3.0))
                .style(|_| container::Style {
                    background: Some(theme::chrome_bg()),
                    border: theme::border1(theme::BORDER),
                    ..Default::default()
                }),
        )
        .on_press(map(AddMsg::Cancel)),
    ]
    .spacing(8);

    let body = column![
        text(state.folder.clone())
            .size(TEXT_SIZE)
            .color(theme::ACCEL_TEXT)
            .wrapping(text::Wrapping::None),
        row![
            add_label("&Archive:"),
            add_field(&state.name, move |v| map(AddMsg::Name(v)))
        ]
        .spacing(6)
        .align_y(iced::alignment::Vertical::Center),
        scrollable(row![left, right].spacing(24))
            .width(Length::Fill)
            .height(Length::Fill),
        error_line,
        container(buttons)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Right),
    ]
    .spacing(8)
    .padding(Padding::new(12.0));

    let dialog = container(body)
        .width(Length::Fixed(ADD_W))
        .height(Length::Fixed(ADD_H))
        .style(|_| container::Style {
            background: Some(theme::CONTENT_BG.into()),
            border: theme::border1(theme::BORDER),
            ..Default::default()
        });

    // Модальная подложка (клик не проходит).
    mouse_area(
        container(dialog)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(theme::scrim()),
                ..Default::default()
            }),
    )
    .on_press(map(AddMsg::Cancel))
    .on_scroll(move |_| map(AddMsg::Backdrop))
    .into()
}

// ─────────────── dialogs/folders_history.rs ───────────────
// Диалог «Folders History» (Alt+F12) — `CListViewDialog` по
// PanelFolderChange.cpp:856-883 + ListViewDialog.cpp:230-330 и
// ListViewDialog.rc (IDD_LISTVIEW, 480×320, LVS_NOCOLUMNHEADER,
// FULLROWSELECT, caption «ListView», кнопки OK/Cancel).
//
// Поведение: клик — выбор строки; двойной клик/Enter — OK; Delete —
// удалить выбранные строки (DeleteIsAllowed); Ctrl+A — выделить всё;
// Ctrl+C — копировать пути; Esc — отмена. OK: если строки менялись —
// пересборка истории («AddString с конца», PanelFolderChange.cpp:868-877),
// затем переход к строке с фокусом (FocusedItemIndex → BindToPath).

use std::collections::BTreeSet;

use iced::mouse;

/// Дюи диалога → px (грубо: 1 dlu ≈ 1.5 px; список 480×320 по .rc).
pub const FOLDERS_W: f32 = 500.0;
pub const FOLDERS_H: f32 = 420.0;
const ROW_H: f32 = 20.0;

/// Состояние открытого диалога.
#[derive(Debug, Clone)]
pub struct FoldersDialogState {
    /// Строки списка — пути из CFolderHistory (копия).
    pub items: Vec<String>,
    pub selected: BTreeSet<usize>,
    /// FocusedItemIndex: строка, куда перейдёт панель при OK.
    pub focus: Option<usize>,
    /// StringsWereChanged — были ли правки (пересборка истории при OK).
    pub changed: bool,
}

impl FoldersDialogState {
    pub fn new(items: Vec<String>) -> Self {
        // SelectFirst (PanelFolderChange.cpp:861).
        let focus = if items.is_empty() { None } else { Some(0) };
        let selected = focus.into_iter().collect();
        Self {
            items,
            selected,
            focus,
            changed: false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum FoldersDialogMsg {
    /// Клик по строке (модификаторы — через tracked modifiers в app.rs).
    Click(usize),
    /// Двойной клик / Enter — то же, что OK.
    Activate,
    /// Delete — удалить выбранные строки.
    Delete,
    /// Ctrl+A.
    SelectAll,
    /// Ctrl+C — копировать выбранные пути.
    Copy,
    Ok,
    Cancel,
    /// Клик по подложке/колесо — ничего (модальность).
    Backdrop,
}

/// Слой модального диалога поверх главного окна.
pub fn folders_view<'a, Message: Clone + 'a>(
    state: &FoldersDialogState,
    map: impl Fn(FoldersDialogMsg) -> Message + Copy + 'a,
) -> Element<'a, Message> {
    // Строки списка (FULLROWSELECT: вся строка — выделение).
    let rows: Vec<Element<'a, Message>> = state
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let selected = state.selected.contains(&i);
            let bg = if selected {
                theme::HIGHLIGHT
            } else {
                theme::CONTENT_BG
            };
            let fg = theme::TEXT;
            let row_el = container(
                text(item.clone())
                    .size(TEXT_SIZE)
                    .color(fg)
                    .wrapping(text::Wrapping::None),
            )
            .width(Length::Fill)
            .height(Length::Fixed(ROW_H))
            .padding(Padding::new(2.0).left(6.0))
            .style(move |_| container::Style {
                background: Some(bg.into()),
                text_color: Some(fg),
                ..Default::default()
            });
            mouse_area(row_el)
                .on_press(map(FoldersDialogMsg::Click(i)))
                .on_double_click(map(FoldersDialogMsg::Activate))
                .into()
        })
        .collect();

    let list = scrollable(column(rows).width(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill);

    // Кнопки OK/Cancel (OK_CANCEL макрос .rc — справа внизу).
    let btn = |label: &'a str, msg: FoldersDialogMsg| {
        mouse_area(
            container(
                text(label)
                    .size(TEXT_SIZE)
                    .color(theme::TEXT)
                    .wrapping(text::Wrapping::None),
            )
            .width(Length::Fixed(72.0))
            .height(Length::Fixed(22.0))
            .padding(Padding::new(3.0))
            .style(|_| container::Style {
                background: Some(theme::chrome_bg()),
                border: theme::border1(theme::BORDER),
                text_color: Some(theme::TEXT),
                ..Default::default()
            }),
        )
        .on_press(map(msg))
    };
    let buttons = container(
        row![
            btn("OK", FoldersDialogMsg::Ok),
            btn("Cancel", FoldersDialogMsg::Cancel),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding(Padding::new(8.0))
    .align_x(iced::alignment::Horizontal::Right);

    // Рамка диалога + заголовок «ListView» (caption из .rc).
    let dialog = container(column![
        container(
            text("ListView")
                .size(TEXT_SIZE)
                .color(theme::TEXT)
                .wrapping(text::Wrapping::None),
        )
        .width(Length::Fill)
        .height(Length::Fixed(24.0))
        .padding(Padding::new(4.0).left(8.0))
        .style(|_| container::Style {
            background: Some(theme::chrome_bg()),
            ..Default::default()
        }),
        container(list)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding::new(8.0)),
        buttons,
    ])
    .width(Length::Fixed(FOLDERS_W))
    .height(Length::Fixed(FOLDERS_H))
    .style(|_| container::Style {
        background: Some(theme::CONTENT_BG.into()),
        border: theme::border1(theme::BORDER),
        ..Default::default()
    });

    // Подложка: клики/колесо не проходят под диалог (модальность Win32).
    let backdrop = mouse_area(
        container(dialog)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(theme::scrim()),
                ..Default::default()
            }),
    )
    .on_press(map(FoldersDialogMsg::Cancel))
    .on_scroll(move |_| map(FoldersDialogMsg::Backdrop))
    .interaction(mouse::Interaction::None);

    backdrop.into()
}

// ─────────────── dialogs/m4.rs ───────────────
// M4-диалоги (строго по .rc FileManager):
// Confirm (MessageBox: Delete/Split/ошибки), CopyDialog (Copy/Move To),
// SplitDialog, ComboDialog (Combine/Comment), ListViewDialog (Properties,
// Checksum information), OptionsDialog (6 страниц), AboutDialog.

use zfm_core::model::{Prefs, WorkFolder};

// ─────────────────────────── Состояния ───────────────────────────

/// MessageBox (DeleteItems:241, SplitConfirm, ошибки) — MB_YESNOCANCEL/OK.
#[derive(Debug, Clone)]
pub struct ConfirmState {
    pub title: String,
    pub text: String,
    /// true = Yes/No/Cancel, false = только OK.
    pub yes_no: bool,
}

/// CopyDialog.rc: Title=Copy/Move, Static=«Copy to:»/«Move to:», Info, Value.
#[derive(Debug, Clone)]
pub struct CopyState {
    pub move_mode: bool,
    pub dest: String,
    pub info: String,
}

/// SplitDialog.rc: «Split File», «&Split to:», «Split to &volumes, bytes:».
#[derive(Debug, Clone)]
pub struct SplitState {
    pub file_name: String,
    pub path: String,
    pub volume: String,
    pub error: String,
}

/// ComboDialog.rc (Combine/Comment): m4_label + editable combo.
#[derive(Debug, Clone)]
pub struct ComboState {
    pub title: String,
    pub label: String,
    pub value: String,
}

/// ListViewDialog.rc: список Name/Value без заголовков колонок.
#[derive(Debug, Clone)]
pub struct ListState {
    pub title: String,
    pub rows: Vec<(String, String)>,
}

/// OptionsDialog.cpp:34-39 — 6 страниц.
#[derive(Debug, Clone)]
pub struct OptionsState {
    pub tab: usize,
    // System
    pub associate: Vec<String>,
    // Menu
    pub integrate_menu: bool,
    pub integrate_32bit: bool,
    pub cascaded_menu: bool,
    pub icon_in_menu: bool,
    pub elim_dup_root: bool,
    pub zone_mode: usize, // combo Propagate Zone.Id
    // Folders
    pub work_mode: usize, // 0=SystemTemp 1=Current 2=Specified
    pub work_path: String,
    pub work_removable: bool,
    // Editor
    pub viewer: String,
    pub editor: String,
    pub diff: String,
    // Settings
    pub show_dots: bool,
    pub show_icons: bool,
    pub full_row: bool,
    pub show_grid: bool,
    pub single_click: bool,
    pub alt_selection: bool,
    pub show_sys_menu: bool,
    pub large_pages: bool,
    pub ram_set: bool,
    pub ram_gb: String,
    // Lang
    pub lang: usize,
}

impl OptionsState {
    pub fn from_prefs(p: &Prefs) -> Self {
        Self {
            tab: 0,
            associate: ["7z", "zip", "rar", "tar", "gz", "bz2", "xz", "cab"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            integrate_menu: false,
            integrate_32bit: false,
            cascaded_menu: false,
            icon_in_menu: false,
            elim_dup_root: false,
            zone_mode: 0,
            work_mode: match p.work_folder_mode {
                WorkFolder::SystemTemp => 0,
                WorkFolder::Current => 1,
                WorkFolder::Specified => 2,
            },
            work_path: p.work_folder_path.to_string_lossy().into_owned(),
            work_removable: p.work_for_removable_only,
            viewer: p.viewer_path.clone(),
            editor: p.editor_path.clone(),
            diff: p.diff_path.clone(),
            show_dots: p.show_dots_item,
            show_icons: p.show_real_file_icons,
            full_row: p.full_row_select,
            show_grid: p.show_grid_lines,
            single_click: p.single_click,
            alt_selection: p.alternative_selection,
            show_sys_menu: p.show_system_menu,
            large_pages: p.large_memory_pages,
            ram_set: false,
            ram_gb: "4".to_string(),
            lang: 0,
        }
    }

    /// OK → применить к Prefs (MyPropertySheet res != 0).
    pub fn apply(&self, p: &mut Prefs) {
        p.work_folder_mode = match self.work_mode {
            0 => WorkFolder::SystemTemp,
            1 => WorkFolder::Current,
            _ => WorkFolder::Specified,
        };
        p.work_folder_path = self.work_path.clone().into();
        p.work_for_removable_only = self.work_removable;
        p.viewer_path = self.viewer.clone();
        p.editor_path = self.editor.clone();
        p.diff_path = self.diff.clone();
        p.show_dots_item = self.show_dots;
        p.show_real_file_icons = self.show_icons;
        p.full_row_select = self.full_row;
        p.show_grid_lines = self.show_grid;
        p.single_click = self.single_click;
        p.alternative_selection = self.alt_selection;
        p.show_system_menu = self.show_sys_menu;
        p.large_memory_pages = self.large_pages;
    }
}

/// AboutDialog.rc: версия/дата/copyright + «7-Zip is free software».
#[derive(Debug, Clone, Default)]
pub struct AboutState;

/// CComboDialog (ComboDialog.rc) для Create/Select/Deselect/Comment:
/// title + m4_label + editable value (BrowseDialog.cpp:1121, PanelSelect.cpp:154,
/// PanelOperations.cpp:426, 487).
#[derive(Debug, Clone)]
pub struct PromptState {
    pub title: String,
    pub label: String,
    pub value: String,
    pub purpose: PromptPurpose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptPurpose {
    Select,
    Deselect,
    CreateFolder,
    CreateFile,
    Comment,
    /// Запрос пароля архива (повтор операции с -p).
    Password,
}

/// LinkDialog.rc: Link from/to + Link Type (5 radio).
#[derive(Debug, Clone)]
pub struct LinkState {
    pub from: String,
    pub to: String,
    pub kind: usize, // 0 Hard, 1 SymFile, 2 SymDir, 3 Junction, 4 WSL
    pub error: String,
}

/// ProgressDialog2 (dev-пункт за super-mode, решение 2026-11-22):
/// статичный макет без фейкового прогресса.
#[derive(Debug, Clone)]
pub struct ProgressState {
    pub title: String,
    pub info: String,
    /// Момент старта операции (Elapsed time).
    pub started: std::time::Instant,
    /// Процент выполнения (0..=100) из потока -bsp1.
    pub pct: u32,
    /// Всего байт (0 = неизвестно).
    pub total: u64,
    /// Текущий файл.
    pub current: String,
}

#[derive(Debug, Clone)]
pub enum M4Dialog {
    Confirm(ConfirmState),
    CopyTo(CopyState),
    Split(SplitState),
    Combo(ComboState),
    Props(ListState),
    Checksum(ListState),
    Options(OptionsState),
    About(AboutState),
    Prompt(PromptState),
    Link(LinkState),
    Progress(ProgressState),
}

// ─────────────────────────── События ───────────────────────────

#[derive(Debug, Clone)]
pub enum M4Msg {
    Close,
    ConfirmYes,
    ConfirmNo,
    CopyDest(String),
    CopyOk,
    SplitPath(String),
    SplitVolume(String),
    SplitOk,
    ComboValue(String),
    ComboOk,
    OptTab(usize),
    OptWorkMode(usize),
    OptWorkPath(String),
    OptWorkRemovable,
    OptViewer(String),
    OptEditor(String),
    OptDiff(String),
    OptToggle(&'static str),
    OptRam(String),
    OptLang(usize),
    OptZone(usize),
    OptOk,
    PromptValue(String),
    PromptOk,
    LinkFrom(String),
    LinkTo(String),
    LinkKind(usize),
    LinkOk,
    /// Перехват колеса на подложке модалки (без действия).
    Backdrop,
    /// Отмена текущей операции 7z (прогресс-диалог).
    CancelOp,
}

/// Итог обработки (app.rs применяет).
pub enum Action {
    None,
    Close,
    ConfirmYes,
    ConfirmNo,
    CopyOk(String),
    SplitOk(String, String, String),
    ComboOk(String),
    OptionsOk,
    PromptOk(PromptPurpose, String),
    LinkOk(String, String, usize),
    Invalid,
}

pub fn m4_update(dlg: &mut M4Dialog, msg: M4Msg) -> Action {
    match (dlg, msg) {
        (_, M4Msg::Close) => return Action::Close,
        // Колесо по подложке — перехват, без действия.
        (_, M4Msg::Backdrop) => return Action::None,
        (M4Dialog::Confirm(_), M4Msg::ConfirmYes) => return Action::ConfirmYes,
        (M4Dialog::Confirm(_), M4Msg::ConfirmNo) => return Action::ConfirmNo,
        (M4Dialog::CopyTo(s), M4Msg::CopyDest(v)) => s.dest = v,
        (M4Dialog::CopyTo(s), M4Msg::CopyOk) => {
            return if s.dest.trim().is_empty() {
                // OnCopy:637 — пустой путь = UnsupportedOperation.
                Action::Invalid
            } else {
                Action::CopyOk(s.dest.trim().to_string())
            };
        }
        (M4Dialog::Split(s), M4Msg::SplitPath(v)) => s.path = v,
        (M4Dialog::Split(s), M4Msg::SplitVolume(v)) => s.volume = v,
        (M4Dialog::Split(s), M4Msg::SplitOk) => {
            s.error.clear();
            return if zfm_core::fs::parse_volume_sizes(&s.volume).is_none() {
                s.error = "Invalid volume size".to_string();
                Action::Invalid
            } else {
                Action::SplitOk(s.path.clone(), s.volume.clone(), s.file_name.clone())
            };
        }
        (M4Dialog::Combo(s), M4Msg::ComboValue(v)) => s.value = v,
        (M4Dialog::Combo(s), M4Msg::ComboOk) => return Action::ComboOk(s.value.clone()),
        (M4Dialog::Options(s), M4Msg::OptTab(i)) => s.tab = i,
        (M4Dialog::Options(s), M4Msg::OptZone(i)) => s.zone_mode = i,
        (M4Dialog::Options(s), M4Msg::OptWorkMode(i)) => s.work_mode = i,
        (M4Dialog::Options(s), M4Msg::OptWorkPath(v)) => s.work_path = v,
        (M4Dialog::Options(s), M4Msg::OptWorkRemovable) => s.work_removable = !s.work_removable,
        (M4Dialog::Options(s), M4Msg::OptViewer(v)) => s.viewer = v,
        (M4Dialog::Options(s), M4Msg::OptEditor(v)) => s.editor = v,
        (M4Dialog::Options(s), M4Msg::OptDiff(v)) => s.diff = v,
        (M4Dialog::Options(s), M4Msg::OptToggle(m4_field)) => match m4_field {
            "integrate" => s.integrate_menu = !s.integrate_menu,
            "integrate32" => s.integrate_32bit = !s.integrate_32bit,
            "cascaded" => s.cascaded_menu = !s.cascaded_menu,
            "icons" => s.icon_in_menu = !s.icon_in_menu,
            "elimdup" => s.elim_dup_root = !s.elim_dup_root,
            "dots" => s.show_dots = !s.show_dots,
            "icons_real" => s.show_icons = !s.show_icons,
            "fullrow" => s.full_row = !s.full_row,
            "grid" => s.show_grid = !s.show_grid,
            "singleclick" => s.single_click = !s.single_click,
            "altsel" => s.alt_selection = !s.alt_selection,
            "sysmenu" => s.show_sys_menu = !s.show_sys_menu,
            "largepages" => s.large_pages = !s.large_pages,
            "ramset" => s.ram_set = !s.ram_set,
            _ => {}
        },
        (M4Dialog::Options(s), M4Msg::OptRam(v)) => s.ram_gb = v,
        (M4Dialog::Options(s), M4Msg::OptLang(i)) => s.lang = i,
        (M4Dialog::Options(_), M4Msg::OptOk) => return Action::OptionsOk,
        (M4Dialog::Prompt(s), M4Msg::PromptValue(v)) => s.value = v,
        (M4Dialog::Prompt(s), M4Msg::PromptOk) => {
            return Action::PromptOk(s.purpose, s.value.trim().to_string());
        }
        (M4Dialog::Link(s), M4Msg::LinkFrom(v)) => s.from = v,
        (M4Dialog::Link(s), M4Msg::LinkTo(v)) => s.to = v,
        (M4Dialog::Link(s), M4Msg::LinkKind(k)) => s.kind = k,
        (M4Dialog::Link(s), M4Msg::LinkOk) => {
            if s.from.trim().is_empty() || s.to.trim().is_empty() {
                s.error = "Path must not be empty".to_string();
                return Action::Invalid;
            }
            return Action::LinkOk(s.from.trim().to_string(), s.to.trim().to_string(), s.kind);
        }
        _ => return Action::None,
    }
    Action::None
}

// ─────────────────────────── Вид ───────────────────────────

const W_COPY: f32 = 430.0;
const W_SPLIT: f32 = 400.0;
const W_COMBO: f32 = 340.0;
const W_LIST: f32 = 520.0;
const H_LIST: f32 = 330.0;
const W_OPTIONS: f32 = 580.0;
const H_OPTIONS: f32 = 430.0;

fn m4_label<'a, M: Clone + 'a>(t: impl Into<String>) -> Element<'a, M> {
    text(t.into())
        .size(TEXT_SIZE)
        .color(theme::TEXT)
        .wrapping(text::Wrapping::None)
        .into()
}

fn btn<'a, M: Clone + 'a>(caption: &str, msg: M) -> Element<'a, M> {
    // width/height ДО align_*: center_x/y в iced 0.14 перетирают размер
    // (center_x(w) == width(w).align_x(Center)) — кнопки становились
    // Fill×Fill гигантами (баг скриншотов Options/Properties/About).
    mouse_area(
        container(m4_label(caption))
            .width(Length::Shrink)
            .height(Length::Fixed(23.0))
            .padding(Padding::new(0.0).left(18.0).right(18.0))
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(|_| container::Style {
                background: Some(theme::chrome_bg()),
                border: theme::border1(theme::BORDER),
                ..Default::default()
            }),
    )
    .on_press(msg)
    .into()
}

/// Модальный слой: скрим + центрированный фикс-диалог (M4 и Extract).
fn modal_style<'a, M: Clone + 'a>(body: Element<'a, M>, w: f32, h: f32, msg: M) -> Element<'a, M> {
    let dialog = container(body)
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .padding(Padding::new(12.0))
        .style(|_| container::Style {
            background: Some(theme::CONTENT_BG.into()),
            border: theme::border1(theme::BORDER),
            ..Default::default()
        });
    let back = msg.clone();
    mouse_area(
        container(dialog)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(theme::scrim()),
                ..Default::default()
            }),
    )
    .on_press(msg)
    .on_scroll(move |_| back.clone())
    .into()
}

fn win_style<'a, M: Clone + 'a>(
    body: Element<'a, M>,
    w: f32,
    h: f32,
    map: impl Fn(M4Msg) -> M + Copy + 'a,
) -> Element<'a, M> {
    modal_style(body, w, h, map(M4Msg::Backdrop))
}

fn m4_field<'a, M: Clone + 'a>(
    value: &str,
    on_input: impl Fn(String) -> M + Copy + 'a,
) -> Element<'a, M> {
    text_input("", value)
        .size(TEXT_SIZE)
        .padding(4.0)
        .width(Length::Fill)
        .on_input(on_input)
        .into()
}

pub fn m4_view<'a, M: Clone + 'a>(
    state: &'a M4Dialog,
    map: impl Fn(M4Msg) -> M + Copy + 'a,
) -> Element<'a, M> {
    match state {
        M4Dialog::Confirm(s) => {
            let buttons = if s.yes_no {
                row![
                    btn("Yes", map(M4Msg::ConfirmYes)),
                    btn("No", map(M4Msg::ConfirmNo)),
                    btn("Cancel", map(M4Msg::Close)),
                ]
                .spacing(8)
            } else {
                row![btn("OK", map(M4Msg::Close))].spacing(8)
            };
            let body = column![
                text(s.title.clone())
                    .size(TEXT_SIZE)
                    .color(theme::TEXT)
                    .wrapping(text::Wrapping::WordOrGlyph),
                text(s.text.clone())
                    .size(TEXT_SIZE)
                    .color(theme::TEXT)
                    .wrapping(text::Wrapping::WordOrGlyph),
                container(buttons)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(12);
            win_style(body.into(), 380.0, 150.0, map)
        }
        M4Dialog::CopyTo(s) => {
            let body = column![
                m4_label(if s.move_mode { "Move" } else { "Copy" }),
                m4_label(if s.move_mode { "Move to:" } else { "Copy to:" }),
                row![
                    m4_field(&s.dest, move |v| map(M4Msg::CopyDest(v))),
                    btn("...", map(M4Msg::Close)), // IDB_COPY_SET_PATH — обзор (M5)
                ]
                .spacing(6),
                text(s.info.clone())
                    .size(TEXT_SIZE)
                    .color(theme::ACCEL_TEXT)
                    .wrapping(text::Wrapping::WordOrGlyph),
                container(
                    row![
                        btn("OK", map(M4Msg::CopyOk)),
                        btn("Cancel", map(M4Msg::Close)),
                    ]
                    .spacing(8)
                )
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(8);
            win_style(body.into(), W_COPY, 260.0, map)
        }
        M4Dialog::Split(s) => {
            let body = column![
                m4_label("Split File"),
                m4_label("Split to:"),
                row![
                    m4_field(&s.path, move |v| map(M4Msg::SplitPath(v))),
                    btn("...", map(M4Msg::Close)),
                ]
                .spacing(6),
                m4_label("Split to volumes, bytes:"),
                row![m4_field(&s.volume, move |v| map(M4Msg::SplitVolume(v)))].spacing(6),
                text(s.error.clone())
                    .size(TEXT_SIZE)
                    .color(theme::ERROR)
                    .wrapping(text::Wrapping::WordOrGlyph),
                container(
                    row![
                        btn("OK", map(M4Msg::SplitOk)),
                        btn("Cancel", map(M4Msg::Close)),
                    ]
                    .spacing(8)
                )
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(8);
            win_style(body.into(), W_SPLIT, 220.0, map)
        }
        M4Dialog::Combo(s) => {
            let body = column![
                m4_label(s.title.clone()),
                m4_label(s.label.clone()),
                m4_field(&s.value, move |v| map(M4Msg::ComboValue(v))),
                container(
                    row![
                        btn("OK", map(M4Msg::ComboOk)),
                        btn("Cancel", map(M4Msg::Close)),
                    ]
                    .spacing(8)
                )
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(8);
            win_style(body.into(), W_COMBO, 180.0, map)
        }
        M4Dialog::Props(s) | M4Dialog::Checksum(s) => {
            let rows: Vec<Element<'a, M>> = s
                .rows
                .iter()
                .map(|(k, v)| {
                    row![
                        container(text(k.clone()).size(TEXT_SIZE).color(theme::TEXT))
                            .width(Length::Fixed(150.0)),
                        text(v.clone())
                            .size(TEXT_SIZE)
                            .color(theme::TEXT)
                            .wrapping(text::Wrapping::WordOrGlyph),
                    ]
                    .spacing(12)
                    .into()
                })
                .collect();
            let body = column![
                m4_label(s.title.clone()),
                // width(Fill): scrollable по умолчанию сжимается по содержимому —
                // значения Path/Size обрезались (баг Properties, image-12).
                scrollable(column(rows).spacing(3))
                    .width(Length::Fill)
                    .height(Length::Fill),
                container(row![btn("OK", map(M4Msg::Close))].spacing(8))
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(8);
            win_style(body.into(), W_LIST, H_LIST, map)
        }
        M4Dialog::About(_) => {
            let body = column![
                m4_label("About 7-Zip"),
                text("7-Zip (replica) 1.0")
                    .size(TEXT_SIZE)
                    .color(theme::TEXT),
                text("November 22, 2026").size(TEXT_SIZE).color(theme::TEXT),
                text("Copyright (c) 2026")
                    .size(TEXT_SIZE)
                    .color(theme::TEXT),
                text("7-Zip is free software")
                    .size(TEXT_SIZE)
                    .color(theme::ACCEL_TEXT),
                container(
                    row![
                        btn("OK", map(M4Msg::Close)),
                        btn("www.7-zip.org", map(M4Msg::Close)),
                    ]
                    .spacing(8)
                )
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(10);
            win_style(body.into(), 300.0, 230.0, map)
        }
        M4Dialog::Options(s) => options_view(s, map),
        M4Dialog::Prompt(s) => {
            let body = column![
                m4_label(s.title.clone()),
                m4_label(s.label.clone()),
                m4_field(&s.value, move |v| map(M4Msg::PromptValue(v))),
                container(
                    row![
                        btn("OK", map(M4Msg::PromptOk)),
                        btn("Cancel", map(M4Msg::Close)),
                    ]
                    .spacing(8)
                )
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(8);
            win_style(body.into(), W_COMBO, 180.0, map)
        }
        M4Dialog::Link(s) => {
            let kinds = [
                "Hard Link",
                "File Symbolic Link",
                "Directory Symbolic Link",
                "Directory Junction",
                "WSL",
            ];
            let radios: Vec<Element<'a, M>> = kinds
                .iter()
                .enumerate()
                .map(|(k, name)| {
                    no_hand(
                        radio(*name, k, Some(s.kind), move |v| map(M4Msg::LinkKind(v)))
                            .size(TEXT_SIZE)
                            .text_size(TEXT_SIZE),
                    )
                })
                .collect();
            let body = column![
                m4_label("Link"),
                m4_label("Link from:"),
                m4_field(&s.from, move |v| map(M4Msg::LinkFrom(v))),
                m4_label("Link to:"),
                m4_field(&s.to, move |v| map(M4Msg::LinkTo(v))),
                m4_label("Link Type"),
                column(radios).spacing(4),
                text(s.error.clone())
                    .size(TEXT_SIZE)
                    .color(theme::ERROR)
                    .wrapping(text::Wrapping::WordOrGlyph),
                container(
                    row![
                        btn("Link", map(M4Msg::LinkOk)),
                        btn("Cancel", map(M4Msg::Close)),
                    ]
                    .spacing(8)
                )
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(6);
            win_style(body.into(), W_COPY, 360.0, map)
        }
        M4Dialog::Progress(s) => {
            let elapsed = s.started.elapsed().as_secs_f32();
            let fmt_t = |t: f32| -> String {
                let t = t.max(0.0) as u64;
                format!("{}:{:02}:{:02}", t / 3600, (t / 60) % 60, t % 60)
            };
            let fmt_b = |v: u64| -> String {
                let d = v.to_string();
                let mut out = String::with_capacity(d.len() + d.len() / 3);
                for (i, c) in d.chars().enumerate() {
                    if i > 0 && (d.len() - i).is_multiple_of(3) {
                        out.push(' ');
                    }
                    out.push(c);
                }
                out
            };
            let rate = if elapsed > 0.3 && s.pct > 0 {
                s.pct as f32 / elapsed
            } else {
                0.0
            };
            let rem = if rate > 0.0 {
                (100.0 - s.pct.min(100) as f32) / rate
            } else {
                0.0
            };
            let speed = if elapsed > 0.3 && s.total > 0 {
                s.total as f32 * s.pct.min(100) as f32 / 100.0 / elapsed
            } else {
                0.0
            };
            let processed = s.total * u64::from(s.pct.min(100)) / 100;
            let speed_s = if speed <= 0.0 {
                "--".to_string()
            } else if speed < 1024.0 * 1024.0 {
                format!("{:.0} KB/s", speed / 1024.0)
            } else {
                format!("{:.1} MB/s", speed / (1024.0 * 1024.0))
            };
            let row2 = |l: &'static str, v: String| -> Element<'a, M> {
                row![
                    container(m4_label(l)).width(Length::Fixed(140.0)),
                    text(v).size(TEXT_SIZE).color(theme::TEXT),
                ]
                .spacing(8)
                .align_y(iced::alignment::Vertical::Center)
                .into()
            };
            let pct = s.pct.min(100) as u16;
            let bar = container(
                row![
                    container(text(""))
                        .width(Length::FillPortion(pct))
                        .height(Length::Fill)
                        .style(|_| container::Style {
                            background: Some(theme::HIGHLIGHT.into()),
                            ..Default::default()
                        }),
                    container(text(""))
                        .width(Length::FillPortion(100 - pct))
                        .height(Length::Fill)
                        .style(|_| container::Style {
                            background: Some(theme::CONTENT_BG.into()),
                            ..Default::default()
                        }),
                ]
                .spacing(0),
            )
            .width(Length::Fill)
            .height(Length::Fixed(16.0))
            .style(|_| container::Style {
                border: theme::border1(theme::BORDER),
                ..Default::default()
            });
            let body = column![
                m4_label(s.title.clone()),
                text(s.info.clone())
                    .size(TEXT_SIZE)
                    .color(theme::TEXT)
                    .wrapping(text::Wrapping::WordOrGlyph),
                bar,
                row2("Elapsed time:", fmt_t(elapsed)),
                row2(
                    "Remaining time:",
                    if rate > 0.0 {
                        fmt_t(rem)
                    } else {
                        "--".to_string()
                    }
                ),
                row2("Speed:", speed_s),
                row2("Processed:", fmt_b(processed)),
                row2(
                    "Total:",
                    if s.total > 0 {
                        fmt_b(s.total)
                    } else {
                        "--".to_string()
                    }
                ),
                row2(
                    "Current:",
                    if s.current.is_empty() {
                        "--".to_string()
                    } else {
                        s.current.clone()
                    }
                ),
                container(row![btn("Cancel", map(M4Msg::CancelOp))].spacing(8))
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(8);
            win_style(body.into(), W_LIST, 380.0, map)
        }
    }
}

const OPT_TABS: [&str; 6] = [
    "System", "Menu", "Folders", "Editor", "Settings", "Language",
];
const ZONE_MODES: [&str; 3] = ["None", "For Office files", "Always"];

fn options_view<'a, M: Clone + 'a>(
    s: &'a OptionsState,
    map: impl Fn(M4Msg) -> M + Copy + 'a,
) -> Element<'a, M> {
    let tabs: Vec<Element<'a, M>> = OPT_TABS
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let active = s.tab == i;
            mouse_area(
                container(m4_label(*name))
                    .padding(Padding::new(6.0).left(10.0).right(10.0))
                    .style(move |_| container::Style {
                        background: Some(if active {
                            theme::CONTENT_BG.into()
                        } else {
                            theme::CHROME_BG.into()
                        }),
                        border: theme::border1(theme::BORDER),
                        ..Default::default()
                    }),
            )
            .on_press(map(M4Msg::OptTab(i)))
            .into()
        })
        .collect();

    let page: Element<'a, M> = match s.tab {
        0 => {
            let items: Vec<Element<'a, M>> = s
                .associate
                .iter()
                .map(|e| m4_label(format!("*.{e}")))
                .collect();
            column![
                m4_label("Associate 7-Zip with:"),
                row![btn("+", map(M4Msg::Close)), btn("+", map(M4Msg::Close))].spacing(8),
                // Список как SysListView32 эталона: во всю ширину, с рамкой
                // (ширина scrollable по умолчанию = по содержимому — сжимался).
                container(
                    scrollable(column(items).spacing(2).padding(Padding::new(4.0)))
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(theme::content_bg()),
                    border: theme::border1(theme::BORDER),
                    ..Default::default()
                }),
            ]
            .spacing(6)
            .into()
        }
        1 => column![
            no_hand(
                checkbox(s.integrate_menu)
                    .label("Integrate 7-Zip to shell context menu")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("integrate")))
            ),
            no_hand(
                checkbox(s.integrate_32bit)
                    .label("(32-bit)")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("integrate32")))
            ),
            no_hand(
                checkbox(s.cascaded_menu)
                    .label("Cascaded context menu")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("cascaded")))
            ),
            no_hand(
                checkbox(s.icon_in_menu)
                    .label("Icons in context menu")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("icons")))
            ),
            no_hand(
                checkbox(s.elim_dup_root)
                    .label("Eliminate duplication of root folder")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("elimdup")))
            ),
            row![
                m4_label("Propagate Zone.Id stream:"),
                no_hand(
                    pick_list(
                        ZONE_MODES.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                        Some(ZONE_MODES[s.zone_mode.min(2)].to_string()),
                        move |v: String| {
                            map(M4Msg::OptZone(
                                ZONE_MODES.iter().position(|z| *z == v).unwrap_or(0),
                            ))
                        },
                    )
                    .text_size(TEXT_SIZE)
                ),
            ]
            .spacing(8),
            m4_label("Context menu items:"),
            scrollable(m4_label("(context menu items list)")).height(Length::Fill),
        ]
        .spacing(6)
        .into(),
        2 => column![
            m4_label("Working folder"),
            no_hand(
                radio("System temp folder", 0usize, Some(s.work_mode), move |v| {
                    map(M4Msg::OptWorkMode(v))
                },)
                .text_size(TEXT_SIZE)
            ),
            no_hand(
                radio("Current", 1usize, Some(s.work_mode), move |v| {
                    map(M4Msg::OptWorkMode(v))
                })
                .text_size(TEXT_SIZE),
            ),
            no_hand(
                radio("Specified:", 2usize, Some(s.work_mode), move |v| {
                    map(M4Msg::OptWorkMode(v))
                })
                .text_size(TEXT_SIZE),
            ),
            row![m4_field(&s.work_path, move |v| map(M4Msg::OptWorkPath(v)))].spacing(6),
            no_hand(
                checkbox(s.work_removable)
                    .label("Use for removable drives only")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptWorkRemovable))
            ),
        ]
        .spacing(6)
        .into(),
        3 => column![
            m4_label("View:"),
            row![
                m4_field(&s.viewer, move |v| map(M4Msg::OptViewer(v))),
                btn("...", map(M4Msg::Close)),
            ]
            .spacing(6),
            m4_label("Editor:"),
            row![
                m4_field(&s.editor, move |v| map(M4Msg::OptEditor(v))),
                btn("...", map(M4Msg::Close)),
            ]
            .spacing(6),
            m4_label("Diff:"),
            row![
                m4_field(&s.diff, move |v| map(M4Msg::OptDiff(v))),
                btn("...", map(M4Msg::Close)),
            ]
            .spacing(6),
        ]
        .spacing(6)
        .into(),
        4 => column![
            no_hand(
                checkbox(s.show_dots)
                    .label("Show \"..\" item")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("dots")))
            ),
            no_hand(
                checkbox(s.show_icons)
                    .label("Show real file icons")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("icons_real")))
            ),
            no_hand(
                checkbox(s.full_row)
                    .label("Full row select")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("fullrow")))
            ),
            no_hand(
                checkbox(s.show_grid)
                    .label("Show grid lines")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("grid")))
            ),
            no_hand(
                checkbox(s.single_click)
                    .label("Single-click to open an item")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("singleclick")))
            ),
            no_hand(
                checkbox(s.alt_selection)
                    .label("Alternative selection mode")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("altsel")))
            ),
            no_hand(
                checkbox(s.show_sys_menu)
                    .label("Show system menu")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("sysmenu")))
            ),
            no_hand(
                checkbox(s.large_pages)
                    .label("Use large memory pages")
                    .text_size(TEXT_SIZE)
                    .on_toggle(move |_| map(M4Msg::OptToggle("largepages")))
            ),
            m4_label("Maximum amount of RAM memory usage allowed to unpack archives:"),
            row![
                no_hand(
                    checkbox(s.ram_set)
                        .label("")
                        .text_size(TEXT_SIZE)
                        .on_toggle(move |_| map(M4Msg::OptToggle("ramset")))
                ),
                m4_field(&s.ram_gb, move |v| map(M4Msg::OptRam(v))),
                m4_label("GB"),
            ]
            .spacing(6),
        ]
        .spacing(6)
        .into(),
        _ => column![
            m4_label("Language:"),
            no_hand(
                pick_list(
                    vec!["English".to_string()],
                    Some("English".to_string()),
                    move |_| map(M4Msg::OptLang(s.lang)),
                )
                .text_size(TEXT_SIZE)
            ),
        ]
        .spacing(6)
        .into(),
    };

    let body = column![
        row(tabs).spacing(2),
        container(page).width(Length::Fill).height(Length::Fill),
        container(
            row![
                btn("OK", map(M4Msg::OptOk)),
                btn("Cancel", map(M4Msg::Close)),
            ]
            .spacing(8)
        )
        .width(Length::Fill)
        .align_x(iced::alignment::Horizontal::Right),
    ]
    .spacing(8);
    win_style(body.into(), W_OPTIONS, H_OPTIONS, map)
}

// ─────────────── dialogs/extract.rs ───────────────
// Диалог «Extract» (IDD_EXTRACT, UI/GUI/ExtractDialog.rc; логика —
// ExtractDialog.cpp: PathMode/OverwriteMode/ElimDup/Password/Name-фильтр).

/// События диалога Extract.
#[derive(Debug, Clone)]
pub enum ExtractMsg {
    Path(String),
    NameEnable,
    Name(String),
    PathMode(usize),
    ElimDup,
    OverwriteMode(usize),
    Password(String),
    ShowPassword,
    NtSecurity,
    Ok,
    Cancel,
}

/// Path mode (ExtractDialog.cpp:52-56 kPathModeButtonsVals).
pub const EXTRACT_PATH_MODES: [&str; 3] = ["Full pathnames", "No pathnames", "Absolute pathnames"];
/// Overwrite mode (ExtractDialog.cpp:61-68 kOverwriteMode_IDs).
pub const EXTRACT_OVERWRITE_MODES: [&str; 5] = [
    "Ask before overwrite",
    "Overwrite without prompt",
    "Skip existing files",
    "Auto rename extracting file",
    "Auto rename existing file",
];

/// Состояние диалога Extract (Извлечь).
#[derive(Debug, Clone)]
pub struct ExtractDialogState {
    pub path: String,
    pub name_enable: bool,
    pub name: String,
    pub path_mode: usize,
    pub elim_dup: bool,
    pub overwrite_mode: usize,
    pub password: String,
    pub show_password: bool,
    pub nt_security: bool,
}

impl ExtractDialogState {
    pub fn new(path: String, password: String) -> Self {
        Self {
            path,
            name_enable: false,
            name: String::new(),
            path_mode: 0,
            elim_dup: false,
            overwrite_mode: 0,
            password,
            show_password: false,
            nt_security: false,
        }
    }
}

pub fn extract_update(state: &mut ExtractDialogState, msg: ExtractMsg) -> Outcome {
    match msg {
        ExtractMsg::Path(v) => state.path = v,
        ExtractMsg::NameEnable => state.name_enable = !state.name_enable,
        ExtractMsg::Name(v) => state.name = v,
        ExtractMsg::PathMode(i) => state.path_mode = i,
        ExtractMsg::ElimDup => state.elim_dup = !state.elim_dup,
        ExtractMsg::OverwriteMode(i) => state.overwrite_mode = i,
        ExtractMsg::Password(v) => state.password = v,
        ExtractMsg::ShowPassword => state.show_password = !state.show_password,
        ExtractMsg::NtSecurity => state.nt_security = !state.nt_security,
        ExtractMsg::Ok => {
            return Outcome::Ok {
                arc_path: state.path.trim().to_string(),
            };
        }
        ExtractMsg::Cancel => return Outcome::Cancel,
    }
    Outcome::None
}

pub fn extract_view<'a, M: Clone + 'a>(
    state: &ExtractDialogState,
    map: impl Fn(ExtractMsg) -> M + Copy + 'a,
) -> Element<'a, M> {
    let path_modes: Vec<String> = EXTRACT_PATH_MODES.iter().map(|s| s.to_string()).collect();
    let ow_modes: Vec<String> = EXTRACT_OVERWRITE_MODES
        .iter()
        .map(|s| s.to_string())
        .collect();
    let password: Element<'a, M> = text_input("", &state.password)
        .size(TEXT_SIZE)
        .padding(4.0)
        .width(Length::Fill)
        .secure(!state.show_password)
        .on_input(move |v| map(ExtractMsg::Password(v)))
        .into();
    let body = column![
        m4_label("Extract"),
        add_label("E&xtract to:"),
        add_field(&state.path, move |v| map(ExtractMsg::Path(v))),
        row![
            no_hand(
                checkbox(state.name_enable)
                    .label("Files:")
                    .text_size(TEXT_SIZE)
                    .on_toggle_maybe(Some(move |_| map(ExtractMsg::NameEnable)))
            ),
            add_field(&state.name, move |v| map(ExtractMsg::Name(v))),
        ]
        .spacing(6)
        .align_y(iced::alignment::Vertical::Center),
        row![
            add_label("Path mode:"),
            combo(&path_modes, state.path_mode, true, move |i| map(
                ExtractMsg::PathMode(i)
            )),
        ]
        .spacing(6)
        .align_y(iced::alignment::Vertical::Center),
        no_hand(
            checkbox(state.elim_dup)
                .label("Eliminate duplication of root folder")
                .text_size(TEXT_SIZE)
                .on_toggle_maybe(Some(move |_| map(ExtractMsg::ElimDup)))
        ),
        row![
            add_label("Overwrite mode:"),
            combo(&ow_modes, state.overwrite_mode, true, move |i| map(
                ExtractMsg::OverwriteMode(i)
            )),
        ]
        .spacing(6)
        .align_y(iced::alignment::Vertical::Center),
        add_label("Password:"),
        password,
        no_hand(
            checkbox(state.show_password)
                .label("Show Password")
                .text_size(TEXT_SIZE)
                .on_toggle_maybe(Some(move |_| map(ExtractMsg::ShowPassword)))
        ),
        no_hand(
            checkbox(state.nt_security)
                .label("Restore file security")
                .text_size(TEXT_SIZE)
                .on_toggle_maybe(Some(move |_| map(ExtractMsg::NtSecurity)))
        ),
        row![
            btn("OK", map(ExtractMsg::Ok)),
            btn("Cancel", map(ExtractMsg::Cancel)),
        ]
        .spacing(8),
    ]
    .spacing(8);

    modal_style(body.into(), 520.0, 420.0, map(ExtractMsg::Cancel))
}
