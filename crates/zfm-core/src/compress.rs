//! Матрица параметров сжатия и расчёт памяти — порт `CompressDialog.cpp`
//! (UI/GUI): g_Formats/LevelsMask/kMethodsNames, SetLevel2/SetMethod2/
//! SetDictionary2/SetOrder2/SetSolidBlockSize2/SetNumThreads2/
//! SetMemUseCombo, GetMemoryUsage_Threads_Dict_DecompMem, валидация OnOK.
//!
//! Форматы по задаче: 7z, Zip, GZip, BZip2, xz, Tar (порядок комбо —
//! CBS_SORT: по имени без учёта регистра).

use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
use std::process::Command;

// ─────────────────────────── Форматы ───────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    SevenZip,
    BZip2,
    GZip,
    Tar,
    Xz,
    Zip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Copy,
    Lzma,
    Lzma2,
    Ppmd,
    BZip2,
    Deflate,
    Deflate64,
    PpmdZip,
    Gnu,
    Posix,
}

impl Method {
    /// kMethodsNames (CompressDialog.cpp:143) — имя метода в комбо/спеке.
    pub fn name(self) -> &'static str {
        match self {
            Method::Copy => "Copy",
            Method::Lzma => "LZMA",
            Method::Lzma2 => "LZMA2",
            Method::Ppmd => "PPMd",
            Method::BZip2 => "BZip2",
            Method::Deflate => "Deflate",
            Method::Deflate64 => "Deflate64",
            Method::PpmdZip => "PPMd",
            Method::Gnu => "GNU",
            Method::Posix => "POSIX",
        }
    }
}

// kFF_* (CompressDialog.cpp:241-246).
pub mod flags {
    pub const FILTER: u32 = 1 << 0;
    pub const SOLID: u32 = 1 << 1;
    pub const MULTI_THREAD: u32 = 1 << 2;
    pub const ENCRYPT: u32 = 1 << 3;
    pub const ENCRYPT_FILE_NAMES: u32 = 1 << 4;
    pub const MEM_USE: u32 = 1 << 5;
    pub const SFX: u32 = 1 << 6;
}

pub struct FormatInfo {
    pub format: Format,
    /// Имя в комбо форматов (g_Formats[].Name).
    pub name: &'static str,
    /// Расширение по умолчанию (addExtension, CompressFiles).
    pub ext: &'static str,
    /// LevelsMask: бит i = уровень i доступен.
    pub levels_mask: u16,
    /// Методы комбо (порядок g_*Methods; первый — «auto»).
    pub methods: &'static [Method],
    pub flags: u32,
}

const G_7Z: &[Method] = &[
    Method::Lzma2,
    Method::Lzma,
    Method::Ppmd,
    Method::BZip2,
    Method::Deflate,
    Method::Deflate64,
    Method::Copy,
];
const G_ZIP: &[Method] = &[
    Method::Deflate,
    Method::Deflate64,
    Method::BZip2,
    Method::Lzma,
    Method::PpmdZip,
];
const G_GZ: &[Method] = &[Method::Deflate];
const G_BZ2: &[Method] = &[Method::BZip2];
const G_XZ: &[Method] = &[Method::Lzma2];
const G_TAR: &[Method] = &[Method::Gnu, Method::Posix];

/// g_Formats (CompressDialog.cpp:274-355), отсортированы как CBS_SORT.
pub const FORMATS: [FormatInfo; 6] = [
    FormatInfo {
        format: Format::SevenZip,
        name: "7z",
        ext: "7z",
        levels_mask: (1 << 10) - 1,
        methods: G_7Z,
        flags: flags::FILTER
            | flags::SOLID
            | flags::MULTI_THREAD
            | flags::ENCRYPT
            | flags::ENCRYPT_FILE_NAMES
            | flags::MEM_USE
            | flags::SFX,
    },
    FormatInfo {
        format: Format::BZip2,
        name: "BZip2",
        ext: "bz2",
        levels_mask: (1 << 1) | (1 << 3) | (1 << 5) | (1 << 7) | (1 << 9),
        methods: G_BZ2,
        flags: flags::MULTI_THREAD | flags::MEM_USE,
    },
    FormatInfo {
        format: Format::GZip,
        name: "GZip",
        ext: "gz",
        levels_mask: (1 << 1) | (1 << 5) | (1 << 7) | (1 << 9),
        methods: G_GZ,
        flags: flags::MEM_USE,
    },
    FormatInfo {
        format: Format::Tar,
        name: "Tar",
        ext: "tar",
        levels_mask: 1 << 0,
        methods: G_TAR,
        flags: 0,
    },
    FormatInfo {
        format: Format::Xz,
        name: "xz",
        ext: "xz",
        levels_mask: (1 << 10) - 1 - (1 << 0), // store не поддержан
        methods: G_XZ,
        flags: flags::SOLID | flags::MULTI_THREAD | flags::MEM_USE,
    },
    FormatInfo {
        format: Format::Zip,
        name: "Zip",
        ext: "zip",
        levels_mask: (1 << 0) | (1 << 1) | (1 << 3) | (1 << 5) | (1 << 7) | (1 << 9),
        methods: G_ZIP,
        flags: flags::MULTI_THREAD | flags::ENCRYPT | flags::MEM_USE,
    },
];

pub fn format_index(f: Format) -> usize {
    FORMATS.iter().position(|i| i.format == f).unwrap()
}

/// g_Levels (CompressDialog.cpp:112): имя уровня; уровни с пустыми
/// слотами (2/4/6/8) — в комбо не попадают.
/// Заполнение комбо уровней: значения уровней по LevelsMask
/// (SetLevel2: "0 - Store", "1 - Fastest", ...).
pub fn level_items(info: &FormatInfo) -> Vec<(u8, String)> {
    // g_Levels[]: Store, Fastest, 0, Fast, 0, Normal, 0, Maximum, 0, Ultra;
    // langID==0 → в комбо просто число (SetLevel2).
    const NAMES: [Option<&str>; 10] = [
        Some("Store"),
        Some("Fastest"),
        None,
        Some("Fast"),
        None,
        Some("Normal"),
        None,
        Some("Maximum"),
        None,
        Some("Ultra"),
    ];
    (0u8..10)
        .filter(|i| info.levels_mask & (1 << i) != 0)
        .map(|i| match NAMES[i as usize] {
            Some(n) => (i, format!("{i} - {n}")),
            None => (i, i.to_string()),
        })
        .collect()
}

/// Методы формата после фильтров SetMethod2: для 7z скрыты
/// Copy/Deflate/Deflate64; sfx — только Copy/LZMA/LZMA2/PPMd
/// (IsMethodSupportedBySfx).
fn filtered_methods(info: &FormatInfo, sfx: bool) -> Vec<Method> {
    info.methods
        .iter()
        .copied()
        .filter(|m| {
            if info.format == Format::SevenZip
                && matches!(m, Method::Copy | Method::Deflate | Method::Deflate64)
            {
                return false;
            }
            if sfx
                && !matches!(
                    m,
                    Method::Copy | Method::Lzma | Method::Lzma2 | Method::Ppmd
                )
            {
                return false;
            }
            true
        })
        .collect()
}

/// SetMethod2: первый метод списка пишется как auto («*  X», id=-1),
/// остальные — конкретными строками.
pub fn method_items(info: &FormatInfo, sfx: bool) -> Vec<(Option<Method>, String)> {
    let methods = filtered_methods(info, sfx);
    let mut out = Vec::with_capacity(methods.len());
    for (i, m) in methods.iter().enumerate() {
        if i == 0 {
            out.push((None, format!("*  {}", m.name())));
        } else {
            out.push((Some(*m), m.name().to_string()));
        }
    }
    out
}

/// Метод авто-строки (m==0 в SetMethod2) = первый фильтрованный метод.
pub fn auto_method(info: &FormatInfo, sfx: bool) -> Option<Method> {
    filtered_methods(info, sfx).into_iter().next()
}

// ─────────────────────────── Словари ───────────────────────────

pub const K_LZMA_MAX_DICT: u64 = (15u64) << 28; // 3.75 GiB (kLzmaMaxDictSize)

/// _auto_Dict по методу и уровню (SetDictionary2).
pub fn auto_dict(m: Method, level: u8) -> u64 {
    match m {
        Method::Lzma | Method::Lzma2 => {
            // 64-битный size_t: level<=4 → 1<<(level*2+16); level<=8 →
            // 1<<(level+20); иначе 1<<28.
            if level <= 4 {
                1u64 << (level as u32 * 2 + 16)
            } else if level <= 8 {
                1u64 << (level as u32 + 20)
            } else {
                1u64 << 28
            }
        }
        Method::Ppmd | Method::PpmdZip => 1u64 << (level as u32 + 19),
        Method::Deflate => 1 << 15,
        Method::Deflate64 => 1 << 16,
        Method::BZip2 => {
            if level >= 5 {
                900 << 10
            } else if level >= 3 {
                500 << 10
            } else {
                100 << 10
            }
        }
        Method::Copy => 0,
        _ => 0,
    }
}

/// Формат значения словаря (Combo_AddDict2:1825): «N MB» / «N KB» / «N B».
pub fn dict_display(v: u64) -> String {
    let (shift, suffix) = if v & 0xFFFFF == 0 {
        (20, "MB")
    } else if v & 0x3FF == 0 {
        (10, "KB")
    } else {
        (0, "B")
    };
    format!("{} {suffix}", v >> shift)
}

/// Формат размера (Add_Size:2390, solid/память): G/M/K/B.
pub fn size_display(v: u64) -> String {
    let (shift, suffix) = if v & 0x3FFF_FFFF == 0 {
        (30, "GB")
    } else if v & 0xFFFFF == 0 {
        (20, "MB")
    } else if v & 0x3FF == 0 {
        (10, "KB")
    } else {
        (0, "B")
    };
    format!("{} {suffix}", v >> shift)
}

/// Элементы комбо словаря: None — auto (первый), дальше значения по
/// SetDictionary2. Показ auto — вычисленное значение.
pub fn dict_items(m: Method, level: u8) -> Vec<Option<u64>> {
    let mut out = Vec::new();
    match m {
        Method::Lzma | Method::Lzma2 => {
            // Цикл i=30..62 (пропуски 31..37 и 39), cap 3.75 GiB.
            for i in 30u32..=62 {
                if i < 38 && i != 30 && i != 34 {
                    continue;
                }
                if i == 39 {
                    continue;
                }
                let dict_up = (2u64 + u64::from(i & 1)) << (i / 2);
                let dict = dict_up.min(K_LZMA_MAX_DICT);
                out.push(Some(dict));
            }
        }
        Method::Ppmd => {
            // i=38..62 без 39; cap 4 GiB - 1 KiB (kPpmd_Default_4g).
            let cap = u64::from(0u32.wrapping_sub(1 << 10));
            for i in 38u32..=62 {
                if i == 39 {
                    continue;
                }
                let dict_up = (2u64 + u64::from(i & 1)) << (i / 2);
                out.push(Some(dict_up.min(cap)));
            }
        }
        Method::PpmdZip => {
            for i in 20..=28 {
                out.push(Some(1u64 << i));
            }
        }
        Method::Deflate => out.push(Some(1 << 15)),
        Method::Deflate64 => out.push(Some(1 << 16)),
        Method::BZip2 => {
            for i in 1..=9 {
                out.push(Some(((i as u64) * 100) << 10));
            }
        }
        Method::Copy => out.push(Some(0)),
        _ => {} // GNU/POSIX — без словаря
    }
    let _ = level;
    if out.is_empty() {
        return out;
    }
    let mut res = vec![None]; // AddDict2(k_Auto_Dict, _auto_Dict)
    res.append(&mut out);
    res
}

// ─────────────────────────── Word size ───────────────────────────

/// _auto_Order (SetOrder2).
pub fn auto_order(m: Method, level: u8) -> u32 {
    match m {
        Method::Lzma | Method::Lzma2 => {
            if level < 7 {
                32
            } else {
                64
            }
        }
        Method::Deflate | Method::Deflate64 => {
            if level >= 9 {
                128
            } else if level >= 7 {
                64
            } else {
                32
            }
        }
        Method::Ppmd => {
            if level >= 9 {
                32
            } else if level >= 7 {
                16
            } else if level >= 5 {
                6
            } else {
                4
            }
        }
        Method::PpmdZip => u32::from(level) + 3,
        _ => 1,
    }
}

/// Элементы word size: None — auto; значения по SetOrder2.
pub fn order_items(m: Method) -> Vec<Option<u32>> {
    let mut out = Vec::new();
    match m {
        Method::Lzma | Method::Lzma2 => {
            for i in 4..16 {
                let mut order = (2u32 + (i & 1)) << (i / 2);
                if order > 256 {
                    order = 273;
                }
                out.push(Some(order));
            }
        }
        Method::Deflate => {
            for i in 4..16 {
                let mut order = (2u32 + (i & 1)) << (i / 2);
                if order > 256 {
                    order = 258;
                }
                out.push(Some(order));
            }
        }
        Method::Deflate64 => {
            for i in 4..16 {
                let mut order = (2u32 + (i & 1)) << (i / 2);
                if order > 256 {
                    order = 257;
                }
                out.push(Some(order));
            }
        }
        Method::Ppmd => {
            // 2, 3, затем (4+((i-2)&3))<<((i-2)/4) до 32.
            for i in 0u32.. {
                let order = if i < 2 {
                    i + 2
                } else {
                    (4 + ((i - 2) & 3)) << ((i - 2) / 4)
                };
                out.push(Some(order));
                if order >= 32 {
                    break;
                }
            }
        }
        Method::PpmdZip => {
            for i in 2..=16 {
                out.push(Some(i));
            }
        }
        _ => {}
    }
    if out.is_empty() {
        return out;
    }
    let mut res = vec![None]; // AddOrder_Auto()
    res.append(&mut out);
    res
}

// ─────────────────────────── Solid / threads ───────────────────────────

pub const K_SOLID_NO: u64 = 0;
pub const K_SOLID_FULL: u64 = 64;

/// Get_Lzma2_ChunkSize (CompressDialog.cpp:2374).
pub fn lzma2_chunk_size(dict: u64) -> u64 {
    let mut cs = dict << 2;
    const K_MIN: u64 = 1 << 20;
    const K_MAX: u64 = 1 << 28;
    cs = cs.clamp(K_MIN, K_MAX);
    if cs < dict {
        cs = dict;
    }
    cs = cs.div_ceil(K_MIN) * K_MIN;
    cs
}

/// _auto_Solid (SetSolidBlockSize2): размер блока по умолчанию.
/// Возвращает (auto_size, items): items — значения для комбо
/// (None = auto, 0 = Non-solid, 2^20..=2^36 — размеры блока, 64 = Solid).
pub fn solid_items(info: &FormatInfo, level: u8) -> Vec<Option<u64>> {
    if info.flags & flags::SOLID == 0 || level == 0 {
        return Vec::new(); // SetSolidBlockSize2: ResetContent + return
    }
    let mut out = vec![None];
    if info.format == Format::SevenZip {
        out.push(Some(K_SOLID_NO)); // "Non-solid"
    }
    for i in 20..=36 {
        out.push(Some(1u64 << i));
    }
    out.push(Some(K_SOLID_FULL)); // "Solid"
    out
}

/// Значение auto-блока (для подписи «*  N MB»).
pub fn auto_solid(info: &FormatInfo, m: Option<Method>, dict: u64) -> u64 {
    if info.flags & flags::SOLID == 0 {
        return 0;
    }
    let dict = if dict == u64::MAX || dict == 0 {
        1 << 25
    } else {
        dict
    };
    let cs = lzma2_chunk_size(dict);
    if info.format == Format::SevenZip {
        let mut block_size;
        let mut k_max = 1u64 << 32;
        if m == Some(Method::Lzma2) {
            block_size = cs << 6;
            k_max = 1u64 << 34;
        } else {
            let mut dict2 = dict;
            if m == Some(Method::BZip2) {
                dict2 = (dict2 / 100000).max(1) * 100000;
            }
            block_size = dict2 << 7;
        }
        block_size = block_size.clamp(1 << 24, k_max);
        block_size
    } else {
        cs
    }
}

/// Число потоков (SetNumThreads2): максимум по методу/формату.
pub fn thread_max(info: &FormatInfo, m: Option<Method>) -> u32 {
    if info.flags & flags::MULTI_THREAD == 0 {
        return 1;
    }
    if info.format == Format::Zip {
        return 128; // 8 << (sizeof(size_t)/2) на 64-бит
    }
    if info.format == Format::Xz {
        return 512;
    }
    match m {
        Some(Method::Lzma) => 2,
        Some(Method::Lzma2) => 512,
        Some(Method::BZip2) => 64,
        Some(Method::Copy)
        | Some(Method::Ppmd)
        | Some(Method::Deflate)
        | Some(Method::Deflate64)
        | Some(Method::PpmdZip) => 1,
        _ => 2, // GNU/POSIX и auto
    }
}

// ─────────────────────────── MemUse ───────────────────────────

/// Элементы «Memory usage for Compressing» (SetMemUseCombo):
/// None — «*  80%» (auto); Some(p) — проценты; Some(b) — байты.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemUse {
    Auto80,
    Percent(u64),
    Bytes(u64),
}

pub fn mem_use_items() -> Vec<MemUse> {
    let mut out = vec![MemUse::Auto80];
    for i in (10..=100).step_by(10) {
        out.push(MemUse::Percent(i));
    }
    // i=54..=86: (2+(i&1))<<(i/2) — 256 MB … 16 TB (64-бит).
    for i in 54u32..=86 {
        let v = (2u64 + u64::from(i & 1)) << (i / 2);
        out.push(MemUse::Bytes(v));
    }
    out
}

/// AddMemSize (CompressDialog.cpp:2714): «G» только при ≥2 GiB и кратно
/// GiB, иначе всегда MB.
pub fn mem_size_display(v: u64) -> String {
    if v >= (1u64 << 31) && v & 0x3FFF_FFFF == 0 {
        format!("{} GB", v >> 30)
    } else {
        format!("{} MB", v >> 20)
    }
}

pub fn mem_use_display(mu: MemUse) -> String {
    match mu {
        MemUse::Auto80 => "*  80%".to_string(),
        MemUse::Percent(p) => format!("{p}%"),
        MemUse::Bytes(b) => mem_size_display(b),
    }
}

/// CMemUse::GetBytes(_ramSize_Reduced): процент — от reduced RAM.
pub fn mem_use_bytes(mu: MemUse, ram_reduced: u64) -> u64 {
    match mu {
        MemUse::Auto80 => ram_reduced / 100 * 80,
        MemUse::Percent(p) => ram_reduced / 100 * p.min(100),
        // Get_MemUse_Bytes: значение == reduced RAM → авто-лимит.
        MemUse::Bytes(b) => {
            if b == ram_reduced {
                ram_reduced / 100 * 80
            } else {
                b
            }
        }
    }
}

// ─────────────────────────── Расчёт памяти ───────────────────────────

/// GetMemoryUsage_Threads_Dict_DecompMem (CompressDialog.cpp:2904-3068).
/// Возвращает (для сжатия, для распаковки); u64::MAX = «?».
pub fn mem_usage(
    info: &FormatInfo,
    m: Option<Method>,
    level: u8,
    dict64: u64,
    threads: u32,
) -> (u64, u64) {
    let decompress;
    if level == 0 {
        return (1 << 20, 1 << 20);
    }
    let mut size = 0u64;
    if info.flags & flags::FILTER != 0 && level >= 9 {
        size += (12 << 20) * 2 + (5 << 20); // BCJ + 2×Delta
    }
    // Zip: главные потоки + 64 МБ на поток (>1).
    let mut num_main_zip_threads = 1u32;
    if info.format == Format::Zip {
        let num_sub = if m == Some(Method::Lzma) && threads > 1 && level >= 5 {
            2
        } else {
            1
        };
        num_main_zip_threads = (threads / num_sub).max(1);
        if num_main_zip_threads > 1 {
            size += (u64::from(num_main_zip_threads) * 64) << 20;
        } else {
            num_main_zip_threads = 1;
        }
    }
    let method = match m {
        Some(m) => m,
        None => return (u64::MAX, u64::MAX),
    };
    if dict64 == u64::MAX {
        return (u64::MAX, u64::MAX);
    }

    match method {
        Method::Lzma | Method::Lzma2 => {
            let dict = dict64.min(K_LZMA_MAX_DICT) as u32;
            // Хеш-таблица (hs) — порт битовых операций оригинала.
            let mut hs = dict.wrapping_sub(1);
            hs |= hs >> 1;
            hs |= hs >> 2;
            hs |= hs >> 4;
            hs |= hs >> 8;
            hs >>= 1;
            if hs >= (1 << 24) {
                hs >>= 1;
            }
            hs |= (1 << 16) - 1;
            if level < 5 {
                hs |= (256 << 10) - 1;
            }
            hs = hs.wrapping_add(1);
            let mut size1 = u64::from(hs) * 4;
            size1 += u64::from(dict) * 4;
            if level >= 5 {
                size1 += u64::from(dict) * 4;
            }
            size1 += 2 << 20;

            let mut num_threads1 = 1u32;
            if threads > 1 && level >= 5 {
                size1 += (2 << 20) + (4 << 20);
                num_threads1 = 2;
            }
            let num_block_threads = (threads / num_threads1).max(1);

            let mut chunk_size = 0u64;
            if method != Method::Lzma && num_block_threads != 1 {
                chunk_size = lzma2_chunk_size(dict64);
            }
            if chunk_size == 0 {
                const K_BLOCK_MAX: u64 = u32::MAX as u64 - (1 << 16);
                let mut block_size =
                    u64::from(dict) + (1 << 16) + if num_threads1 > 1 { 1 << 20 } else { 0 };
                block_size += block_size >> if block_size < (1 << 30) { 1 } else { 2 };
                block_size = block_size.min(K_BLOCK_MAX);
                size += u64::from(num_block_threads) * (size1 + block_size);
            } else {
                size += u64::from(num_block_threads) * (size1 + chunk_size);
                let mut num_pack_chunks = num_block_threads + num_block_threads / 8 + 1;
                if chunk_size < (1 << 26) {
                    num_pack_chunks += 1;
                }
                if chunk_size < (1 << 24) {
                    num_pack_chunks += 1;
                }
                if chunk_size < (1 << 22) {
                    num_pack_chunks += 1;
                }
                size += u64::from(num_pack_chunks) * chunk_size;
            }
            decompress = u64::from(dict) + (2 << 20);
            (size, decompress)
        }
        Method::Ppmd => {
            decompress = dict64 + (2 << 20);
            (size + decompress, decompress)
        }
        Method::Deflate | Method::Deflate64 => {
            let size1 = (3 << 20) + (1 << 20);
            size += size1 * u64::from(num_main_zip_threads);
            decompress = 2 << 20;
            (size, decompress)
        }
        Method::BZip2 => {
            decompress = 7 << 20;
            (size + (10 << 20) * u64::from(threads), decompress)
        }
        Method::PpmdZip => {
            decompress = dict64 + (2 << 20);
            (size + decompress * u64::from(threads), decompress)
        }
        _ => (u64::MAX, u64::MAX), // Copy/GNU/POSIX
    }
}

/// AddMemUsage (CompressDialog.cpp:3072): ceil до MB/GB/TB.
pub fn mem_display(v: u64) -> String {
    if v == u64::MAX {
        return "?".to_string();
    }
    if v <= 16 << 30 {
        format!("{} MB", v.div_ceil(1 << 20))
    } else if v <= 64 << 40 {
        format!("{} GB", v.div_ceil(1 << 30))
    } else {
        format!("{} TB", v.div_ceil(1 << 40))
    }
}

// ─────────────────────────── Система (для auto-лимита) ───────────────────────────

pub fn cpu_count() -> u32 {
    std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1)
}

/// _ramSize (OnInit): полный объём RAM; reduced = max(рам, 64 МБ).
pub fn system_ram() -> u64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct MemoryStatusEx {
            dw_length: u32,
            dw_memory_load: u32,
            ull_total_phys: u64,
            ull_avail_phys: u64,
            ull_total_page_file: u64,
            ull_avail_page_file: u64,
            ull_total_virtual: u64,
            ull_avail_virtual: u64,
            ull_avail_extended_virtual: u64,
        }
        // Edition 2024: extern-блок обязан быть unsafe.
        unsafe extern "system" {
            fn GlobalMemoryStatusEx(buf: *mut MemoryStatusEx) -> i32;
        }
        let mut s = MemoryStatusEx {
            dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
            ..Default::default()
        };
        let ok = unsafe { GlobalMemoryStatusEx(&mut s) };
        if ok != 0 && s.ull_total_phys > 0 {
            return s.ull_total_phys;
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    let kb: u64 = rest
                        .trim()
                        .trim_end_matches("kB")
                        .trim()
                        .parse()
                        .unwrap_or(0);
                    if kb > 0 {
                        return kb << 10;
                    }
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = Command::new("sysctl").args(["-n", "hw.memsize"]).output() {
            if let Ok(s) = String::from_utf8(out.stdout) {
                if let Ok(v) = s.trim().parse::<u64>() {
                    if v > 0 {
                        return v;
                    }
                }
            }
        }
    }
    8 << 30 // резерв: 8 ГБ
}

/// _ramSize / _ramSize_Reduced / _ramUsage_Auto (OnInit, CompressDialog.cpp:439-458).
pub fn ram_info() -> (u64, u64, u64) {
    let ram = system_ram();
    let reduced = ram.max(1 << 26);
    (ram, reduced, reduced / 100 * 80)
}

// ─────────────────────────── Валидация (OnOK) ───────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    /// k_IncorrectPathMessage.
    IncorrectPath,
    /// IDS_PASSWORD_USE_ASCII (только Zip).
    PasswordAscii,
    /// IDS_PASSWORD_TOO_LONG (Zip + AES).
    PasswordTooLong,
    /// IDS_PASSWORD_NOT_MATCH.
    PasswordNotMatch,
    /// IDS_MEM_OPERATION_BLOCKED + требуемый/лимит (компактная форма).
    MemBlocked { required: u64, limit: u64 },
}

impl ValidationError {
    pub fn message(&self) -> String {
        match self {
            ValidationError::IncorrectPath => "Incorrect path".to_string(),
            ValidationError::PasswordAscii => {
                "Use only ASCII characters in the password.".to_string()
            }
            ValidationError::PasswordTooLong => "Password is too long.".to_string(),
            ValidationError::PasswordNotMatch => "Passwords do not match.".to_string(),
            ValidationError::MemBlocked { required, limit } => format!(
                "Operation is blocked\n7-Zip requires big memory: {}\nMemory usage limit set by 7-Zip: {}",
                mem_display(*required),
                mem_display(*limit)
            ),
        }
    }
}

/// Проверки OnOK (CompressDialog.cpp:1066-1123).
/// `aes` — выбран ли метод шифрования AES-* (Zip).
#[allow(clippy::too_many_arguments)] // параметры OnOK
pub fn validate(
    archive_name: &str,
    is_zip: bool,
    aes: bool,
    password1: &str,
    password2: &str,
    show_password: bool,
    mem_required: u64,
    mem_limit: u64,
) -> Result<(), ValidationError> {
    if archive_name.trim().is_empty() {
        return Err(ValidationError::IncorrectPath);
    }
    if is_zip && !password1.is_ascii() {
        return Err(ValidationError::PasswordAscii);
    }
    if is_zip && aes && password1.chars().count() > 99 {
        return Err(ValidationError::PasswordTooLong);
    }
    if !show_password && password1 != password2 {
        return Err(ValidationError::PasswordNotMatch);
    }
    if mem_required != u64::MAX && mem_required > mem_limit {
        return Err(ValidationError::MemBlocked {
            required: mem_required,
            limit: mem_limit,
        });
    }
    Ok(())
}

/// CreateArchiveName (UI/Common/ArchiveName.cpp:32) — базовое имя архива:
/// 1 файл → stem; 1 папка → её имя; много → имя родительской папки;
/// иначе «Archive».
pub fn default_archive_stem(names: &[String], any_is_dir: bool, folder_name: &str) -> String {
    if names.len() > 1 {
        return if folder_name.is_empty() {
            "Archive".to_string()
        } else {
            folder_name.to_string()
        };
    }
    if let Some(first) = names.first() {
        if any_is_dir {
            return first.clone();
        }
        // один файл: убрать расширение, если точка ровно одна и не первая
        // (ArchiveName.cpp: dotPos > 0 && второй точки нет).
        if first.matches('.').count() == 1
            && let Some(dot) = first.find('.')
            && dot > 0
        {
            return first[..dot].to_string();
        }
        return first.clone();
    }
    "Archive".to_string()
}

/// Замена расширения архива при смене формата (SetArchiveName2):
/// .7z/.zip/.tar/.gz/.bz2/.xz/.exe — на расширение нового формата.
pub fn replace_arc_ext(name: &str, new_ext: &str) -> String {
    const ARC_EXTS: [&str; 7] = ["7z", "zip", "tar", "gz", "bz2", "xz", "exe"];
    if let Some((stem, ext)) = name.rsplit_once('.')
        && ARC_EXTS.iter().any(|e| e.eq_ignore_ascii_case(ext))
    {
        return format!("{stem}.{new_ext}");
    }
    format!("{name}.{new_ext}")
}

// ─────────────── Консольный 7z (2026-11-24) ───────────────
// Функции натягиваются на консольный 7z. Windows ищет исполняемый файл
// в папке билда (рядом с нашим бинарником: target\debug\7z.exe), затем —
// в PATH; на Unix — 7zz/7z по той же схеме.

/// Имена консольного 7z по платформе (ip7z: 7zz — Linux/macOS, 7z[.exe] — Windows).
pub const SEVEN_Z_EXE_NAMES: &[&str] = if cfg!(windows) {
    &["7z.exe"]
} else {
    &["7zz", "7z"]
};

/// Консольный 7z в указанной папке.
pub fn find_7z_in(dir: &Path) -> Option<PathBuf> {
    SEVEN_Z_EXE_NAMES
        .iter()
        .map(|n| dir.join(n))
        .find(|p| p.is_file())
}

/// Поиск консольного 7z в строке PATH (тестируемо без env).
pub fn find_7z_in_path(path_value: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(path_value).find_map(|d| find_7z_in(&d))
}

/// Стандартные папки установки 7-Zip на Windows: установщик НЕ добавляет
/// 7z в PATH — Program Files ищем после PATH.
fn find_7z_in_standard_dirs() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        for var in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(base) = std::env::var_os(var) {
                let p = find_7z_in(&PathBuf::from(base).join("7-Zip"));
                if p.is_some() {
                    return p;
                }
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Поиск консольного 7z: override `ZFM_7Z` (пустой = «нет»), затем папка
/// нашего бинарника (папка билда), затем PATH, затем стандартные папки
/// установки (Windows Program Files).
pub fn find_7z() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ZFM_7Z") {
        let p = PathBuf::from(p);
        return if p.as_os_str().is_empty() {
            None
        } else {
            Some(p)
        };
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
        && let Some(p) = find_7z_in(dir)
    {
        return Some(p);
    }
    if let Some(paths) = std::env::var_os("PATH")
        && let Some(p) = find_7z_in_path(&paths)
    {
        return Some(p);
    }
    find_7z_in_standard_dirs()
}

/// Запуск консольного 7z (синхронно): например
/// `run_7z(&exe, &["t", path], None)` — Test archive; `cwd` — рабочая папка
/// (относительные имена файлов в архиве считаются от неё).
pub fn run_7z(
    exe: &Path,
    args: &[&str],
    cwd: Option<&Path>,
) -> std::io::Result<std::process::Output> {
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.output()
}

// ─────────────── Листинг архива как папки (7z l -slt) ───────────────

/// Запись внутри архива (результат `7z l -slt`, OpenItemInside).
#[derive(Debug, Clone)]
pub struct ArcEntry {
    /// Путь внутри архива через '/': "dir/file.txt".
    pub rel: String,
    pub size: u64,
    pub is_dir: bool,
    pub modified: Option<std::time::SystemTime>,
}

/// Листинг архива: заголовок (первый блок -slt) + записи.
#[derive(Debug, Clone)]
pub struct ArcListing {
    /// «Key = Value» из блока архива (Type, Physical Size, Method, …).
    pub header: Vec<(String, String)>,
    pub items: Vec<ArcEntry>,
}

/// Парсер тех. листинга `7z l -slt`: блок архива → «----------» → блоки
/// записей «Key = Value», разделённые пустыми строками.
pub fn parse_slt(text: &str) -> Vec<ArcEntry> {
    parse_slt_full(text).items
}

/// Полный парсер -slt: шапка архива + записи.
pub fn parse_slt_full(text: &str) -> ArcListing {
    let mut blocks: Vec<Vec<(&str, &str)>> = Vec::new();
    let mut cur: Vec<(&str, &str)> = Vec::new();
    let mut started = false;
    let mut header: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t == "----------" {
            if started && !cur.is_empty() {
                blocks.push(std::mem::take(&mut cur));
            } else {
                // Блок архива (до разделителя) — шапка, не записи.
                header = cur
                    .drain(..)
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect();
            }
            started = true;
            continue;
        }
        if t.is_empty() {
            if started && !cur.is_empty() {
                blocks.push(std::mem::take(&mut cur));
            }
            continue;
        }
        if let Some((k, v)) = t.split_once(" = ") {
            cur.push((k.trim(), v.trim()));
        }
    }
    if started && !cur.is_empty() {
        blocks.push(cur);
    }
    let items = blocks
        .iter()
        .filter_map(|kv| {
            let get = |key: &str| kv.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
            let rel = get("Path")?.to_string();
            if rel.is_empty() {
                return None;
            }
            let size = get("Size").and_then(|v| v.parse().ok()).unwrap_or(0);
            let is_dir =
                get("Attributes").is_some_and(|a| a.starts_with('D')) || rel.ends_with('/');
            let modified = get("Modified").and_then(parse_slt_time);
            Some(ArcEntry {
                rel,
                size,
                is_dir,
                modified,
            })
        })
        .collect();
    ArcListing { header, items }
}

/// "2026-11-24 21:54:40.2965561" → SystemTime (UTC).
fn parse_slt_time(s: &str) -> Option<std::time::SystemTime> {
    use std::time::{Duration, UNIX_EPOCH};
    let (d, t) = s.split_once(' ')?;
    let mut dp = d.split('-');
    let y: i64 = dp.next()?.parse().ok()?;
    let mo: u32 = dp.next()?.parse().ok()?;
    let da: u32 = dp.next()?.parse().ok()?;
    let mut tp = t.split(':');
    let h: u32 = tp.next()?.parse().ok()?;
    let mi: u32 = tp.next()?.parse().ok()?;
    let sec_all = tp.next()?;
    let (sec_s, frac_s) = sec_all.split_once('.').unwrap_or((sec_all, "0"));
    let sec: u64 = sec_s.parse().ok()?;
    let mut nanos = 0u32;
    let mut scale = 100_000_000u32;
    for c in frac_s.chars().take(9) {
        nanos += c.to_digit(10)? * scale;
        scale /= 10;
    }
    let days = days_from_civil(y, mo, da);
    let total = days * 86400 + i64::from(h) * 3600 + i64::from(mi) * 60 + sec as i64;
    Some(UNIX_EPOCH + Duration::new(total.max(0) as u64, nanos))
}

/// Гражданская дата → дни от 1970-01-01 (Hinnant, days_from_civil).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = i64::from(if m > 2 { m - 3 } else { m + 9 });
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Листинг архива консольным 7z (`l -slt [-t<тип>] [-p<пароль>]`).
/// Пароль всегда передаётся (пустой = «не спрашивать»): без `-p` консольный 7z
/// виснет на запросе пароля из tty (stdin перенаправлен).
pub fn list_archive(
    exe: &Path,
    arc: &Path,
    type_hint: Option<&str>,
    password: Option<&str>,
) -> std::io::Result<ArcListing> {
    let arc_s = arc.to_string_lossy().into_owned();
    let mut args = vec!["l".to_string(), "-slt".to_string()];
    if let Some(t) = type_hint {
        args.push(format!("-t{t}"));
    }
    args.push(format!("-p{}", password.unwrap_or("")));
    args.push(arc_s);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = run_7z(exe, &refs, None)?;
    if !out.status.success() {
        let mut msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if msg.is_empty() {
            msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
        }
        return Err(std::io::Error::other(msg));
    }
    Ok(parse_slt_full(&String::from_utf8_lossy(&out.stdout)))
}

/// Ошибка похожа на запрос пароля (для повтора с `-p`).
pub fn is_password_error(text: &str) -> bool {
    let t = text.to_lowercase();
    t.contains("password") || t.contains("headers error") || t.contains("encrypted")
}

// ─────────────── Прогресс заданий (7z -bsp1) ───────────────

/// Прогресс текущего задания 7z (пишет run_7z_jobs_progress, читает
/// прогресс-диалог). `-bsp1` пишет «NN% [N + ]имя» с перерисовкой `\b`.
#[derive(Debug, Default, Clone)]
pub struct JobProgress {
    /// Процент выполнения (0..=100, последний из потока).
    pub pct: u32,
    /// Всего байт («N file(s), M bytes»); 0 = неизвестно.
    pub total: u64,
    /// Текущий файл.
    pub current: String,
    /// Задание выполняется.
    pub active: bool,
    /// Запрошена отмена (Cancel прогресс-диалога).
    pub cancel: bool,
}

/// Общий прогресс текущего задания 7z.
pub static PROGRESS: std::sync::Mutex<JobProgress> = std::sync::Mutex::new(JobProgress {
    pct: 0,
    total: 0,
    current: String::new(),
    active: false,
    cancel: false,
});

/// Сканирование окна вывода `-bsp1`: общий объём, процент, текущий файл.
/// Совпадения берём ПОСЛЕДНИЕ (процент монотонен); окно перекрывается на
/// хвост, чтобы совпадение не резалось на границе прочитанных кусков.
fn scan_progress(window: &str, p: &mut JobProgress) {
    // Общий объём: «2 files, 5120000 bytes» (не «Archive size: …»!).
    if p.total == 0 {
        let mut rest = window;
        while let Some(pos) = rest.find(" file") {
            let tail = &rest[pos..];
            if let Some(e) = tail.find(" bytes")
                && let Some(ds) = tail[..e].rfind(", ")
            {
                let digits: String = tail[ds + 2..e]
                    .chars()
                    .filter(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(v) = digits.parse::<u64>()
                    && v > 0
                {
                    p.total = v;
                }
            }
            rest = &rest[pos + 5..];
        }
    }
    // Последний «NN%» (0..=100) + имя после него.
    let b = window.as_bytes();
    for i in (0..window.len()).rev() {
        if b[i] != b'%' {
            continue;
        }
        let mut j = i;
        let mut val: u32 = 0;
        let mut mul: u32 = 1;
        let mut nd = 0;
        while j > 0 && nd < 3 {
            let c = b[j - 1];
            if c.is_ascii_digit() {
                val += u32::from(c - b'0') * mul;
                mul *= 10;
                nd += 1;
                j -= 1;
            } else {
                break;
            }
        }
        if nd == 0 || val > 100 {
            continue;
        }
        p.pct = val;
        // Имя: «…% + big.bin» / «…% 1 + b.bin» — до перерисовки '\b'.
        let rest = window[i + 1..].trim_start();
        if let Some(k) = rest.find('+')
            && k <= 8
        {
            let name: String = rest[k + 1..]
                .trim_start()
                .chars()
                .take_while(|c| *c != '\x08')
                .collect();
            let name = name.trim().to_string();
            if !name.is_empty() {
                p.current = name;
            }
        }
        break;
    }
}

/// Как `run_7z_jobs`, но с `-bsp1`: живой прогресс в `PROGRESS` (для
/// прогресс-диалога) и опрос отмены (Cancel → kill процесса). Отмена →
/// `(false, "Cancelled")`.
pub fn run_7z_jobs_progress(
    exe: &std::path::Path,
    jobs: &[(Vec<String>, Option<std::path::PathBuf>)],
) -> (bool, String) {
    {
        let mut p = PROGRESS.lock().unwrap_or_else(|e| e.into_inner());
        *p = JobProgress {
            active: true,
            ..JobProgress::default()
        };
    }
    let mut ok = true;
    let mut summary = String::new();
    'jobs: for (args, cwd) in jobs {
        let mut full = args.clone();
        if !full.iter().any(|a| a == "-bsp1") {
            full.push("-bsp1".to_string());
        }
        let refs: Vec<&str> = full.iter().map(String::as_str).collect();
        let mut cmd = std::process::Command::new(exe);
        cmd.args(&refs)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                ok = false;
                summary = format!("7z: {e}");
                break;
            }
        };
        let mut out_pipe = child.stdout.take();
        let mut err_pipe = child.stderr.take();
        let out_reader = std::thread::spawn(move || {
            use std::io::Read;
            let mut text = String::new();
            if let Some(o) = out_pipe.as_mut() {
                let mut tail = String::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = match o.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    let chunk = String::from_utf8_lossy(&buf[..n]).into_owned();
                    text.push_str(&chunk);
                    let window = format!("{tail}{chunk}");
                    if let Ok(mut p) = PROGRESS.lock() {
                        scan_progress(&window, &mut p);
                    }
                    let wb = window.as_bytes();
                    tail =
                        String::from_utf8_lossy(&wb[wb.len().saturating_sub(256)..]).into_owned();
                }
            }
            text
        });
        let err_reader = std::thread::spawn(move || {
            use std::io::Read;
            let mut s = String::new();
            if let Some(e) = err_pipe.as_mut() {
                let _ = e.read_to_string(&mut s);
            }
            s
        });
        let status = loop {
            if PROGRESS.lock().map(|p| p.cancel).unwrap_or(false) {
                let _ = child.kill();
            }
            match child.try_wait() {
                Ok(Some(st)) => break st,
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(80)),
                Err(e) => {
                    ok = false;
                    summary = format!("7z: {e}");
                    break 'jobs;
                }
            }
        };
        let mut text = out_reader.join().unwrap_or_default();
        text.push_str(&err_reader.join().unwrap_or_default());
        let cancelled = PROGRESS.lock().map(|p| p.cancel).unwrap_or(false);
        if cancelled {
            ok = false;
            summary = "Cancelled".to_string();
            break 'jobs;
        }
        if status.success() {
            summary = text
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("Everything is Ok")
                .to_string();
        } else {
            ok = false;
            let tail: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
            let start = tail.len().saturating_sub(6);
            summary = tail[start..].join("\n");
            break 'jobs;
        }
    }
    {
        let mut p = PROGRESS.lock().unwrap_or_else(|e| e.into_inner());
        p.active = false;
        p.cancel = false;
    }
    (ok, summary)
}

#[cfg(test)]
mod progress_tests {
    use super::*;

    #[test]
    fn bsp1_percent_and_name() {
        let mut p = JobProgress::default();
        let w = "Add new data to archive: 2 files, 5120000 bytes (5000 KiB)\n\n  0%\x08\x08\x08\x08    \x08\x08\x08\x08 69% 1 + b.bin\x08\x08";
        scan_progress(w, &mut p);
        assert_eq!(p.total, 5_120_000);
        assert_eq!(p.pct, 69);
        assert_eq!(p.current, "b.bin");
    }

    #[test]
    fn bsp1_window_overlap() {
        // Совпадение на границе кусков: окно = хвост + кусок.
        let mut p = JobProgress {
            total: 1,
            ..JobProgress::default()
        };
        scan_progress(" 15% + a.bin\x08", &mut p);
        scan_progress("\x08 21% + b.bin\x08", &mut p);
        assert_eq!(p.pct, 21);
        assert_eq!(p.current, "b.bin");
    }

    #[test]
    fn total_not_from_archive_size() {
        let mut p = JobProgress::default();
        scan_progress("  0M Scan 1 file, 62914560 bytes (60 MiB)", &mut p);
        assert_eq!(p.total, 62_914_560);
        let mut p2 = JobProgress::default();
        scan_progress("Archive size: 62918577 bytes (61 MiB)", &mut p2);
        assert_eq!(p2.total, 0);
        assert_eq!(p2.pct, 0);
    }
}
