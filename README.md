# Stroka

**Lightweight desktop Russian phonetic transliteration pad built with Tauri v2, TypeScript, and Rust.**

Type Russian naturally on any Latin keyboard using `translit.ru` ("Osnovnoj") phonetic rules, switch between Russian and Latin live without changing your OS input layout, and copy back into any app in seconds.

![Stroka desktop window](./stroka.png)

---

## Why Stroka

Switching OS keyboard layouts back and forth breaks flow, especially when writing mixed Cyrillic and Latin text, URLs, or quick replies across chats and terminals. Stroka stays quietly in the system tray behind a global `Ctrl+Alt+T` hotkey: summon it anywhere, type phonetically, press `Ctrl+Enter` to copy and tuck the window away, or pin it above other windows with Always on Top.

## Features

- **Exact `translit.ru` ("Osnovnoj") Engine:** Incremental O(N) live transliteration preserves caret position and handles digraphs/trigraphs (`zh`, `ch`, `sh`, `shh`, `tvz`, `mjz`), umlauts (`ö`, `ä`, `ü`), soft/hard signs, and batch `To Russian` / `To Latin` conversion.
- **Combo Disambiguation with `+`:** Insert `+` between adjacent letters to prevent unintended merges (`s+h` -> `сх`, `j+o` -> `йо`, `z+h` -> `зх`).
- **Segmented Russian / Latin Switch (`F2`):** Pause transliteration anytime for raw Latin URLs or code snippets without losing spellcheck clarity or context.
- **Interactive Guide & On-Screen Keyboard:** Clickable phonetic guide chips and a full Russian virtual keyboard insert at the current cursor position without stealing editor focus.
- **Full Undo / Redo & Clear Recovery:** Bounded 100-step undo history works cleanly across live transliteration rewrites, pastes, batch transforms, and accidental `Clear` clicks.
- **Multi-Language UI (`EN` / `HU` / `RU`):** Instant in-place interface translation preserving your draft, complete with CLDR plural rules (including 3-form Russian counters), native tray menu localization, and crisp inline SVG flags.
- **Dark / Light Theme + Hot-Reloaded User CSS:** Built-in monochrome Dark and Light themes plus automatic loading of `$XDG_CONFIG_HOME/stroka/theme.css` on startup and window focus (including Noctalia template support in [`noctalia/`](./noctalia/stroka/README.md)), sanitized against external `@import` and `url()` directives with a 128 KiB cap.
- **Native Desktop Polish:** Single-instance focus activation, frame-throttled borderless drag avoiding Win32 Aero Shake, multi-monitor offscreen bounds recovery, and rotating structured disk logs (`stroka.log`, 1 MiB x 3 backups).

## Transliteration Reference

Stroka implements the standard `translit.ru` phonetic mapping:

| Latin input | Cyrillic | Notes |
| --- | --- | --- |
| `jo`, `yo`, `ö` | `ё` | Same rule applies to uppercase (`Jo`, `Yo`, `Ö`) |
| `zh` | `ж` | Split with `+`: `z+h` -> `зх` |
| `h`, `x` | `х` | Exact Cyrillic `ha` |
| `c` | `ц` | Soft/hard split respected |
| `ch` | `ч` | Split with `+`: `c+h` -> `цх` |
| `sh` | `ш` | Split with `+`: `s+h` -> `сх` |
| `shh`, `w` | `щ` | Split `sh+h` -> `шх`, `sx+h` -> `схх` |
| `#`, `tvz` | `ъ` | Double `##` produces uppercase `Ъ` |
| `y` | `ы` | Vowel yery |
| `'`, `mjz` | `ь` | Double `''` produces uppercase `Ь` |
| `je`, `ä` | `э` | Regular `e` produces `е` |
| `ju`, `yu`, `ü` | `ю` | Same for uppercase |
| `ja`, `ya`, `q` | `я` | Same for uppercase |

## Keyboard Shortcuts

Click the `Ctrl+Alt+T` badge in the titlebar or press `F1` inside Stroka to view the built-in shortcuts modal.

| Shortcut | Action |
| --- | --- |
| `Ctrl+Alt+T` | Global toggle: show/focus Stroka or hide to tray from anywhere |
| `F2` | Switch live input between Russian transliteration and Latin |
| `Ctrl+Enter` | Copy buffer to clipboard and hide Stroka (hides without clearing OS clipboard if empty) |
| `Esc` | Close open menus/dialogs, or hide Stroka while keeping your draft |
| `F1` | Open or close the Shortcuts modal |

Standard editor keys (`Ctrl+Z`, `Ctrl+Y` / `Ctrl+Shift+Z`, `Ctrl+C`, `Ctrl+A`) work natively as expected.

## Architecture

Stroka keeps zero external frontend runtime UI/i18n frameworks, separating shell orchestration from state machines and platform syscalls:

```text
src/
  main.ts              App shell, titlebar, panels, preferences, and hotkey routing
  editorController.ts  Closed editor state machine, IME guards, clipboard export, stats
  editorHistory.ts     Bounded word/transform Undo/Redo stack
  translit.ts          O(N) translit.ru ("Osnovnoj") engine and incremental diffing
  i18n/                Zero-dependency CLDR plural engine + en/hu/ru locales
  languageMenu.ts      Keyboard-navigable locale popover with inline SVG flags
  shortcutsModal.ts    Minimal 4-row keyboard shortcuts dialog + global hotkey warning
  keyboard.ts          Focus-preserving Russian on-screen keyboard
  theme.ts             External user theme watcher and CSS sanitizer
  platform.ts          Typed Tauri IPC / Web fallback boundary
  windowDrag.ts        RAF-throttled frameless window drag controller
  logger.ts            Structured frontend logging and global error forwarding
src-tauri/src/
  lib.rs               App setup, system tray menu localization, single-instance & shortcuts
  window_ops.rs        Always-on-top enforcement, monitor bounds recovery, drag state
  theme.rs             Multi-path user theme discovery with size guard
  logger.rs            UTC timestamped rotating disk logger
```

## Development

### Prerequisites

- **Node.js** (20+) and `npm`
- **Rust** stable toolchain (`cargo`, `rustfmt`, `clippy`)
- **Tauri v2 system dependencies** (WebView2 on Windows; WebKitGTK + `libayatana-appindicator` on Linux)

### Setup & Run

```bash
# Install frontend and E2E dependencies
npm install

# Run Stroka desktop app in dev mode with hot-reload
npm run tauri dev
```

### Verification Suite

Stroka enforces strict static checks, unit tests (Vitest + Cargo), and real Chromium Playwright E2E scenarios (`tests/e2e/scenarios.e2e.mjs` covering 35 end-to-end flows):

```bash
# Typecheck + ESLint + Stylelint + Knip + Vitest + rustfmt + clippy (-D warnings)
npm run check

# Rust unit and integration tests
cargo test --manifest-path src-tauri/Cargo.toml

# Production bundle + 35 browser E2E scenarios
npm run build
npm run test:e2e
```

### Packaging

```bash
# Build native installer / binary for current host OS
npm run tauri build

# Cross-build Linux package from Windows WSL (Ubuntu)
npm run build:linux
```

## Custom User Themes

Drop a CSS file overriding Stroka's `:root` design tokens (defined in [`src/styles/tokens.css`](./src/styles/tokens.css)) into:

- `$XDG_CONFIG_HOME/stroka/theme.css`
- `~/.config/stroka/theme.css`
- Or your OS-specific Tauri `app_config_dir()/theme.css`

Stroka reloads the file automatically whenever the window opens or gains focus. For desktop environment automation on Linux/Hyprland, ready-to-use templates live in [`noctalia/stroka/`](./noctalia/stroka/README.md).

## License & Contributing

Stroka is open source software licensed under the [MIT License](./LICENSE) at [stargate91/Stroka-translit](https://github.com/stargate91/Stroka-translit). See [CHANGELOG.md](./CHANGELOG.md) for release history. Bug reports, feature discussions, translations, and pull requests are welcome.

