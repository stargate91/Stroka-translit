import { type LocaleCode, SUPPORTED_LOCALES, t } from './i18n';

const FLAG_SVGS: Record<LocaleCode, string> = {
  en: `<svg viewBox="0 0 18 12" aria-hidden="true"><rect width="18" height="12" fill="#012169"/><path d="M0 0L18 12M18 0L0 12" stroke="#FFF" stroke-width="2.2"/><path d="M0 0L18 12M18 0L0 12" stroke="#C8102E" stroke-width="1.1"/><path d="M9 0V12M0 6H18" stroke="#FFF" stroke-width="3.4"/><path d="M9 0V12M0 6H18" stroke="#C8102E" stroke-width="2"/></svg>`,
  hu: `<svg viewBox="0 0 18 12" aria-hidden="true"><rect width="18" height="4" y="0" fill="#CE2939"/><rect width="18" height="4" y="4" fill="#FFF"/><rect width="18" height="4" y="8" fill="#477050"/></svg>`,
  ru: `<svg viewBox="0 0 18 12" aria-hidden="true"><rect width="18" height="4" y="0" fill="#FFF"/><rect width="18" height="4" y="4" fill="#0039A6"/><rect width="18" height="4" y="8" fill="#D52B1E"/></svg>`,
};

export interface LanguageMenuHandle {
  isOpen(): boolean;
  close(): void;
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
    trigger.dataset['tooltip'] = t('window.languageTitle');
    trigger.setAttribute('aria-label', t('window.languageAria'));
    trigger.setAttribute('aria-expanded', String(open));
  }

  function setOpen(next: boolean): void {
    open = next;
    menu.classList.toggle('is-hidden', !open);
    trigger.setAttribute('aria-expanded', String(open));
    trigger.classList.toggle('is-active', open);
  }

  trigger.addEventListener('click', () => {
    setOpen(!open);
  });

  menu.addEventListener('click', (e) => {
    const btn = e.target instanceof Element ? e.target.closest<HTMLButtonElement>('[data-locale]') : null;
    const raw = btn?.dataset['locale'];
    if (!raw) {
      return;
    }
    const chosen = SUPPORTED_LOCALES.find((o) => o.code === raw)?.code;
    setOpen(false);
    if (chosen && chosen !== currentLocale) {
      onSelect(chosen);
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
    close(): void {
      setOpen(false);
    },
    syncLocale(locale: LocaleCode): void {
      currentLocale = locale;
      renderTrigger();
      renderMenu();
    },
  };
}

