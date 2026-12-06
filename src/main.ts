import './styles/fonts.css';
import './style.css';

import strokaLogoSvg from './assets/stroka-logo.svg?raw';
import { t } from './i18n';
import { createVirtualKeyboard } from './keyboard';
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
let prevValue = '';

const app = requireEl('#app', HTMLDivElement);
document.title = t('app.documentTitle');

app.innerHTML = `
  <div class="app-shell">
    <header id="titlebar" class="ui-titlebar">
      <div class="ui-titlebar-drag">
        <span class="brand-badge" aria-hidden="true">${strokaLogoSvg}</span>
        <span class="brand-title">${t('app.name')} <span class="brand-sub">· ${t('app.subtitle')}</span></span>
        <span class="ui-kbd" data-tooltip="${t('app.hotkeyTitle')}" data-tooltip-kbd="Ctrl+Alt+T" data-tooltip-side="bottom">${t('app.hotkeyBadge')}</span>
      </div>
      <div class="ui-window-controls">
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
        <span id="stats">${t('footer.stats', { chars: 0, charLabel: t('footer.charMany'), words: 0, wordLabel: t('footer.wordMany') })}</span>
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

const editor = requireEl('#editor', HTMLTextAreaElement);
const statsEl = requireEl('#stats', HTMLSpanElement);
const btnLive = requireEl('#btn-live', HTMLButtonElement);
const btnHints = requireEl('#btn-hints', HTMLButtonElement);
const btnVk = requireEl('#btn-vk', HTMLButtonElement);
const btnPin = requireEl('#btn-pin', HTMLButtonElement);
const btnMax = requireEl('#btn-max', HTMLButtonElement);
const titlebar = requireEl('#titlebar', HTMLElement);
const panelHints = requireEl('#panel-hints', HTMLElement);
const panelVk = requireEl('#panel-vk', HTMLElement);
const vkContainer = requireEl('#vk-container', HTMLDivElement);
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
  const chars = text.length;
  const words = countWords(text);
  statsEl.textContent = t('footer.stats', {
    chars,
    charLabel: chars === 1 ? t('footer.charOne') : t('footer.charMany'),
    words,
    wordLabel: words === 1 ? t('footer.wordOne') : t('footer.wordMany'),
  });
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
  btnMax.textContent = maximized ? '❐' : '□';
  btnMax.dataset['tooltip'] = maximized ? t('window.restoreTitle') : t('window.maximizeTitle');
  btnMax.setAttribute('aria-label', maximized ? t('window.restoreAria') : t('window.maximizeAria'));
  tooltips.refresh();
}

const copyFeedbackTimers = new WeakMap<HTMLButtonElement, ReturnType<typeof setTimeout>>();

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
  const baseLabel = hideAfter ? t('actions.copyHide') : t('actions.copy');
  const existingTimer = copyFeedbackTimers.get(targetBtn);
  if (existingTimer !== undefined) {
    clearTimeout(existingTimer);
  }

  targetBtn.classList.add('is-copied');
  targetBtn.textContent = t('actions.copied');
  const timerId = setTimeout(() => {
    copyFeedbackTimers.delete(targetBtn);
    targetBtn.classList.remove('is-copied');
    targetBtn.textContent = baseLabel;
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

requireEl('#btn-to-cyr', HTMLButtonElement).addEventListener('click', () => {
  commitEditorValue(latinToCyrillic(editor.value));
});

requireEl('#btn-to-lat', HTMLButtonElement).addEventListener('click', () => {
  commitEditorValue(cyrillicToLatin(editor.value));
});

requireEl('#btn-clear', HTMLButtonElement).addEventListener('click', () => {
  commitEditorValue('');
});

requireEl('#btn-min', HTMLButtonElement).addEventListener('click', () => {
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

requireEl('#btn-close', HTMLButtonElement).addEventListener('click', () => {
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
