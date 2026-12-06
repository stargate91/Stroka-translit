import { type LocaleCode, SUPPORTED_LOCALES, t } from './i18n';

const FLAG_SVGS: Record<LocaleCode, string> = {
  en: `<svg viewBox="0 0 18 12" aria-hidden="true"><rect width="18" height="12" fill="#012169"/><path d="M0 0L18 12M18 0L0 12" stroke="#FFF" stroke-width="2.2"/><path d="M0 0L18 12M18 0L0 12" stroke="#C8102E" stroke-width="1.1"/><path d="M9 0V12M0 6H18" stroke="#FFF" stroke-width="3.4"/><path d="M9 0V12M0 6H18" stroke="#C8102E" stroke-width="2"/></svg>`,
  hu: `<svg viewBox="0 0 18 12" aria-hidden="true"><rect width="18" height="4" y="0" fill="#CE2939"/><rect width="18" height="4" y="4" fill="#FFF"/><rect width="18" height="4" y="8" fill="#477050"/></svg>`,
  ru: `<svg viewBox="0 0 18 12" aria-hidden="true"><rect width="18" height="4" y="0" fill="#FFF"/><rect width="18" height="4" y="4" fill="#0039A6"/><rect width="18" height="4" y="8" fill="#D52B1E"/></svg>`,
};

export interface LanguageMenuHandle {
  isOpen(): boolean;
  close(options?: { restoreFocus?: boolean }): void;
  syncLocale(locale: LocaleCode): void;
}

/**
 * Bind a minimalist monochrome language popover with crisp inline SVG flags on `#btn-lang`.
 */
export function initLanguageMenu(
  wrap: HTMLElement,
  trigger: HTMLButtonElement,
  menu: HTMLElement,
  initialLocale: LocaleCode,
  onSelect: (locale: LocaleCode) => void,
): LanguageMenuHandle {
  let open = false;
  let currentLocale = initialLocale;

  function renderMenu(): void {
    menu.innerHTML = SUPPORTED_LOCALES.map(
      (opt) => `
        <button
          class="lang-option${opt.code === currentLocale ? ' is-active' : ''}"
          type="button"
          role="menuitemradio"
          aria-checked="${String(opt.code === currentLocale)}"
          tabindex="-1"
          data-locale="${opt.code}"
        >
          <span class="lang-flag">${FLAG_SVGS[opt.code]}</span>
          <span class="lang-name">${opt.nativeName}</span>
          <span class="lang-check" aria-hidden="true">${opt.code === currentLocale ? '✓' : ''}</span>
        </button>
      `,
    ).join('');
  }

  function renderTrigger(): void {
    const active = SUPPORTED_LOCALES.find((o) => o.code === currentLocale) ?? SUPPORTED_LOCALES[0];
    if (!active) {
      return;
    }
    trigger.innerHTML = `<span class="lang-flag">${FLAG_SVGS[active.code]}</span><span>${active.shortLabel}</span>`;
    trigger.setAttribute('aria-label', t('window.languageAria'));
    trigger.setAttribute('aria-expanded', String(open));
  }

  function setOpen(next: boolean): void {
    open = next;
    menu.classList.toggle('is-hidden', !open);
    trigger.setAttribute('aria-expanded', String(open));
    trigger.classList.toggle('is-active', open);
  }

  function getMenuItems(): HTMLButtonElement[] {
    return Array.from(menu.querySelectorAll<HTMLButtonElement>('.lang-option'));
  }

  function focusMenuItem(targetIndex?: number): void {
    const items = getMenuItems();
    if (items.length === 0) {
      return;
    }
    const idx =
      targetIndex ?? Math.max(0, items.findIndex((item) => item.classList.contains('is-active')));
    items[idx]?.focus();
  }

  trigger.addEventListener('click', () => {
    setOpen(!open);
  });

  trigger.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!open) {
        setOpen(true);
      }
      const items = getMenuItems();
      focusMenuItem(e.key === 'ArrowUp' ? items.length - 1 : undefined);
    }
  });

  menu.addEventListener('click', (e) => {
    const btn = e.target instanceof Element ? e.target.closest<HTMLButtonElement>('[data-locale]') : null;
    const raw = btn?.dataset['locale'];
    if (!raw) {
      return;
    }
    const chosen = SUPPORTED_LOCALES.find((o) => o.code === raw)?.code;
    setOpen(false);
    if (e.detail === 0) {
      trigger.focus();
    }
    if (chosen && chosen !== currentLocale) {
      onSelect(chosen);
    }
  });

  menu.addEventListener('keydown', (e) => {
    const items = getMenuItems();
    if (items.length === 0) {
      return;
    }
    const activeIdx = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      focusMenuItem((activeIdx + 1) % items.length);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      focusMenuItem((activeIdx - 1 + items.length) % items.length);
    } else if (e.key === 'Home') {
      e.preventDefault();
      focusMenuItem(0);
    } else if (e.key === 'End') {
      e.preventDefault();
      focusMenuItem(items.length - 1);
    } else if (e.key === 'Tab') {
      setOpen(false);
    }
  });

  document.addEventListener('pointerdown', (e) => {
    if (open && e.target instanceof Node && !wrap.contains(e.target)) {
      setOpen(false);
    }
  });

  window.addEventListener('blur', () => {
    setOpen(false);
  });

  renderTrigger();
  renderMenu();

  return {
    isOpen(): boolean {
      return open;
    },
    close(options?: { restoreFocus?: boolean }): void {
      setOpen(false);
      if (options?.restoreFocus) {
        trigger.focus();
      }
    },
    syncLocale(locale: LocaleCode): void {
      currentLocale = locale;
      renderTrigger();
      renderMenu();
    },
  };
}

