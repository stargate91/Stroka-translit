import '@fontsource-variable/golos-text/wght.css';
import '@fontsource/ibm-plex-mono/cyrillic-400.css';
import '@fontsource/ibm-plex-mono/cyrillic-500.css';
import '@fontsource/ibm-plex-mono/latin-400.css';
import '@fontsource/ibm-plex-mono/latin-500.css';
import './style.css';

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';

import strokaLogoSvg from './assets/stroka-logo.svg?raw';
import { t } from './i18n';
import { RUSSIAN_KEYBOARD_ROWS } from './keyboard';
import {
  applyLiveTranslit,
  cyrillicToLatin,
  latinToCyrillic,
  MAPPING_HINTS,
} from './translit';

interface AppPrefs {
  liveEnabled: boolean;
  showKeyboard: boolean;
  showHints: boolean;
  alwaysOnTop: boolean;
}

const PREFS_KEY = 'stroka_prefs_v1';
const LEGACY_PREFS_KEY = 'translit_ru_prefs_v1';

function loadPrefs(): AppPrefs {
  try {
    const raw = localStorage.getItem(PREFS_KEY) ?? localStorage.getItem(LEGACY_PREFS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<AppPrefs>;
      return {
        liveEnabled: parsed.liveEnabled ?? true,
        showKeyboard: parsed.showKeyboard ?? false,
        showHints: parsed.showHints ?? false,
        alwaysOnTop: parsed.alwaysOnTop ?? false,
      };
    }
  } catch {
    // Ignore corrupt localStorage
  }
  return {
    liveEnabled: true,
    showKeyboard: false,
    showHints: false,
    alwaysOnTop: false,
  };
}

function savePrefs(prefs: AppPrefs): void {
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore storage errors
  }
}

const prefs = loadPrefs();
let prevValue = '';
let shiftOn = false;

const app = document.querySelector<HTMLDivElement>('#app');
if (!app) {
  throw new Error('Missing #app root element');
}

document.title = t('app.documentTitle');

app.innerHTML = `
  <div class="app-shell">
    <header class="ui-titlebar" data-tauri-drag-region>
      <div class="ui-titlebar-drag" data-tauri-drag-region>
        <span class="brand-badge" aria-hidden="true">${strokaLogoSvg}</span>
        <span class="brand-title">${t('app.name')} <span class="brand-sub">· ${t('app.subtitle')}</span></span>
        <span class="ui-kbd" title="${t('app.hotkeyTitle')}">${t('app.hotkeyBadge')}</span>
      </div>
      <div class="ui-window-controls">
        <button id="btn-pin" class="ui-btn ui-btn-ghost ui-btn-win" type="button" title="${t('window.pinTitle')}" aria-label="${t('window.pinAria')}">📌</button>
        <button id="btn-min" class="ui-btn ui-btn-ghost ui-btn-win" type="button" title="${t('window.minimizeTitle')}" aria-label="${t('window.minimizeAria')}">─</button>
        <button id="btn-close" class="ui-btn ui-btn-ghost ui-btn-win ui-btn-win-close" type="button" title="${t('window.closeTitle')}" aria-label="${t('window.closeAria')}">✕</button>
      </div>
    </header>

    <div class="app-body">
      <div class="toolbar">
        <div class="ui-inline">
          <button id="btn-live" class="ui-btn" type="button" title="${t('toolbar.liveTitle')}">${t('toolbar.liveOn')}</button>
        </div>
        <div class="ui-inline">
          <button id="btn-hints" class="ui-btn" type="button" title="${t('toolbar.mapTitle')}">${t('toolbar.mapLabel')}</button>
          <button id="btn-vk" class="ui-btn" type="button" title="${t('toolbar.keysTitle')}">${t('toolbar.keysLabel')}</button>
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

      <footer class="footer-bar">
        <div class="footer-meta">
          <span id="stats">${t('footer.stats', { chars: 0, words: 0 })}</span>
        </div>
        <div class="ui-inline">
          <button id="btn-to-cyr" class="ui-btn" type="button" title="${t('actions.toCyrillicTitle')}">${t('actions.toCyrillic')}</button>
          <button id="btn-to-lat" class="ui-btn" type="button" title="${t('actions.toLatinTitle')}">${t('actions.toLatin')}</button>
          <button id="btn-clear" class="ui-btn" type="button" title="${t('actions.clearTitle')}">${t('actions.clear')}</button>
          <button id="btn-copy" class="ui-btn" type="button" title="${t('actions.copyTitle')}">${t('actions.copy')}</button>
          <button id="btn-copy-hide" class="ui-btn ui-btn-primary" type="button" title="${t('actions.copyHideTitle')}">${t('actions.copyHide')}</button>
        </div>
      </footer>
    </div>
  </div>
`;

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

const editor = requireEl('#editor', HTMLTextAreaElement);
const statsEl = requireEl('#stats', HTMLSpanElement);
const btnLive = requireEl('#btn-live', HTMLButtonElement);
const btnHints = requireEl('#btn-hints', HTMLButtonElement);
const btnVk = requireEl('#btn-vk', HTMLButtonElement);
const btnPin = requireEl('#btn-pin', HTMLButtonElement);
const panelHints = requireEl('#panel-hints', HTMLElement);
const panelVk = requireEl('#panel-vk', HTMLElement);
const vkContainer = requireEl('#vk-container', HTMLDivElement);
const btnCopy = requireEl('#btn-copy', HTMLButtonElement);
const btnCopyHide = requireEl('#btn-copy-hide', HTMLButtonElement);

function updateStats(): void {
  const text = editor.value;
  const trimmed = text.trim();
  const words = trimmed ? trimmed.split(/\s+/).length : 0;
  statsEl.textContent = t('footer.stats', { chars: text.length, words });
}

function renderVirtualKeyboard(): void {
  vkContainer.innerHTML = '';
  for (const row of RUSSIAN_KEYBOARD_ROWS) {
    const rowEl = document.createElement('div');
    rowEl.className = 'vk-row';
    for (const k of row) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'vk-key';
      const label = shiftOn ? k.upper : k.lower;
      btn.textContent = label;
      btn.addEventListener('mousedown', (e) => {
        e.preventDefault();
      });
      btn.addEventListener('click', () => {
        insertAtCursor(label);
      });
      rowEl.appendChild(btn);
    }
    vkContainer.appendChild(rowEl);
  }

  const bottomRow = document.createElement('div');
  bottomRow.className = 'vk-row';

  const shiftBtn = document.createElement('button');
  shiftBtn.type = 'button';
  shiftBtn.className = `vk-key fn${shiftOn ? ' is-active' : ''}`;
  shiftBtn.textContent = t('keyboard.shift');
  shiftBtn.addEventListener('mousedown', (e) => {
    e.preventDefault();
  });
  shiftBtn.addEventListener('click', () => {
    shiftOn = !shiftOn;
    renderVirtualKeyboard();
  });

  const spaceBtn = document.createElement('button');
  spaceBtn.type = 'button';
  spaceBtn.className = 'vk-key space';
  spaceBtn.textContent = t('keyboard.space');
  spaceBtn.addEventListener('mousedown', (e) => {
    e.preventDefault();
  });
  spaceBtn.addEventListener('click', () => {
    insertAtCursor(' ');
  });

  const bsBtn = document.createElement('button');
  bsBtn.type = 'button';
  bsBtn.className = 'vk-key fn';
  bsBtn.textContent = t('keyboard.backspace');
  bsBtn.addEventListener('mousedown', (e) => {
    e.preventDefault();
  });
  bsBtn.addEventListener('click', () => {
    backspaceAtCursor();
  });

  bottomRow.append(shiftBtn, spaceBtn, bsBtn);
  vkContainer.appendChild(bottomRow);
}

function insertAtCursor(snippet: string): void {
  const start = editor.selectionStart;
  const end = editor.selectionEnd;
  const next = editor.value.slice(0, start) + snippet + editor.value.slice(end);
  editor.value = next;
  const pos = start + snippet.length;
  editor.setSelectionRange(pos, pos);
  prevValue = next;
  updateStats();
  editor.focus();
}

function backspaceAtCursor(): void {
  const start = editor.selectionStart;
  const end = editor.selectionEnd;
  if (start !== end) {
    editor.value = editor.value.slice(0, start) + editor.value.slice(end);
    editor.setSelectionRange(start, start);
  } else if (start > 0) {
    editor.value = editor.value.slice(0, start - 1) + editor.value.slice(start);
    editor.setSelectionRange(start - 1, start - 1);
  }
  prevValue = editor.value;
  updateStats();
  editor.focus();
}

function syncUi(): void {
  btnLive.textContent = prefs.liveEnabled ? t('toolbar.liveOn') : t('toolbar.liveOff');
  btnLive.classList.toggle('is-active', prefs.liveEnabled);
  btnHints.classList.toggle('is-active', prefs.showHints);
  btnVk.classList.toggle('is-active', prefs.showKeyboard);
  btnPin.classList.toggle('is-active', prefs.alwaysOnTop);
  panelHints.classList.toggle('is-hidden', !prefs.showHints);
  panelVk.classList.toggle('is-hidden', !prefs.showKeyboard);
}

async function applyAlwaysOnTop(): Promise<void> {
  try {
    await invoke('set_always_on_top', { enabled: prefs.alwaysOnTop });
  } catch {
    // Ignore when running purely in browser dev preview
  }
}

async function copyText(hideAfter: boolean): Promise<void> {
  const content = editor.value;
  if (!content) {
    if (hideAfter) {
      await hideWindow();
    }
    return;
  }

  try {
    await writeText(content);
  } catch {
    await navigator.clipboard.writeText(content);
  }

  const targetBtn = hideAfter ? btnCopyHide : btnCopy;
  const original = targetBtn.textContent || t('actions.copy');
  targetBtn.classList.add('is-copied');
  targetBtn.textContent = t('actions.copied');
  setTimeout(() => {
    targetBtn.classList.remove('is-copied');
    targetBtn.textContent = original;
  }, 900);

  if (hideAfter) {
    await hideWindow();
  }
}

async function hideWindow(): Promise<void> {
  try {
    await invoke('hide_main_window');
  } catch {
    // Browser fallback no-op
  }
}

editor.addEventListener('input', (e) => {
  const inputEvent = e as InputEvent;
  if (!prefs.liveEnabled || inputEvent.isComposing) {
    prevValue = editor.value;
    updateStats();
    return;
  }

  const cursorPos = editor.selectionStart;
  const result = applyLiveTranslit(prevValue, editor.value, cursorPos);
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
    renderVirtualKeyboard();
  }
});

btnPin.addEventListener('click', () => {
  prefs.alwaysOnTop = !prefs.alwaysOnTop;
  savePrefs(prefs);
  syncUi();
  void applyAlwaysOnTop();
});

requireEl('#btn-to-cyr', HTMLButtonElement).addEventListener('click', () => {
  editor.value = latinToCyrillic(editor.value);
  prevValue = editor.value;
  updateStats();
  editor.focus();
});

requireEl('#btn-to-lat', HTMLButtonElement).addEventListener('click', () => {
  editor.value = cyrillicToLatin(editor.value);
  prevValue = editor.value;
  updateStats();
  editor.focus();
});

requireEl('#btn-min', HTMLButtonElement).addEventListener('click', () => {
  void getCurrentWindow()
    .minimize()
    .catch(() => {
      // Browser preview fallback
    });
});

requireEl('#btn-close', HTMLButtonElement).addEventListener('click', () => {
  void hideWindow();
});

requireEl('#btn-clear', HTMLButtonElement).addEventListener('click', () => {
  editor.value = '';
  prevValue = '';
  updateStats();
  editor.focus();
});

btnCopy.addEventListener('click', () => void copyText(false));
btnCopyHide.addEventListener('click', () => void copyText(true));

window.addEventListener('keydown', (e) => {
  if (e.key === 'F2') {
    e.preventDefault();
    btnLive.click();
  } else if (e.key === 'Escape') {
    e.preventDefault();
    void hideWindow();
  } else if (e.ctrlKey && e.key === 'Enter') {
    e.preventDefault();
    void copyText(true);
  } else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'c') {
    e.preventDefault();
    void copyText(false);
  }
});

void listen('focus-editor', () => {
  editor.focus();
  editor.setSelectionRange(editor.value.length, editor.value.length);
}).catch(() => {
  // Running in browser preview
});

syncUi();
if (prefs.showKeyboard) {
  renderVirtualKeyboard();
}
updateStats();
void applyAlwaysOnTop();
editor.focus();

