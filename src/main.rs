//! Pure-Rust desktop entrypoint for Stroka · Строка powered by `iced` + `tiny-skia`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> iced::Result {
    stroka::app::run()
}
