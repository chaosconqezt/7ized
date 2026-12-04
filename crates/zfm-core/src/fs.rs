// ─────────────── model/fs.rs ───────────────
// Листинг реальной файловой системы: один уровень каталога.
// «Реальный листинг — это не мок» (ТЗ, «Скоуп»).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Одна запись каталога. Имена колонок соответствуют PropertyName.rc (см. `strings.rs`).
#[derive(Debug, Clone)]
pub struct FsEntry {
    pub name: String,
    pub is_dir: bool,
    /// Размер файла в байтах; для папки — 0 (в оригинале kpidSize для папки
    /// заполняется только при FolderStat, FSFolder.cpp:557).
    pub size: u64,
    /// kpidMTime (FSFolder.cpp:608).
    pub modified: Option<SystemTime>,
    /// kpidCTime (FSFolder.cpp:606).
    pub created: Option<SystemTime>,
    /// kpidComment (FSFolder.cpp:609-621): из descript.ion (TextPairs.cpp).
    pub comment: String,
}

impl FsEntry {
    /// Формат размера: «12345 bytes»-стиль через тысячи разрядов (как Win32),
    /// для папок — пусто (как в оригинале).
    pub fn size_text(&self) -> String {
        if self.is_dir {
            String::new()
        } else {
            format_size(self.size)
        }
    }

    /// Дата как в списке 7zFM: уровень точности из Time-попапа
    /// (MyLoadMenu.cpp:464-505, kTimestampPrintLevel_*).
    pub fn modified_text(&self) -> String {
        self.modified
            .map(|t| format_datetime_level(t, timestamp_level(), timestamp_utc()))
            .unwrap_or_default()
    }

    /// kpidCTime — та же форма вывода (GetColumnAlign: даты влево).
    pub fn created_text(&self) -> String {
        self.created
            .map(|t| format_datetime_level(t, timestamp_level(), timestamp_utc()))
            .unwrap_or_default()
    }
}

// ───── Уровень точности таймстемпов (Time-попап, MyLoadMenu.cpp:464-505) ─────
// Глобальное состояние (g_App.GetTimestampLevel() / g_Timestamp_Show_UTC):
// применяется при форматировании колонок дат.

use std::sync::atomic::Ordering as AtomicOrdering;
use std::sync::atomic::{AtomicBool, AtomicU8};

static TIMESTAMP_LEVEL: AtomicU8 = AtomicU8::new(1); // Day+Min = «2026-11-22 14:03»
static TIMESTAMP_UTC: AtomicBool = AtomicBool::new(true);

pub fn set_timestamp_level(level: TimeLevel) {
    let v = match level {
        TimeLevel::Day => 0,
        TimeLevel::Min => 1,
        TimeLevel::Sec => 2,
        TimeLevel::Ntfs => 3,
        TimeLevel::Ns => 4,
    };
    TIMESTAMP_LEVEL.store(v, AtomicOrdering::Relaxed);
}

pub fn timestamp_level() -> TimeLevel {
    match TIMESTAMP_LEVEL.load(AtomicOrdering::Relaxed) {
        0 => TimeLevel::Day,
        2 => TimeLevel::Sec,
        3 => TimeLevel::Ntfs,
        4 => TimeLevel::Ns,
        _ => TimeLevel::Min,
    }
}

pub fn set_timestamp_utc(utc: bool) {
    TIMESTAMP_UTC.store(utc, AtomicOrdering::Relaxed);
}

pub fn timestamp_utc() -> bool {
    TIMESTAMP_UTC.load(AtomicOrdering::Relaxed)
}

/// Вывод даты по уровню (kTimestampPrintLevel_*). UTC-переключение —
/// заглушка без tzdata: без tz базы локальный вывод недоступен (NOTES).
pub fn format_datetime_level(t: SystemTime, level: TimeLevel, _utc: bool) -> String {
    let d = t
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let secs = (d / 1_000_000_000) as i64;
    let (y, mo, dd, h, mi, s) = civil_from_unix(secs);
    match level {
        TimeLevel::Day => format!("{y:04}-{mo:02}-{dd:02}"),
        TimeLevel::Min => format!("{y:04}-{mo:02}-{dd:02} {h:02}:{mi:02}"),
        TimeLevel::Sec => format!("{y:04}-{mo:02}-{dd:02} {h:02}:{mi:02}:{s:02}"),
        TimeLevel::Ntfs => format!(
            "{y:04}-{mo:02}-{dd:02} {h:02}:{mi:02}:{s:02}.{:07}",
            (d % 1_000_000_000) / 100
        ),
        TimeLevel::Ns => format!(
            "{y:04}-{mo:02}-{dd:02} {h:02}:{mi:02}:{s:02}.{:09}",
            d % 1_000_000_000
        ),
    }
}

/// Win32-подобное разбиение на разряды.
pub fn format_size(size: u64) -> String {
    let s = size.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Формат даты/времени: YYYY-MM-DD HH:MM (секунды — уровень SEC, не показываем).
pub fn format_datetime(t: SystemTime) -> String {
    let secs = match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    };
    let (y, mo, d, h, mi, _s) = civil_from_unix(secs);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}")
}

/// Сегодняшняя дата для Time-попапа (MyLoadMenu.cpp:453-458: заголовок = дата,
/// пункты = текущее время в разных уровнях точности). Время — UTC
/// (g_Timestamp_Show_UTC по умолчанию выключен в оригинале; локальный вывод
/// требует tz — отложено до M2, см. NOTES).
pub fn now_text(level: TimeLevel) -> String {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() as i64;
    let (y, mo, d, h, mi, s) = civil_from_unix(secs);
    match level {
        TimeLevel::Day => format!("{y:04}-{mo:02}-{d:02}"),
        TimeLevel::Min => format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}"),
        TimeLevel::Sec => format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}"),
        // NTFS/NS в оригинале показывают доли секунды («sec»/«ns»,
        // IDS_COMPRESS_SEC/IDS_COMPRESS_NS, CompressDialog.rc:257-258).
        TimeLevel::Ntfs => format!(
            "{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}.{:07}",
            now.subsec_nanos() / 100
        ),
        TimeLevel::Ns => format!(
            "{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}.{:09}",
            now.subsec_nanos()
        ),
    }
}

/// Уровни точности времени Time-попапа (MyLoadMenu.cpp:464-476:
/// DAY, MIN, SEC, NTFS, NS).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeLevel {
    Day,
    Min,
    Sec,
    Ntfs,
    Ns,
}

pub const TIME_LEVELS: [TimeLevel; 5] = [
    TimeLevel::Day,
    TimeLevel::Min,
    TimeLevel::Sec,
    TimeLevel::Ntfs,
    TimeLevel::Ns,
];

/// Разбор unix-времени в (год, месяц, день, час, мин, сек) — алгоритм
/// civil_from_days (Говард Хиннант), без внешних зависимостей.
fn civil_from_unix(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    (
        y,
        m,
        d,
        (rem / 3600) as u32,
        ((rem % 3600) / 60) as u32,
        (rem % 60) as u32,
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Листинг одного уровня каталога — порядок ОС (как LoadSubItems в оригинале;
/// «Unsorted» хранит именно его). Сортировку применяет `model::sort::SortState`.
/// Скрытые (dot-)файлы показываются: в оригинале список ФС показывает все
/// (атрибуты — отдельная колонка).
pub fn read_dir(path: &Path) -> io::Result<Vec<FsEntry>> {
    let comments = load_comments(path);
    let mut out = Vec::new();
    for entry in fs::read_dir(path)? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(meta) = entry.metadata() else { continue };
        let is_dir = meta.is_dir();
        let comment = comments
            .get(&name.to_lowercase())
            .cloned()
            .unwrap_or_default();
        let e = FsEntry {
            name,
            is_dir,
            size: if is_dir { 0 } else { meta.len() },
            modified: meta.modified().ok(),
            created: meta.created().ok(),
            comment,
        };
        out.push(e);
    }
    Ok(out)
}

/// descript.ion (CFSFolder::LoadComments, FSFolder.cpp:332-358; формат —
/// TextPairs.cpp: пары «id значение», id в кавычках если с пробелами,
/// разделители id — пробел/таб; значение обрезается по \x04
/// (FSFolder.cpp:616-618). Поиск — без учёта регистра (TextPairs.cpp:94-95)).
fn load_comments(dir: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(bytes) = fs::read(dir.join("descript.ion")) else {
        return map;
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return map;
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    for line in text.split('\n') {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        let mut id = String::new();
        let mut quotes = false;
        while i < chars.len() {
            let c = chars[i];
            i += 1;
            let sep = c == ' ' || c == '\t';
            if c == '\n' || (sep && !quotes) || (c == '\u{22}' && quotes) {
                break;
            } else if c == '\u{22}' {
                quotes = true;
            } else {
                id.push(c);
            }
        }
        let id = id.trim().to_string();
        if id.is_empty() {
            continue;
        }
        let mut value: String = chars[i..].iter().collect();
        if let Some(pos) = value.find('\x04') {
            value.truncate(pos);
        }
        map.insert(id.to_lowercase(), value.trim().to_string());
    }
    map
}

/// Байтовый порт CompareFileNames_ForFolderList для ASCII.
fn compare_ascii(a: &[u8], b: &[u8]) -> Ordering {
    let (mut i, mut j) = (0usize, 0usize);
    loop {
        let mut c1 = *a.get(i).unwrap_or(&0);
        let mut c2 = *b.get(j).unwrap_or(&0);
        if c1.is_ascii_digit() && c2.is_ascii_digit() {
            while a.get(i) == Some(&b'0') {
                i += 1;
            }
            while b.get(j) == Some(&b'0') {
                j += 1;
            }
            let len1 = a[i..].iter().take_while(|c| c.is_ascii_digit()).count();
            let len2 = b[j..].iter().take_while(|c| c.is_ascii_digit()).count();
            if len1 != len2 {
                return len1.cmp(&len2);
            }
            for _ in 0..len1 {
                let (d1, d2) = (a[i], b[j]);
                if d1 != d2 {
                    return d1.cmp(&d2);
                }
                i += 1;
                j += 1;
            }
            c1 = *a.get(i).unwrap_or(&0);
            c2 = *b.get(j).unwrap_or(&0);
        }
        i += 1;
        j += 1;
        if c1 != c2 {
            let u1 = c1.to_ascii_uppercase();
            let u2 = c2.to_ascii_uppercase();
            if u1 != u2 {
                return u1.cmp(&u2);
            }
        }
        if c1 == 0 {
            return Ordering::Equal;
        }
    }
}

/// CompareFileNames_ForFolderList (PanelSort.cpp:16-47): «natural» сравнение —
/// числовые цепочки сравниваются по значению (и длине без ведущих нулей),
/// буквы — без учёта регистра (MyCharUpper).
pub fn compare_file_names(a: &str, b: &str) -> Ordering {
    // ASCII fast-path (основной случай имён) — байтовый, без char-итераторов.
    if a.is_ascii() && b.is_ascii() {
        return compare_ascii(a.as_bytes(), b.as_bytes());
    }
    // Без аллокаций: итераторы клонируются только для просмотра (замер 100k).
    let mut i1 = a.chars().peekable();
    let mut i2 = b.chars().peekable();
    loop {
        let mut c1 = i1.peek().copied().unwrap_or('\0');
        let mut c2 = i2.peek().copied().unwrap_or('\0');
        if c1.is_ascii_digit() && c2.is_ascii_digit() {
            while i1.peek() == Some(&'0') {
                i1.next();
            }
            while i2.peek() == Some(&'0') {
                i2.next();
            }
            let len1 = i1.clone().take_while(|c| c.is_ascii_digit()).count();
            let len2 = i2.clone().take_while(|c| c.is_ascii_digit()).count();
            if len1 != len2 {
                return len1.cmp(&len2);
            }
            for _ in 0..len1 {
                let (d1, d2) = (i1.next().unwrap_or('\0'), i2.next().unwrap_or('\0'));
                if d1 != d2 {
                    return d1.cmp(&d2);
                }
            }
            c1 = i1.peek().copied().unwrap_or('\0');
            c2 = i2.peek().copied().unwrap_or('\0');
        }
        i1.next();
        i2.next();
        if c1 != c2 {
            let u1 = c1.to_uppercase().next().unwrap_or(c1);
            let u2 = c2.to_uppercase().next().unwrap_or(c2);
            if u1 != u2 {
                return u1.cmp(&u2);
            }
        }
        if c1 == '\0' {
            return Ordering::Equal;
        }
    }
}

/// Корень ОС: «/» на Unix, «C:\»-подобный диск — на Windows.
pub fn os_root() -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(r"C:\")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/")
    }
}

/// Корень тома пути: «/home/x» → «/», «C:\\x» → «C:\\» (Windows).
/// Up/Root работают одинаково на Windows/Linux/macOS (std::path).
pub fn root_of(path: &Path) -> PathBuf {
    path.ancestors()
        .last()
        .map(PathBuf::from)
        .unwrap_or_else(os_root)
}

/// Текущий рабочий каталог для старта: $HOME / %USERPROFILE% либо корень ОС.
/// Стартовая папка панелей. Отладочный билд (target/…) стартует в папке
/// бинарника, а не в папке пользователя — безопасность на этапе отладки
/// (2026-11-24); релиз — как в 7zFM: домашняя папка.
pub fn startup_path() -> PathBuf {
    if cfg!(debug_assertions)
        && let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        return dir.to_path_buf();
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(os_root)
}

/// Родитель каталога (Up One Level, resource.rc:125).
pub fn parent_path(path: &Path) -> Option<PathBuf> {
    path.parent().map(|p| {
        if p.as_os_str().is_empty() {
            os_root()
        } else {
            p.to_path_buf()
        }
    })
}

/// Архив по расширению (иконка режимов вида; тот же список, что ARC_EXTS
/// в menu_model.rs — имена после подстановки маски 7zFM).
/// Рекурсивный листинг (Flat View, App.cpp ChangeFlatMode): имена —
/// относительные пути с PATH_SEPARATOR (как в плоском списке 7zFM).
pub fn read_dir_recursive(path: &Path) -> io::Result<Vec<FsEntry>> {
    let mut out = Vec::new();
    read_dir_rec(path, "", &mut out)?;
    Ok(out)
}

fn read_dir_rec(base: &Path, prefix: &str, out: &mut Vec<FsEntry>) -> io::Result<()> {
    let mut entries = read_dir(base)?;
    entries.sort_by(|a, b| compare_file_names(&a.name, &b.name));
    for e in entries {
        let rel = if prefix.is_empty() {
            e.name.clone()
        } else {
            format!("{prefix}{}{}", std::path::MAIN_SEPARATOR, e.name)
        };
        let sub = base.join(&e.name);
        let is_dir = e.is_dir;
        out.push(FsEntry {
            name: rel.clone(),
            ..e
        });
        if is_dir {
            // Симлинки/циклы: не спускаемся по symlink-папкам.
            let meta = std::fs::symlink_metadata(&sub);
            let is_link = meta.map(|m| m.file_type().is_symlink()).unwrap_or(true);
            if !is_link {
                read_dir_rec(&sub, &rel, out)?;
            }
        }
    }
    Ok(())
}

/// Полный размер папки (F3 → CalcItemFullSize, PanelItems.cpp:1043+).
pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = read_dir_recursive(path) {
        for e in entries {
            if !e.is_dir {
                total += e.size;
            }
        }
    }
    total
}

// ───── descript.ion: kpidComment (FSFolder.cpp:332, 609-621, 1126-1150) ─────
// Формат TextPairs: «имя<TAB>комментарий» на строку; имя с путём —
// только верхний уровень (SetProperty: fi.Parent < 0).

const DESCRIPT_ION: &str = "descript.ion";

/// Чтение комментария файла из descript.ion папки.
pub fn read_comment(dir: &Path, name: &str) -> String {
    let Ok(data) = std::fs::read_to_string(dir.join(DESCRIPT_ION)) else {
        return String::new();
    };
    for line in data.lines() {
        if let Some((id, val)) = line.split_once('\t')
            && id.trim() == name
        {
            // 0x04 = конец значения (FSFolder.cpp:616-618).
            let v = match val.split('\x04').next() {
                Some(v) => v,
                None => val,
            };
            return v.trim().to_string();
        }
    }
    String::new()
}

/// Запись/обновление/удаление комментария (пустой = удалить,
/// FSFolder.cpp:1133-1143 DeletePair).
pub fn write_comment(dir: &Path, name: &str, comment: &str) -> std::io::Result<()> {
    let path = dir.join(DESCRIPT_ION);
    let mut pairs: Vec<(String, String)> = Vec::new();
    if let Ok(data) = std::fs::read_to_string(&path) {
        for line in data.lines() {
            if let Some((id, val)) = line.split_once('\t')
                && id.trim() != name
            {
                pairs.push((id.to_string(), val.to_string()));
            }
        }
    }
    let value = comment.trim();
    if !value.is_empty() {
        pairs.push((name.trim().to_string(), value.to_string()));
    }
    if pairs.is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    let mut s = String::new();
    for (id, val) in &pairs {
        s.push_str(id);
        s.push('\t');
        s.push_str(val);
        s.push('\n');
    }
    std::fs::write(&path, s)
}

pub fn is_archive(name: &str) -> bool {
    const ARC_EXTS: [&str; 19] = [
        "7z", "zip", "rar", "tar", "gz", "tgz", "bz2", "tbz2", "xz", "txz", "wim", "swm", "iso",
        "cab", "arj", "lzh", "lha", "z", "001",
    ];
    if let Some((_, ext)) = name.rsplit_once('.') {
        return ARC_EXTS.iter().any(|e| e.eq_ignore_ascii_case(ext));
    }
    false
}

// ─────────────── model/ops.rs ───────────────
// Реальные файловые операции M4 (std::fs, без прогресс-диалога —
// диалог прогресса только при реальной операции, ТЗ):
// CopyTo/MoveTo (App.cpp:565 OnCopy), DeleteItems (PanelOperations.cpp:112),
// Rename (OnEndLabelEdit:290), Split/Combine (PanelSplitFile.cpp).

/// Рекурсивное копирование файла/каталога. Возвращает число байтов.
pub fn copy_recursively(from: &Path, to: &Path) -> io::Result<u64> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        let mut total = 0u64;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let dest = to.join(entry.file_name());
            total += copy_recursively(&entry.path(), &dest)?;
        }
        Ok(total)
    } else {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let n = std::fs::copy(from, to)?;
        Ok(n)
    }
}

/// Переименование/перемещение (rename → fallback copy+delete).
pub fn move_path(from: &Path, to: &Path) -> io::Result<()> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices || e.raw_os_error() == Some(18) => {
            copy_recursively(from, to)?;
            delete_recursively(from)
        }
        Err(e) => Err(e),
    }
}

/// Рекурсивное удаление (DeleteItems → FOLDER_TYPE_DELETE).
pub fn delete_recursively(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        for entry in std::fs::read_dir(path)? {
            delete_recursively(&entry?.path())?;
        }
        std::fs::remove_dir(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// Переименование с проверкой имени (IsCorrectFsName: не «.»/«..»).
pub fn rename_item(dir: &Path, old: &str, new: &str) -> io::Result<()> {
    if new.is_empty() || new == "." || new == ".." {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid name"));
    }
    if new.contains('/') || new.contains('\\') {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid name"));
    }
    std::fs::rename(dir.join(old), dir.join(new))
}

// ─────────────────────── Split / Combine ───────────────────────

/// Разбор размера тома («10m», «100k», «1g», «500»; суффиксы b/k/m/g,
/// регистр не важен; запятые = несколько размеров по кругу — как
/// CSplitDialog::VolumeSizes). Возвращает список (минимум один).
pub fn parse_volume_sizes(s: &str) -> Option<Vec<u64>> {
    let mut out = Vec::new();
    for part in s.split(',') {
        let p = part.trim().to_ascii_lowercase();
        if p.is_empty() {
            continue;
        }
        let (num, mul) = match p.chars().last()? {
            'k' => (&p[..p.len() - 1], 1u64 << 10),
            'm' => (&p[..p.len() - 1], 1 << 20),
            'g' => (&p[..p.len() - 1], 1 << 30),
            'b' => (&p[..p.len() - 1], 1),
            _ => (p.as_str(), 1),
        };
        let n: u64 = num.trim().parse().ok()?;
        let v = n.checked_mul(mul)?;
        if v == 0 {
            return None;
        }
        out.push(v);
    }
    if out.is_empty() { None } else { Some(out) }
}

/// GetNumberOfVolumes: сколько частей получится при sizes по кругу.
pub fn number_of_volumes(total: u64, sizes: &[u64]) -> u64 {
    let mut left = total;
    let mut n = 0u64;
    let mut i = 0usize;
    while left > 0 {
        let s = sizes[i % sizes.len()];
        left = left.saturating_sub(s);
        n += 1;
        i += 1;
        if n > (1u64 << 29) {
            break;
        }
    }
    n
}

/// Имя части: «name.001» (3 цифры; CSplitVolName).
pub fn part_name(base: &str, index: u32) -> String {
    format!("{base}.{index:03}")
}

/// Разбор имени части → база («name.001» → «name»). Не-числовой суффикс
/// или не 3 цифры — None (IDS_COMBINE_CANT_DETECT_SPLIT_FILE).
pub fn parse_part_name(name: &str) -> Option<(String, u32)> {
    let (stem, ext) = name.rsplit_once('.')?;
    if ext.len() != 3 || !ext.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if stem.is_empty() {
        return None;
    }
    Some((stem.to_string(), ext.parse().ok()?))
}

/// Split file → части name.001.. в out_dir (CSplitDialog + CThreadSplit).
pub fn split_file(src: &Path, out_dir: &Path, sizes: &[u64]) -> io::Result<Vec<PathBuf>> {
    let base = src
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    std::fs::create_dir_all(out_dir)?;
    let mut f = std::fs::File::open(src)?;
    let mut parts = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut i = 0u32;
    let mut remaining = 0u64;
    let mut out: Option<std::fs::File> = None;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let mut off = 0usize;
        while off < n {
            if out.is_none() {
                i += 1;
                let p = out_dir.join(part_name(&base, i));
                out = Some(std::fs::File::create(&p)?);
                parts.push(p);
                remaining = sizes[((i - 1) as usize) % sizes.len()];
            }
            let take = std::cmp::min(n - off, remaining as usize);
            out.as_mut().unwrap().write_all(&buf[off..off + take])?;
            off += take;
            remaining -= take as u64;
            if remaining == 0 {
                out = None;
            }
        }
    }
    Ok(parts)
}

/// Combine: склейка name.001, name.002, … → out (CThreadCombine).
pub fn combine_parts(first_part: &Path, out: &Path) -> io::Result<u64> {
    let dir = first_part.parent().unwrap_or(Path::new("."));
    let name = first_part
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (_, start) = parse_part_name(&name)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not a split part"))?;
    let mut total = 0u64;
    {
        let mut dest = std::fs::File::create(out)?;
        let mut buf = vec![0u8; 64 * 1024];
        for i in start.. {
            let p = dir.join(part_name(name.rsplit_once('.').unwrap().0, i));
            let mut f = match std::fs::File::open(&p) {
                Ok(f) => f,
                Err(_) => break,
            };
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                dest.write_all(&buf[..n])?;
                total += n as u64;
            }
        }
    }
    if total == 0 {
        let _ = std::fs::remove_file(out);
    }
    Ok(total)
}

// ─────────────────────────── M5: операции меню ───────────────────────────

/// DoesWildcardMatchName (WildcardUtils.cpp: маски * и ?). Имена сравниваются
/// без учёта регистра (как Win32 FS), «*» покрывает любое число символов
/// включая «\» в плоском списке (Flat View).
pub fn wildcard_match(mask: &str, name: &str) -> bool {
    let m: Vec<char> = mask.chars().flat_map(|c| c.to_lowercase()).collect();
    let n: Vec<char> = name.chars().flat_map(|c| c.to_lowercase()).collect();
    fn m_at(m: &[char], n: &[char], mi: usize, ni: usize) -> bool {
        if mi == m.len() {
            return ni == n.len();
        }
        if m[mi] == '*' {
            for skip in ni..=n.len() {
                if m_at(m, n, mi + 1, skip) {
                    return true;
                }
            }
            return false;
        }
        if ni == n.len() {
            return false;
        }
        if m[mi] == '?' || m[mi] == n[ni] {
            return m_at(m, n, mi + 1, ni + 1);
        }
        false
    }
    m_at(&m, &n, 0, 0)
}

/// Создание папки (CreateFolder, PanelOperations.cpp:363). Возвращает имя.
pub fn create_dir(dir: &Path, name: &str) -> std::io::Result<()> {
    let name = name.trim();
    if !rename_item_valid(name) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Invalid name",
        ));
    }
    std::fs::create_dir(dir.join(name))
}

/// Создание файла (CreateFile, PanelOperations.cpp:426).
pub fn create_file(dir: &Path, name: &str) -> std::io::Result<()> {
    let name = name.trim();
    if !rename_item_valid(name) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Invalid name",
        ));
    }
    std::fs::File::create(dir.join(name))?;
    Ok(())
}

pub fn rename_item_valid(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains('/') && !name.contains('\\')
}

/// Link (LinkDialog.cpp:353 CApp::Link): 0 Hard Link, 1 File Symbolic Link,
/// 2 Directory Symbolic Link, 3 Directory Junction, 4 WSL. На Unix доступны
/// 0-2 (symlink различает файл/папку только назначением), 3-4 — Windows-only.
pub fn create_link(from: &Path, to: &Path, kind: usize) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        match kind {
            0 => std::fs::hard_link(from, to),
            1 | 2 => std::os::unix::fs::symlink(from, to),
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "Link type is supported on Windows only",
            )),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (from, to, kind);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "Link type is not supported",
        ))
    }
}

/// Запуск внешней команды (viewer/editor/diff/OpenOutside).
pub fn spawn_tool(program: &str, args: &[&Path]) -> std::io::Result<()> {
    let mut cmd = std::process::Command::new(program);
    for a in args {
        cmd.arg(a);
    }
    cmd.spawn()?;
    Ok(())
}

/// OpenOutside (Shift+Enter, App.cpp): ShellExecute → открыть ассоциацией ОС.
pub fn open_outside(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    let r = spawn_tool("open", &[path]);
    #[cfg(target_os = "linux")]
    let r = spawn_tool("xdg-open", &[path]);
    #[cfg(target_os = "windows")]
    let r = shell_execute(path);
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    let r = {
        let _ = path;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "no shell opener",
        ))
    };
    r
}

#[cfg(target_os = "windows")]
fn shell_execute(path: &Path) -> std::io::Result<()> {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            op: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    let file = wide(&path.to_string_lossy());
    let op = wide("open");
    let r = unsafe {
        ShellExecuteW(
            0,
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if r <= 32 {
        Err(std::io::Error::other("ShellExecuteW failed"))
    } else {
        Ok(())
    }
}

// ─────────────── VerCtrl (VerCtrl.cpp): мини-VCS на теневых копиях ───────────────

/// Команда версионного контроля (IDM_VER_*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerCmd {
    Edit,
    Commit,
    Revert,
    Diff,
}

/// Теневая копия: verc + путь с ':' → '_' (ConvertPath_to_Ctrl).
fn shadow_path(verc: &Path, path: &Path) -> PathBuf {
    let conv = path.to_string_lossy().replace(':', "_");
    let conv = conv.trim_start_matches(std::path::MAIN_SEPARATOR);
    let mut base = verc.to_string_lossy().into_owned();
    if !base.ends_with(std::path::MAIN_SEPARATOR) {
        base.push(std::path::MAIN_SEPARATOR);
    }
    PathBuf::from(format!("{base}{conv}"))
}

fn is_readonly(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|m| m.permissions().readonly())
        .unwrap_or(false)
}

fn set_readonly(path: &Path, ro: bool) -> std::io::Result<()> {
    let m = std::fs::metadata(path)?;
    let mut p = m.permissions();
    p.set_readonly(ro);
    std::fs::set_permissions(path, p)
}

/// VerCtrl.cpp (CApp::VerCtrl): Edit/Commit/Revert — теневое дерево под verc;
/// Diff возвращает путь тени для сравнения. Ok(None) — действие выполнено,
/// для Diff — тени нет (молчание, как в эталоне).
pub fn verctrl(cmd: VerCmd, verc: &Path, path: &Path) -> Result<Option<PathBuf>, String> {
    let err = |e: std::io::Error| e.to_string();
    let data = std::fs::read(path).map_err(err)?;
    let mtime = std::fs::metadata(path)
        .map_err(err)?
        .modified()
        .map_err(err)?;
    let shadow = shadow_path(verc, path);
    let shadow_data = std::fs::read(&shadow).ok();
    let shadow_mtime = std::fs::metadata(&shadow).and_then(|m| m.modified()).ok();
    let same_data = shadow_data.as_deref() == Some(data.as_slice());
    let same_time = shadow_mtime == Some(mtime);
    let identical = shadow_data.is_some() && same_data && same_time;

    match cmd {
        VerCmd::Edit => {
            if !is_readonly(path) {
                return Err("File is not read-only".to_string());
            }
            if !identical {
                if shadow_data.is_some() {
                    // Старую тень версионируем в _7vc/<name>/<NNN> (Edit).
                    let dir = shadow.parent().unwrap_or(verc);
                    let fname = path
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let vdir = dir.join("_7vc").join(&fname);
                    std::fs::create_dir_all(&vdir).map_err(err)?;
                    let mut max_val: i64 = -1;
                    if let Ok(rd) = std::fs::read_dir(&vdir) {
                        for e in rd.flatten() {
                            if let Some(n) = e.file_name().to_str()
                                && let Ok(v) = n.parse::<u32>()
                            {
                                max_val = max_val.max(i64::from(v));
                            }
                        }
                    }
                    let next = (max_val + 1).max(1) as u32;
                    std::fs::rename(&shadow, vdir.join(format!("{next:03}"))).map_err(err)?;
                }
                if let Some(parent) = shadow.parent() {
                    std::fs::create_dir_all(parent).map_err(err)?;
                }
                std::fs::write(&shadow, &data).map_err(err)?;
            }
            set_readonly(path, false).map_err(err)?;
            Ok(None)
        }
        VerCmd::Commit => {
            if is_readonly(path) {
                return Err("File is read-only".to_string());
            }
            if shadow_data.is_some() && same_data && !same_time {
                return Err(
                    "Same data, but different timestamps.\nUse `Revert` to recover timestamp."
                        .to_string(),
                );
            }
            // Примечание: штампы времени эталон скругляет под точность NTFS —
            // на кросс-платформе оставляем как есть.
            set_readonly(path, true).map_err(err)?;
            Ok(None)
        }
        VerCmd::Revert => {
            let Some(saved) = shadow_data else {
                return Err("No file to revert".to_string());
            };
            if !same_data {
                std::fs::write(path, &saved).map_err(err)?;
            }
            if let Some(t) = shadow_mtime {
                let f = std::fs::OpenOptions::new()
                    .write(true)
                    .open(path)
                    .map_err(err)?;
                f.set_modified(t).map_err(err)?;
            }
            set_readonly(path, true).map_err(err)?;
            Ok(None)
        }
        VerCmd::Diff => Ok(shadow_data.map(|_| shadow)),
    }
}

// ─────────────── SHA-256 -> file.sha256 (kHash_Generate_SHA256) ───────────────

/// Запись контрольных сумм `<sha256> *<name>` в `out` (md5sum-формат,
/// читается `7z t -thash`). names — относительные пути от dir.
pub fn write_sha256_file(dir: &Path, names: &[String], out: &Path) -> Result<usize, String> {
    let mut lines = String::new();
    let mut count = 0usize;
    for name in names {
        let path = dir.join(name);
        let mut files = Vec::new();
        if path.is_dir() {
            crate::hash::collect_files(&path, &path, &mut files).map_err(|e| e.to_string())?;
        } else {
            files.push(path.clone());
        }
        for f in files {
            let rel = f
                .strip_prefix(dir)
                .unwrap_or(&f)
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            let h = crate::hash::hash_file("SHA256", &f).map_err(|e| e.to_string())?;
            lines.push_str(&format!("{} *{rel}\n", h.to_lowercase()));
            count += 1;
        }
    }
    std::fs::write(out, lines).map_err(|e| e.to_string())?;
    Ok(count)
}

// ─────────────── Отправка почты с вложением (EMailMode, Update.cpp) ───────────────

/// Открыть почтовый клиент с вложениями: Windows — MAPI (Mapi32.dll),
/// Linux — xdg-email --attach, macOS — AppleScript Mail.
pub fn send_mail_attach(files: &[PathBuf]) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        send_mail_mapi(files)
    }
    #[cfg(target_os = "linux")]
    {
        let mut cmd = std::process::Command::new("xdg-email");
        for f in files {
            cmd.arg("--attach");
            cmd.arg(f);
        }
        cmd.spawn().map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        let mut script =
            String::from("tell application \"Mail\"\nset m to make new outgoing message\n");
        for f in files {
            script.push_str(&format!(
                "tell m to make new attachment with properties {{file name:POSIX file \"{}\"}} at after the last paragraph\n",
                f.display()
            ));
        }
        script.push_str("activate\nend tell");
        std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .spawn()
            .map(|_| ())
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        let _ = files;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "no mail client",
        ))
    }
}

#[cfg(target_os = "windows")]
fn send_mail_mapi(files: &[PathBuf]) -> std::io::Result<()> {
    // MAPISendMailW из Mapi32.dll (динамически — Update.cpp:1704-1791).
    #[repr(C)]
    struct MapiFileDescW {
        ul_reserved: u32,
        fl_flags: u32,
        n_position: u32,
        lpsz_path_name: *const u16,
        lpsz_file_name: *const u16,
        ul_reserved2: usize,
    }
    #[repr(C)]
    struct MapiMessageW {
        ul_reserved: u32,
        lpsz_subject: *const u16,
        lpsz_note_text: *const u16,
        lpsz_message_type: *const u16,
        lpsz_date_received: *const u16,
        lpsz_conversation_id: *const u16,
        fl_flags: u32,
        lp_originator: usize,
        n_recip_count: u32,
        lp_recips: usize,
        n_file_count: u32,
        lp_files: *const MapiFileDescW,
    }
    type SendMailW = unsafe extern "system" fn(usize, u32, *const MapiMessageW, u32, u32) -> u32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> isize;
        fn GetProcAddress(lib: isize, name: *const u8) -> usize;
        fn FreeLibrary(lib: isize) -> i32;
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    if files.is_empty() {
        return Err(std::io::Error::other("no files to attach"));
    }
    unsafe {
        let lib_name = wide("Mapi32.dll");
        let lib = LoadLibraryW(lib_name.as_ptr());
        if lib == 0 {
            return Err(std::io::Error::other("cannot load Mapi32.dll"));
        }
        let proc = GetProcAddress(lib, b"MAPISendMailW\0".as_ptr());
        if proc == 0 {
            FreeLibrary(lib);
            return Err(std::io::Error::other("no MAPISendMailW"));
        }
        let send: SendMailW = std::mem::transmute(proc);

        let paths: Vec<Vec<u16>> = files.iter().map(|f| wide(&f.to_string_lossy())).collect();
        let names: Vec<Vec<u16>> = files
            .iter()
            .map(|f| {
                wide(
                    &f.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                )
            })
            .collect();
        let mut descs: Vec<MapiFileDescW> = (0..files.len())
            .map(|i| MapiFileDescW {
                ul_reserved: 0,
                fl_flags: 0,
                n_position: u32::MAX,
                lpsz_path_name: paths[i].as_ptr(),
                lpsz_file_name: names[i].as_ptr(),
                ul_reserved2: 0,
            })
            .collect();
        let msg = MapiMessageW {
            ul_reserved: 0,
            lpsz_subject: std::ptr::null(),
            lpsz_note_text: std::ptr::null(),
            lpsz_message_type: std::ptr::null(),
            lpsz_date_received: std::ptr::null(),
            lpsz_conversation_id: std::ptr::null(),
            fl_flags: 0,
            lp_originator: 0,
            n_recip_count: 0,
            lp_recips: 0,
            n_file_count: descs.len() as u32,
            lp_files: descs.as_mut_ptr(),
        };
        const MAPI_DIALOG: u32 = 0x8;
        let r = send(0, 0, &msg, MAPI_DIALOG, 0);
        FreeLibrary(lib);
        if r != 0 {
            return Err(std::io::Error::other(format!("MAPISendMailW: {r}")));
        }
    }
    Ok(())
}
