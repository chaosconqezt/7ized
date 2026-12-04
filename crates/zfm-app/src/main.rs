//! zfm — реплика 7-Zip File Manager (7zFM) на Rust + iced 0.14, CPU-рендер.
//! Старт: `cargo run -p zfm-app --release` (tiny-skia, без wgpu; см. NOTES.md).

fn main() -> iced::Result {
    zfm_app::run()
}
