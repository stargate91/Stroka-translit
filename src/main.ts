import './style.css';

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';

import strokaLogoSvg from './assets/stroka-logo.svg?raw';
import { RUSSIAN_KEYBOARD_ROWS } from './keyboard';
import {
  applyLiveTranslit,
  cyrillicToLatin,
  latinToCyrillic,
  MAPPING_HINTS,
  PRESETS,
  type TranslitPreset,
} from './translit';

interface AppPrefs {
  preset: TranslitPreset;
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
        preset: parsed.preset === 'phonetic' ? 'phonetic' : 'standard',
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
    preset: 'standard',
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

app.innerHTML = `
  <header class="topbar">
    <div class="brand-group">
      <span class="brand-badge" aria-hidden="true">${strokaLogoSvg}</span>
      <span class="brand-title">Stroka <span class="brand-sub">· Строка</span></span>
      <button id="btn-live" class="btn" type="button" title="Toggle live transliteration (F2)">Translit ON</button>
    </div>
    <div class="controls">
      <div class="segmented" role="group" aria-label="Transliteration Preset">
        ${PRESETS.map(
          (p) =>
            `<button class="seg-btn" data-preset="${p.id}" title="${p.description}" type="button">${p.label}</button>`,
        ).join('')}
      </div>
      <button id="btn-hints" class="btn" type="button" title="Toggle transliteration cheat sheet">Map</button>
      <button id="btn-vk" class="btn" type="button" title="Toggle Russian virtual keyboard">Keys</button>
      <button id="btn-pin" class="btn" type="button" title="Keep window always on top">Pin</button>
    </div>
  </header>

  <section id="panel-hints" class="panel hidden" aria-label="Mapping cheat sheet">
    <div class="cheatsheet">
      ${MAPPING_HINTS.map(
        (h) => `<span class="hint-chip"><span class="hint-lat">${h.lat}</span><span class="hint-cyr">${h.cyr}</span></span>`,
      ).join('')}
    </div>
  </section>

  <main class="editor-wrap">
    <textarea
      id="editor"
      lang="ru"
      spellcheck="true"
      autocomplete="off"
      placeholder="Type in Latin (e.g. privet, kak dela? borshch) — Ctrl+Enter copies & hides, Esc hides..."
    ></textarea>
  </main>

  <section id="panel-vk" class="panel hidden" aria-label="Virtual Russian keyboard">
    <div id="vk-container" class="vk-wrap"></div>
  </section>

  <footer class="footer">
    <div class="meta">
      <span id="stats">0 chars · 0 words</span>
      <span class="kbd-tag" title="Global show/hide shortcut">Ctrl+Alt+T</span>
    </div>
    <div class="actions">
      <button id="btn-to-cyr" class="btn" type="button" title="Convert all text from Latin to Cyrillic">Lat → Кир</button>
      <button id="btn-to-lat" class="btn" type="button" title="Convert all text from Cyrillic to Latin">Кир → Lat</button>
      <button id="btn-clear" class="btn" type="button" title="Clear editor">Clear</button>
      <button id="btn-copy" class="btn" type="button" title="Copy to clipboard (Ctrl+Shift+C)">Copy</button>
      <button id="btn-copy-hide" class="btn primary" type="button" title="Copy & hide to tray (Ctrl+Enter)">Copy & Hide</button>
    </div>
  </footer>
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
const presetBtns = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-preset]'));

function updateStats(): void {
  const text = editor.value;
  const trimmed = text.trim();
  const words = trimmed ? trimmed.split(/\s+/).length : 0;
  statsEl.textContent = `${String(text.length)} chars · ${String(words)} words`;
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
  shiftBtn.className = `vk-key fn${shiftOn ? ' active' : ''}`;
  shiftBtn.textContent = 'Shift';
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
  spaceBtn.textContent = 'Space';
  spaceBtn.addEventListener('mousedown', (e) => {
    e.preventDefault();
  });
  spaceBtn.addEventListener('click', () => {
    insertAtCursor(' ');
  });

  const bsBtn = document.createElement('button');
  bsBtn.type = 'button';
  bsBtn.className = 'vk-key fn';
  bsBtn.textContent = '⌫ Back';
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
  btnLive.textContent = prefs.liveEnabled ? 'Translit ON' : 'Raw Latin';
  btnLive.classList.toggle('active', prefs.liveEnabled);
  btnHints.classList.toggle('active', prefs.showHints);
  btnVk.classList.toggle('active', prefs.showKeyboard);
  btnPin.classList.toggle('active', prefs.alwaysOnTop);
  panelHints.classList.toggle('hidden', !prefs.showHints);
  panelVk.classList.toggle('hidden', !prefs.showKeyboard);
  for (const btn of presetBtns) {
    btn.classList.toggle('active', btn.dataset['preset'] === prefs.preset);
  }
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
  const original = targetBtn.textContent || 'Copy';
  targetBtn.classList.add('copied');
  targetBtn.textContent = 'Copied!';
  setTimeout(() => {
    targetBtn.classList.remove('copied');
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
  const result = applyLiveTranslit(prevValue, editor.value, cursorPos, prefs.preset);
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

for (const btn of presetBtns) {
  btn.addEventListener('click', () => {
    const nextPreset = btn.dataset['preset'] === 'phonetic' ? 'phonetic' : 'standard';
    prefs.preset = nextPreset;
    savePrefs(prefs);
    syncUi();
    editor.focus();
  });
}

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
  editor.value = latinToCyrillic(editor.value, prefs.preset);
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

