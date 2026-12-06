import './styles/fonts.css';
import './style.css';

import strokaLogoSvg from './assets/stroka-logo.svg?raw';
import { formatStats, setLocale, t } from './i18n';
import { createVirtualKeyboard } from './keyboard';
import { initLanguageMenu } from './languageMenu';
import { installGlobalErrorHandlers, logError, logInfo } from './logger';
import {
  copyTextToClipboard,
  hideMainWindow,
  isMainWindowMaximized,
  minimizeMainWindow,
  onWindowFocusRequest,
  setAlwaysOnTop,
  toggleMaximizeMainWindow,
} from './platform';
import { loadPrefs, savePrefs } from './prefs';
import { initThemeSync } from './theme';
import { initTooltips } from './tooltip';
import {
  applyLiveTranslit,
  cyrillicToLatin,
  latinToCyrillic,
  MAPPING_HINTS,
} from './translit';
import { bindTitlebarDrag } from './windowDrag';

function requireEl<T extends Element>(
  selector: string,
  ctor: abstract new (...args: never[]) => T,
): T {
  const el = document.querySelector(selector);
  if (!(el instanceof ctor)) {
    throw new Error(`Missing or invalid DOM element: ${selector}`);
  }
  return el;
}

installGlobalErrorHandlers();
initThemeSync();

const prefs = loadPrefs();
setLocale(prefs.locale);
document.documentElement.lang = prefs.locale;
let prevValue = '';
let currentMaximized = false;

const app = requireEl('#app', HTMLDivElement);
document.title = t('app.documentTitle');

app.innerHTML = `
  <div class="app-shell">
    <header id="titlebar" class="ui-titlebar">
      <div class="ui-titlebar-drag">
        <span class="brand-badge" aria-hidden="true">${strokaLogoSvg}</span>
        <span class="brand-title"><span id="brand-name">${t('app.name')}</span> <span id="brand-sub" class="brand-sub">· ${t('app.subtitle')}</span></span>
        <span id="hotkey-badge" class="ui-kbd" data-tooltip="${t('app.hotkeyTitle')}" data-tooltip-kbd="Ctrl+Alt+T" data-tooltip-side="bottom">${t('app.hotkeyBadge')}</span>
      </div>
      <div class="ui-window-controls">
        <div id="lang-wrap" class="lang-wrap">
          <button id="btn-lang" class="ui-btn ui-btn-ghost ui-btn-win lang-trigger" type="button"></button>
          <div id="lang-menu" class="lang-menu is-hidden" role="menu"></div>
        </div>
        <span class="ui-titlebar-divider" aria-hidden="true"></span>
        <button id="btn-pin" class="ui-btn ui-btn-ghost ui-btn-win" type="button" data-tooltip="${t('window.pinTitle')}" data-tooltip-side="bottom" aria-label="${t('window.pinAria')}">📌</button>
        <button id="btn-min" class="ui-btn ui-btn-ghost ui-btn-win" type="button" data-tooltip="${t('window.minimizeTitle')}" data-tooltip-side="bottom" aria-label="${t('window.minimizeAria')}">─</button>
        <button id="btn-max" class="ui-btn ui-btn-ghost ui-btn-win" type="button" data-tooltip="${t('window.maximizeTitle')}" data-tooltip-side="bottom" aria-label="${t('window.maximizeAria')}">□</button>
        <button id="btn-close" class="ui-btn ui-btn-ghost ui-btn-win ui-btn-win-close" type="button" data-tooltip="${t('window.closeTitle')}" data-tooltip-kbd="Esc" data-tooltip-side="bottom" aria-label="${t('window.closeAria')}">✕</button>
      </div>
    </header>

    <div class="app-body">
      <div class="toolbar">
        <div class="ui-inline">
          <button id="btn-live" class="ui-btn" type="button" data-tooltip="${t('toolbar.liveTitle')}" data-tooltip-kbd="F2">${t('toolbar.liveOn')}</button>
        </div>
        <div class="ui-inline">
          <button id="btn-hints" class="ui-btn" type="button" data-tooltip="${t('toolbar.mapTitle')}">${t('toolbar.mapLabel')}</button>
          <button id="btn-vk" class="ui-btn" type="button" data-tooltip="${t('toolbar.keysTitle')}">${t('toolbar.keysLabel')}</button>
        </div>
      </div>

      <section id="panel-hints" class="ui-panel is-hidden" aria-label="${t('toolbar.mapAria')}">
        <div class="cheatsheet">
          ${MAPPING_HINTS.map(
            (h) => `<span class="ui-chip"><span class="hint-lat">${h.lat}</span><span class="hint-cyr">${h.cyr}</span></span>`,
          ).join('')}
        </div>
      </section>

      <main class="editor-wrap">
        <textarea
          id="editor"
          class="ui-textarea"
          lang="ru"
          spellcheck="true"
          autocomplete="off"
          placeholder="${t('editor.placeholder')}"
        ></textarea>
      </main>

      <section id="panel-vk" class="ui-panel is-hidden" aria-label="${t('toolbar.keysAria')}">
        <div id="vk-container" class="vk-wrap"></div>
      </section>
    </div>

    <footer class="footer-bar">
      <div class="footer-meta">
        <span id="stats">${formatStats(0, 0)}</span>
      </div>
      <div class="ui-inline">
        <button id="btn-to-cyr" class="ui-btn" type="button" data-tooltip="${t('actions.toCyrillicTitle')}">${t('actions.toCyrillic')}</button>
        <button id="btn-to-lat" class="ui-btn" type="button" data-tooltip="${t('actions.toLatinTitle')}">${t('actions.toLatin')}</button>
        <button id="btn-clear" class="ui-btn" type="button" data-tooltip="${t('actions.clearTitle')}">${t('actions.clear')}</button>
        <button id="btn-copy" class="ui-btn" type="button" data-tooltip="${t('actions.copyTitle')}" data-tooltip-kbd="Ctrl+Shift+C">${t('actions.copy')}</button>
        <button id="btn-copy-hide" class="ui-btn ui-btn-primary" type="button" data-tooltip="${t('actions.copyHideTitle')}" data-tooltip-kbd="Ctrl+Enter">${t('actions.copyHide')}</button>
      </div>
    </footer>
  </div>
`;

const brandName = requireEl('#brand-name', HTMLSpanElement);
const brandSub = requireEl('#brand-sub', HTMLSpanElement);
const hotkeyBadge = requireEl('#hotkey-badge', HTMLSpanElement);
const langWrap = requireEl('#lang-wrap', HTMLDivElement);
const btnLang = requireEl('#btn-lang', HTMLButtonElement);
const langMenuEl = requireEl('#lang-menu', HTMLDivElement);
const editor = requireEl('#editor', HTMLTextAreaElement);
const statsEl = requireEl('#stats', HTMLSpanElement);
const btnLive = requireEl('#btn-live', HTMLButtonElement);
const btnHints = requireEl('#btn-hints', HTMLButtonElement);
const btnVk = requireEl('#btn-vk', HTMLButtonElement);
const btnPin = requireEl('#btn-pin', HTMLButtonElement);
const btnMin = requireEl('#btn-min', HTMLButtonElement);
const btnMax = requireEl('#btn-max', HTMLButtonElement);
const btnClose = requireEl('#btn-close', HTMLButtonElement);
const titlebar = requireEl('#titlebar', HTMLElement);
const panelHints = requireEl('#panel-hints', HTMLElement);
const panelVk = requireEl('#panel-vk', HTMLElement);
const vkContainer = requireEl('#vk-container', HTMLDivElement);
const btnToCyr = requireEl('#btn-to-cyr', HTMLButtonElement);
const btnToLat = requireEl('#btn-to-lat', HTMLButtonElement);
const btnClear = requireEl('#btn-clear', HTMLButtonElement);
const btnCopy = requireEl('#btn-copy', HTMLButtonElement);
const btnCopyHide = requireEl('#btn-copy-hide', HTMLButtonElement);
const tooltips = initTooltips();

function countWords(text: string): number {
  let words = 0;
  let inWord = false;
  for (let i = 0; i < text.length; i += 1) {
    const code = text.charCodeAt(i);
    const isWhitespace =
      code === 32 ||
      code === 9 ||
      code === 10 ||
      code === 11 ||
      code === 12 ||
      code === 13 ||
      code === 160;
    if (isWhitespace) {
      inWord = false;
    } else if (!inWord) {
      inWord = true;
      words += 1;
    }
  }
  return words;
}

function updateStats(): void {
  const text = editor.value;
  statsEl.textContent = formatStats(text.length, countWords(text));
}

function commitEditorValue(nextValue: string, cursorPos?: number): void {
  editor.value = nextValue;
  if (cursorPos !== undefined) {
    editor.setSelectionRange(cursorPos, cursorPos);
  }
  prevValue = nextValue;
  updateStats();
  editor.focus();
}

const virtualKeyboard = createVirtualKeyboard(vkContainer, {
  onInsert(snippet: string): void {
    const start = editor.selectionStart;
    const end = editor.selectionEnd;
    const next = editor.value.slice(0, start) + snippet + editor.value.slice(end);
    commitEditorValue(next, start + snippet.length);
  },
  onBackspace(): void {
    const start = editor.selectionStart;
    const end = editor.selectionEnd;
    if (start !== end) {
      commitEditorValue(editor.value.slice(0, start) + editor.value.slice(end), start);
    } else if (start > 0) {
      commitEditorValue(editor.value.slice(0, start - 1) + editor.value.slice(start), start - 1);
    } else {
      editor.focus();
    }
  },
});

function syncUi(): void {
  btnLive.textContent = prefs.liveEnabled ? t('toolbar.liveOn') : t('toolbar.liveOff');
  btnLive.classList.toggle('is-active', prefs.liveEnabled);
  btnHints.classList.toggle('is-active', prefs.showHints);
  btnVk.classList.toggle('is-active', prefs.showKeyboard);
  btnPin.classList.toggle('is-active', prefs.alwaysOnTop);
  btnPin.setAttribute('aria-pressed', String(prefs.alwaysOnTop));
  panelHints.classList.toggle('is-hidden', !prefs.showHints);
  panelVk.classList.toggle('is-hidden', !prefs.showKeyboard);
}

function syncMaximizeBtn(maximized: boolean): void {
  currentMaximized = maximized;
  btnMax.textContent = maximized ? '❐' : '□';
  btnMax.dataset['tooltip'] = maximized ? t('window.restoreTitle') : t('window.maximizeTitle');
  btnMax.setAttribute('aria-label', maximized ? t('window.restoreAria') : t('window.maximizeAria'));
  tooltips.refresh();
}

const copyFeedbackTimers = new WeakMap<HTMLButtonElement, ReturnType<typeof setTimeout>>();

function clearCopyFeedback(btn: HTMLButtonElement): void {
  const existingTimer = copyFeedbackTimers.get(btn);
  if (existingTimer !== undefined) {
    clearTimeout(existingTimer);
    copyFeedbackTimers.delete(btn);
  }
  btn.classList.remove('is-copied');
}

const langMenu = initLanguageMenu(langWrap, btnLang, langMenuEl, prefs.locale, (nextLocale) => {
  if (nextLocale === prefs.locale) {
    return;
  }
  prefs.locale = nextLocale;
  setLocale(nextLocale);
  document.documentElement.lang = nextLocale;
  savePrefs(prefs);
  applyTranslations();
});

function applyTranslations(): void {
  document.title = t('app.documentTitle');
  brandName.textContent = t('app.name');
  brandSub.textContent = `· ${t('app.subtitle')}`;
  hotkeyBadge.textContent = t('app.hotkeyBadge');
  hotkeyBadge.dataset['tooltip'] = t('app.hotkeyTitle');

  btnPin.dataset['tooltip'] = t('window.pinTitle');
  btnPin.setAttribute('aria-label', t('window.pinAria'));
  btnMin.dataset['tooltip'] = t('window.minimizeTitle');
  btnMin.setAttribute('aria-label', t('window.minimizeAria'));
  btnClose.dataset['tooltip'] = t('window.closeTitle');
  btnClose.setAttribute('aria-label', t('window.closeAria'));

  btnLive.dataset['tooltip'] = t('toolbar.liveTitle');
  btnHints.textContent = t('toolbar.mapLabel');
  btnHints.dataset['tooltip'] = t('toolbar.mapTitle');
  btnVk.textContent = t('toolbar.keysLabel');
  btnVk.dataset['tooltip'] = t('toolbar.keysTitle');

  panelHints.setAttribute('aria-label', t('toolbar.mapAria'));
  panelVk.setAttribute('aria-label', t('toolbar.keysAria'));
  editor.placeholder = t('editor.placeholder');

  btnToCyr.textContent = t('actions.toCyrillic');
  btnToCyr.dataset['tooltip'] = t('actions.toCyrillicTitle');
  btnToLat.textContent = t('actions.toLatin');
  btnToLat.dataset['tooltip'] = t('actions.toLatinTitle');
  btnClear.textContent = t('actions.clear');
  btnClear.dataset['tooltip'] = t('actions.clearTitle');

  clearCopyFeedback(btnCopy);
  clearCopyFeedback(btnCopyHide);
  btnCopy.textContent = t('actions.copy');
  btnCopy.dataset['tooltip'] = t('actions.copyTitle');
  btnCopyHide.textContent = t('actions.copyHide');
  btnCopyHide.dataset['tooltip'] = t('actions.copyHideTitle');

  if (prefs.showKeyboard) {
    virtualKeyboard.render();
  }
  langMenu.syncLocale(prefs.locale);
  syncUi();
  syncMaximizeBtn(currentMaximized);
  updateStats();
}

async function copyText(hideAfter: boolean): Promise<void> {
  const content = editor.value;
  if (!content) {
    if (hideAfter) {
      await hideMainWindow();
    }
    return;
  }

  try {
    await copyTextToClipboard(content);
  } catch (err) {
    logError('editor', 'Failed to copy text to clipboard', err);
    return;
  }

  const targetBtn = hideAfter ? btnCopyHide : btnCopy;
  clearCopyFeedback(targetBtn);

  targetBtn.classList.add('is-copied');
  targetBtn.textContent = t('actions.copied');
  const timerId = setTimeout(() => {
    copyFeedbackTimers.delete(targetBtn);
    targetBtn.classList.remove('is-copied');
    targetBtn.textContent = hideAfter ? t('actions.copyHide') : t('actions.copy');
  }, 900);
  copyFeedbackTimers.set(targetBtn, timerId);

  if (hideAfter) {
    await hideMainWindow();
  }
}

editor.addEventListener('input', (e) => {
  const inputEvent = e as InputEvent;
  if (!prefs.liveEnabled || inputEvent.isComposing) {
    prevValue = editor.value;
    updateStats();
    return;
  }

  const result = applyLiveTranslit(prevValue, editor.value, editor.selectionStart);
  if (result.value !== editor.value) {
    editor.value = result.value;
    editor.setSelectionRange(result.cursor, result.cursor);
  }
  prevValue = editor.value;
  updateStats();
});

btnLive.addEventListener('click', () => {
  prefs.liveEnabled = !prefs.liveEnabled;
  savePrefs(prefs);
  syncUi();
  editor.focus();
});

btnHints.addEventListener('click', () => {
  prefs.showHints = !prefs.showHints;
  savePrefs(prefs);
  syncUi();
});

btnVk.addEventListener('click', () => {
  prefs.showKeyboard = !prefs.showKeyboard;
  savePrefs(prefs);
  syncUi();
  if (prefs.showKeyboard) {
    virtualKeyboard.render();
  }
});

btnPin.addEventListener('click', () => {
  prefs.alwaysOnTop = !prefs.alwaysOnTop;
  savePrefs(prefs);
  syncUi();
  void setAlwaysOnTop(prefs.alwaysOnTop);
});

btnToCyr.addEventListener('click', () => {
  commitEditorValue(latinToCyrillic(editor.value));
});

btnToLat.addEventListener('click', () => {
  commitEditorValue(cyrillicToLatin(editor.value));
});

btnClear.addEventListener('click', () => {
  commitEditorValue('');
});

btnMin.addEventListener('click', () => {
  void minimizeMainWindow();
});

btnMax.addEventListener('click', () => {
  void toggleMaximizeMainWindow().then(syncMaximizeBtn);
});

window.addEventListener('resize', () => {
  void isMainWindowMaximized().then(syncMaximizeBtn);
});

bindTitlebarDrag(titlebar, () => {
  void toggleMaximizeMainWindow().then(syncMaximizeBtn);
});

btnClose.addEventListener('click', () => {
  void hideMainWindow();
});

btnCopy.addEventListener('click', () => void copyText(false));
btnCopyHide.addEventListener('click', () => void copyText(true));

window.addEventListener('keydown', (e) => {
  if (e.key === 'F2') {
    e.preventDefault();
    btnLive.click();
  } else if (e.key === 'Escape') {
    e.preventDefault();
    if (langMenu.isOpen()) {
      langMenu.close();
      return;
    }
    void hideMainWindow();
  } else if (e.ctrlKey && e.key === 'Enter') {
    e.preventDefault();
    void copyText(true);
  } else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'c') {
    e.preventDefault();
    void copyText(false);
  }
});

onWindowFocusRequest(() => {
  editor.focus();
  editor.setSelectionRange(editor.value.length, editor.value.length);
});

syncUi();
if (prefs.showKeyboard) {
  virtualKeyboard.render();
}
updateStats();
void setAlwaysOnTop(prefs.alwaysOnTop);
void isMainWindowMaximized().then(syncMaximizeBtn);
editor.focus();
logInfo('main', 'Stroka frontend ready');
