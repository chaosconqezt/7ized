//! zfm-core — модель данных, ФС, хеши, матрица сжатия и дерево меню.
//! Без UI: слой ниже `zfm-ui` и `zfm-app` (см. NOTES.md).
#![allow(dead_code)]
pub mod compress;
pub mod fs;
pub mod hash;
pub mod menu;
pub mod model;
pub mod strings;
