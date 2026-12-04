//! Хеши (File→CRC, IDM_CRC32..IDM_HASH_ALL): CRC32/CRC64 — вручную
//! (полиномы 7-Zip: 0xEDB88320 / ECMA-182 0x42F0E1EBA9EA3693), остальные
//! — крейты. Вывод — как AddHashResString/ShowHashResults (Hex, uppercase?).
//! 7-Zip печатает digest hex-строкой в НИЖНЕМ регистре (WriteToString).

use std::io::{self, Read};
use std::path::Path;

use md5::Digest;

pub const ALL_METHODS: [&str; 10] = [
    "CRC32", "CRC64", "XXH64", "MD5", "SHA1", "SHA256", "SHA384", "SHA512", "SHA3-256", "BLAKE2sp",
];

/// Имя метода по пункту меню («*» = все).
pub fn methods_for(name: &str) -> Vec<&'static str> {
    if name == "*" {
        return ALL_METHODS.to_vec();
    }
    ALL_METHODS
        .iter()
        .copied()
        .filter(|m| m.eq_ignore_ascii_case(name))
        .collect()
}

// ─────────────── CRC32 (zlib, отражённый) ───────────────

fn crc32_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

// ─────────────── CRC64 (ECMA-182, отражённый; как7-Zip) ───────────────

fn crc64_table() -> [u64; 256] {
    let mut t = [0u64; 256];
    let mut i = 0;
    while i < 256 {
        // Отражённый полином ECMA-182 (как CRC-64/XZ = «CRC64» 7-Zip).
        let mut c = i as u64;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xC96C_5795_D787_0F42 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

/// Потоковый хешер файла (чанками — без загрузки файла целиком).
pub struct FileHasher {
    method: &'static str,
    crc32: u32,
    crc64: u64,
    xxh: Option<xxhash_rust::xxh64::Xxh64>,
    md5: Option<md5::Md5>,
    sha1: Option<sha1::Sha1>,
    sha256: Option<sha2::Sha256>,
    sha384: Option<sha2::Sha384>,
    sha512: Option<sha2::Sha512>,
    sha3: Option<sha3::Sha3_256>,
    blake2sp: Option<blake2s_simd::blake2sp::State>,
    t32: Option<Box<[u32; 256]>>,
    t64: Option<Box<[u64; 256]>>,
}

impl FileHasher {
    pub fn new(method: &'static str) -> Self {
        Self {
            method,
            crc32: 0xFFFF_FFFF,
            crc64: 0xFFFF_FFFF_FFFF_FFFF,
            xxh: (method == "XXH64").then(|| xxhash_rust::xxh64::Xxh64::new(0)),
            md5: (method == "MD5").then(md5::Md5::new),
            sha1: (method == "SHA1").then(sha1::Sha1::new),
            sha256: (method == "SHA256").then(sha2::Sha256::new),
            sha384: (method == "SHA384").then(sha2::Sha384::new),
            sha512: (method == "SHA512").then(sha2::Sha512::new),
            sha3: (method == "SHA3-256").then(sha3::Sha3_256::new),
            blake2sp: (method == "BLAKE2sp")
                .then(|| blake2s_simd::blake2sp::Params::new().to_state()),
            t32: (method == "CRC32").then(|| Box::new(crc32_table())),
            t64: (method == "CRC64").then(|| Box::new(crc64_table())),
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        match self.method {
            "CRC32" => {
                let t = self.t32.as_ref().unwrap();
                let mut c = self.crc32;
                for &b in data {
                    c = t[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8);
                }
                self.crc32 = c;
            }
            "CRC64" => {
                let t = self.t64.as_ref().unwrap();
                let mut c = self.crc64;
                for &b in data {
                    c = t[((c ^ u64::from(b)) & 0xFF) as usize] ^ (c >> 8);
                }
                self.crc64 = c;
            }
            "XXH64" => {
                self.xxh.as_mut().unwrap().update(data);
            }
            "MD5" => {
                self.md5.as_mut().unwrap().update(data);
            }
            "SHA1" => {
                self.sha1.as_mut().unwrap().update(data);
            }
            "SHA256" => {
                self.sha256.as_mut().unwrap().update(data);
            }
            "SHA384" => {
                self.sha384.as_mut().unwrap().update(data);
            }
            "SHA512" => {
                self.sha512.as_mut().unwrap().update(data);
            }
            "SHA3-256" => {
                self.sha3.as_mut().unwrap().update(data);
            }
            "BLAKE2sp" => {
                self.blake2sp.as_mut().unwrap().update(data);
            }
            _ => {}
        }
        data = &[];
        let _ = data;
    }

    pub fn finish(self) -> String {
        match self.method {
            "CRC32" => format!("{:08x}", self.crc32 ^ 0xFFFF_FFFF),
            "CRC64" => format!("{:016x}", self.crc64 ^ 0xFFFF_FFFF_FFFF_FFFF),
            "XXH64" => format!("{:016x}", self.xxh.unwrap().digest()),
            "MD5" => fmt_hex(&self.md5.unwrap().finalize()),
            "SHA1" => fmt_hex(&self.sha1.unwrap().finalize()),
            "SHA256" => fmt_hex(&self.sha256.unwrap().finalize()),
            "SHA384" => fmt_hex(&self.sha384.unwrap().finalize()),
            "SHA512" => fmt_hex(&self.sha512.unwrap().finalize()),
            "SHA3-256" => fmt_hex(&self.sha3.unwrap().finalize()),
            "BLAKE2sp" => hex::encode_lower(self.blake2sp.unwrap().finalize().as_bytes()),
            _ => String::new(),
        }
    }
}

fn fmt_hex(bytes: &[u8]) -> String {
    hex::encode_lower(bytes)
}

/// Мини-hex без лишнего крейта.
mod hex {
    pub fn encode_lower(bytes: &[u8]) -> String {
        let mut s = String::with_capacity(bytes.len() * 2);
        for b in bytes {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }
}

/// Хеш одного файла (стриминг, 64 KiB чанки).
pub fn hash_file(method: &'static str, path: &Path) -> io::Result<String> {
    let mut h = FileHasher::new(method);
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finish())
}

/// Все файлы + подкаталоги (EnterToDirs=!flat) — как CFileEnumerator.
pub fn collect_files(
    root: &Path,
    base: &Path,
    out: &mut Vec<std::path::PathBuf>,
) -> io::Result<()> {
    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        let _ = base;
        if path.is_dir() {
            collect_files(&path, base, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}
