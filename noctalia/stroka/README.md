# Stroka

Dynamic Noctalia theme template for **Stroka** (desktop Cyrillic transliteration utility).

## What is themed

Overrides all Stroka `:root` CSS design tokens in both **dark** and **light** Noctalia palettes:

- Window shell, surfaces, hover states, and subtle/strong borders (`--bg-app`, `--bg-surface`, `--bg-surface-2`, `--bg-hover`, `--border-*`)
- Primary accent buttons, active toggles, and editor focus ring (`--bg-accent*`, `--color-on-accent`, `--ring-focus`)
- Text hierarchy, semantic states, and floating tooltips (`--text-*`, `--bg-tooltip`, `--bg-danger-soft`, `--bg-success-soft`)

## Output & reload behavior

- **Generated file:** `$XDG_CONFIG_HOME/stroka/theme.css`
- **Setup:** No hooks or manual config edits required. Stroka reads `$XDG_CONFIG_HOME/stroka/theme.css` on startup and automatically hot-reloads it within 1 second whenever the file changes.
- **Tested against:** Stroka `0.2.0`

