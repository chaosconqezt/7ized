#!/bin/sh
# Сборка/тесты zfm. Тулчейн и target живут в ~/.cache/* (вне снапшота
# workspace — бюджет сохранения). Если ~/.cache пуст (новая сессия):
# см. NOTES.md «Сборка/запуск» — установка rustup.
export RUSTUP_HOME="$HOME/.cache/rustup"
export CARGO_HOME="$HOME/.cache/cargo"
export CARGO_TARGET_DIR="$HOME/.cache/zfm-target"
export PATH="$CARGO_HOME/bin:$PATH"
exec cargo "$@"
