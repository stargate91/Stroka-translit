import { t } from './i18n';
import { CLOSE_ICON_SVG } from './titlebarIcons';

export interface ShortcutsModalHandle {
  isOpen(): boolean;
  open(): void;
  close(options?: { restoreFocus?: boolean }): void;
  toggle(): void;
  sync(hotkeyActive: boolean): void;
}

const SHORTCUT_ITEMS = [
  { keys: 'Ctrl+Alt+T', labelKey: 'shortcuts.globalToggle' },
  { keys: 'F2', labelKey: 'shortcuts.switchMode' },
  { keys: 'Ctrl+Enter', labelKey: 'shortcuts.copyHide' },
  { keys: 'Esc', labelKey: 'shortcuts.hideWindow' },
] as const;

/**
 * Mount a compact, 4-row keyboard shortcuts modal triggered from `#hotkey-badge` or `F1`.
 */
export function initShortcutsModal(
  host: HTMLElement,
  trigger: HTMLElement,
  onAfterClose: () => void,
): ShortcutsModalHandle {
  const backdrop = document.createElement('div');
  backdrop.id = 'shortcuts-modal';
  backdrop.className = 'modal-backdrop is-hidden';
  backdrop.setAttribute('role', 'dialog');
  backdrop.setAttribute('aria-modal', 'true');
  backdrop.setAttribute('aria-labelledby', 'shortcuts-title');

  backdrop.innerHTML = `
    <div class="modal-card">
      <div class="modal-header">
        <h2 id="shortcuts-title" class="modal-title"></h2>
        <button id="btn-shortcuts-close" class="ui-btn ui-btn-ghost ui-btn-win" type="button">${CLOSE_ICON_SVG}</button>
      </div>
      <div id="shortcuts-warn" class="modal-warn is-hidden" role="status"></div>
      <ul id="shortcuts-list" class="shortcuts-list"></ul>
    </div>
  `;
  host.appendChild(backdrop);

  const titleEl = backdrop.querySelector<HTMLHeadingElement>('#shortcuts-title');
  const closeBtn = backdrop.querySelector<HTMLButtonElement>('#btn-shortcuts-close');
  const warnEl = backdrop.querySelector<HTMLDivElement>('#shortcuts-warn');
  const listEl = backdrop.querySelector<HTMLUListElement>('#shortcuts-list');

  let openState = false;
  let lastHotkeyActive = true;

  function renderContent(): void {
    if (titleEl) {
      titleEl.textContent = t('shortcuts.title');
    }
    if (closeBtn) {
      closeBtn.setAttribute('aria-label', t('shortcuts.closeAria'));
    }
    if (warnEl) {
      warnEl.textContent = lastHotkeyActive ? '' : t('app.hotkeyUnavailable');
      warnEl.classList.toggle('is-hidden', lastHotkeyActive);
    }
    if (listEl) {
      listEl.innerHTML = SHORTCUT_ITEMS.map(
        (item) => `
          <li class="shortcut-row">
            <span class="shortcut-desc">${t(item.labelKey)}</span>
            <kbd class="ui-kbd">${item.keys}</kbd>
          </li>
        `,
      ).join('');
    }
  }

  function setOpen(next: boolean, restoreFocus = false): void {
    openState = next;
    backdrop.classList.toggle('is-hidden', !next);
    trigger.setAttribute('aria-expanded', String(next));
    if (next) {
      closeBtn?.focus();
    } else if (restoreFocus) {
      onAfterClose();
    }
  }

  closeBtn?.addEventListener('click', () => {
    setOpen(false, true);
  });

  backdrop.addEventListener('pointerdown', (e) => {
    if (e.target === backdrop) {
      setOpen(false, true);
    }
  });

  renderContent();

  return {
    isOpen(): boolean {
      return openState;
    },
    open(): void {
      setOpen(true);
    },
    close(options?: { restoreFocus?: boolean }): void {
      setOpen(false, options?.restoreFocus ?? false);
    },
    toggle(): void {
      setOpen(!openState, openState);
    },
    sync(hotkeyActive: boolean): void {
      lastHotkeyActive = hotkeyActive;
      renderContent();
    },
  };
}

