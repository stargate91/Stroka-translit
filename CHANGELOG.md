# Changelog

All notable changes to Stroka are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-06

### Added

- **Transliteration Engine:** Incremental O(N) phonetic transliteration matching `translit.ru` ("Osnovnoj") rules, supporting digraphs/trigraphs (`zh`, `ch`, `sh`, `shh`, `tvz`, `mjz`), umlauts (`ö`, `ä`, `ü`), `+` disambiguation (`s+h`, `j+o`), and batch `To Russian` / `To Latin` conversion.
- **Segmented Typing Mode (`F2`):** Monochrome `[ Russian | Latin ]` toggle switching live transliteration off for raw URLs or Latin text while updating textarea spellcheck context.
- **Interactive Guide & On-Screen Keyboard:** Clickable phonetic guide chips and a focus-preserving Russian virtual keyboard inserting directly at the current selection or caret.
- **Undo / Redo & Clear Recovery:** Bounded 100-entry `Ctrl+Z` / `Ctrl+Y` (`Ctrl+Shift+Z`) history stack covering live rewrites, pastes, batch transforms, and 1-click recovery after `Clear`.
- **Multi-Language Support (`EN` / `HU` / `RU`):** Zero-dependency typed JSON i18n engine with CLDR plural rules (`Intl.PluralRules`), localized number formatting (`Intl.NumberFormat`), keyboard-navigable dropdown with inline SVG flags, and synchronized native system tray menu labels.
- **Theming:** Built-in monochrome Dark and Light themes plus automatic hot-reloading of `$XDG_CONFIG_HOME/stroka/theme.css` (and Noctalia template compatibility) with `@import`/`url()` sanitization and a 128 KiB size cap.
- **Shortcuts Modal & Global Hotkey Diagnostics:** Minimalist 4-row keyboard shortcuts modal triggered via the clickable `Ctrl+Alt+T` badge or `F1`, with automatic warning indicators if the global hotkey fails to register.
- **Native Desktop Integration:** Single-instance window focusing, frame-throttled borderless window drag avoiding Win32 Aero Shake, titlebar maximize/restore/minimize/pin controls with monochrome inline SVG icons, multi-monitor offscreen bounds recovery, rotating disk logs (`stroka.log`, 1 MiB x 3 backups), and global frontend error forwarding.
- **Verification & Cross-Platform Builds:** Static checks (`tsc`, `eslint`, `stylelint`, `knip`, `rustfmt`, `clippy`), Vitest unit tests, Rust unit/integration tests, 35 Chromium Playwright E2E scenarios, and WSL Linux packaging script (`.deb` and `.AppImage`) alongside Windows NSIS installer builds.
- **Documentation & Licensing:** English `README.md` with desktop screenshot (`stroka.png`) and `MIT` `LICENSE`.

[Unreleased]: https://github.com/stargate91/Stroka-translit/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/stargate91/Stroka-translit/releases/tag/v0.1.0

