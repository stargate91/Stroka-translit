import { logInfo, logWarn } from './logger';
import { onThemeChange, readUserTheme } from './platform';

const STYLE_ELEMENT_ID = 'stroka-user-theme';

/**
 * Remove external `@import` directives and `url(...)` references from user-supplied theme CSS.
 */
export function sanitizeUserThemeCss(rawCss: string): string {
  return rawCss
    .replace(/@import\b[^;]*;?/gi, '')
    .replace(/url\s*\([^)]*\)/gi, 'none')
    .trim();
}

/**
 * Load `$XDG_CONFIG_HOME/stroka/theme.css` into the document and refresh automatically on focus/show.
 */
export function initThemeSync(): void {
  const styleEl = document.createElement('style');
  styleEl.id = STYLE_ELEMENT_ID;
  document.head.appendChild(styleEl);

  let lastAppliedCss: string | null = null;

  const refresh = async (): Promise<void> => {
    const raw = await readUserTheme();
    const nextCss = raw === null ? '' : sanitizeUserThemeCss(raw);
    if (nextCss === lastAppliedCss) {
      return;
    }
    const hadAppliedCss = Boolean(lastAppliedCss);
    lastAppliedCss = nextCss;
    styleEl.textContent = nextCss;
    if (raw !== null && nextCss !== raw.trim()) {
      logWarn('theme', 'Sanitized disallowed @import or url() directives from user theme override');
    }
    if (nextCss) {
      logInfo('theme', 'Applied external Stroka user theme override');
    } else if (raw === null && hadAppliedCss) {
      logInfo('theme', 'Removed external user theme override; reverted to built-in theme');
    } else if (raw !== null) {
      logInfo('theme', 'Cleared empty user theme override');
    }
  };

  void refresh();
  onThemeChange(() => {
    void refresh();
  });
}

