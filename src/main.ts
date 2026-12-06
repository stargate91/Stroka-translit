import './styles/fonts.css';
import './style.css';

import strokaLogoSvg from './assets/stroka-logo.svg?raw';
import { createEditorController } from './editorController';
import { formatStats, setLocale, t } from './i18n';
import { createVirtualKeyboard } from './keyboard';
import { initLanguageMenu } from './languageMenu';
import { installGlobalErrorHandlers, logInfo } from './logger';
import {
  hideMainWindow,
  isGlobalShortcutActive,
  isMainWindowMaximized,
  minimizeMainWindow,
  onWindowFocusRequest,
  setAlwaysOnTop,
  setTrayLocale,
  toggleMaximizeMainWindow,
} from './platform';
import { loadPrefs, savePrefs } from './prefs';
import { initShortcutsModal } from './shortcutsModal';
import { initThemeSync } from './theme';
import {
  CLOSE_ICON_SVG,
  MAXIMIZE_ICON_SVG,
  MINIMIZE_ICON_SVG,
  MOON_ICON_SVG,
  PIN_ICON_SVG,
  RESTORE_ICON_SVG,
  SUN_ICON_SVG,
} from './titlebarIcons';
import { MAPPING_HINTS } from './translit';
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
let currentMaximized = false;
let hotkeyActive = true;

function applyThemeAttribute(): void {
  if (prefs.theme === 'light') {
    document.documentElement.dataset['theme'] = 'light';
  } else {
    delete document.documentElement.dataset['theme'];
  }
}

applyThemeAttribute();

const app = requireEl('#app', HTMLDivElement);
document.title = t('app.documentTitle');

app.innerHTML = `
  <div class="app-shell">
    <header id="titlebar" class="ui-titlebar">
      <div class="ui-titlebar-drag">
        <span class="brand-badge" aria-hidden="true">${strokaLogoSvg}</span>
        <span class="brand-title"><span id="brand-name">${t('app.name')}</span> <span id="brand-sub" class="brand-sub">· ${t('app.subtitle')}</span></span>
        <button id="hotkey-badge" class="ui-kbd ui-kbd-btn" type="button" aria-haspopup="dialog" aria-expanded="false" aria-label="${t('app.hotkeyAria')}">${t('app.hotkeyBadge')}</button>
      </div>
      <div class="ui-window-controls">
        <div id="lang-wrap" class="lang-wrap">
          <button id="btn-lang" class="ui-btn ui-btn-ghost ui-btn-win lang-trigger" type="button"></button>
          <div id="lang-menu" class="lang-menu is-hidden" role="menu"></div>
        </div>
        <button id="btn-theme" class="ui-btn ui-btn-ghost ui-btn-win" type="button"></button>
        <span class="ui-titlebar-divider" aria-hidden="true"></span>
        <button id="btn-pin" class="ui-btn ui-btn-ghost ui-btn-win" type="button" aria-label="${t('window.pinAria')}">${PIN_ICON_SVG}</button>
        <button id="btn-min" class="ui-btn ui-btn-ghost ui-btn-win" type="button" aria-label="${t('window.minimizeAria')}">${MINIMIZE_ICON_SVG}</button>
        <button id="btn-max" class="ui-btn ui-btn-ghost ui-btn-win" type="button" data-state="restored" aria-label="${t('window.maximizeAria')}">${MAXIMIZE_ICON_SVG}</button>
        <button id="btn-close" class="ui-btn ui-btn-ghost ui-btn-win ui-btn-win-close" type="button" aria-label="${t('window.closeAria')}">${CLOSE_ICON_SVG}</button>
      </div>
    </header>

    <div class="app-body">
      <div class="toolbar">
        <div
          id="mode-switch"
          class="ui-segmented"
          role="group"
          aria-label="${t('toolbar.modeAria')}"
        >
          <button id="btn-mode-ru" class="ui-seg-btn" type="button" aria-pressed="true">${t('toolbar.modeRussian')}</button>
          <button id="btn-mode-latin" class="ui-seg-btn" type="button" aria-pressed="false">${t('toolbar.modeLatin')}</button>
        </div>
        <div class="ui-inline">
          <button id="btn-hints" class="ui-btn" type="button">${t('toolbar.mapLabel')}</button>
          <button id="btn-vk" class="ui-btn" type="button">${t('toolbar.keysLabel')}</button>
        </div>
      </div>

      <section id="panel-hints" class="ui-panel is-hidden" aria-label="${t('toolbar.mapAria')}">
        <div id="cheatsheet" class="cheatsheet"></div>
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
        <span id="selection-stats" class="footer-selection is-hidden"></span>
        <button id="btn-undo-clear" class="ui-btn ui-btn-ghost footer-undo-btn is-hidden" type="button">${t('actions.undoClear')}</button>
        <span id="footer-status" class="footer-status is-hidden" role="status" aria-live="polite"></span>
      </div>
      <div class="ui-inline">
        <button id="btn-to-cyr" class="ui-btn" type="button">${t('actions.toCyrillic')}</button>
        <button id="btn-to-lat" class="ui-btn" type="button">${t('actions.toLatin')}</button>
        <button id="btn-clear" class="ui-btn" type="button">${t('actions.clear')}</button>
        <button id="btn-copy" class="ui-btn ui-btn-primary" type="button">${t('actions.copy')}</button>
      </div>
    </footer>
  </div>
`;

const brandName = requireEl('#brand-name', HTMLSpanElement);
const brandSub = requireEl('#brand-sub', HTMLSpanElement);
const hotkeyBadge = requireEl('#hotkey-badge', HTMLButtonElement);
const langWrap = requireEl('#lang-wrap', HTMLDivElement);
const btnLang = requireEl('#btn-lang', HTMLButtonElement);
const langMenuEl = requireEl('#lang-menu', HTMLDivElement);
const btnTheme = requireEl('#btn-theme', HTMLButtonElement);
const cheatsheet = requireEl('#cheatsheet', HTMLDivElement);
const modeSwitch = requireEl('#mode-switch', HTMLDivElement);
const btnModeRu = requireEl('#btn-mode-ru', HTMLButtonElement);
const btnModeLatin = requireEl('#btn-mode-latin', HTMLButtonElement);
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

const editorCtrl = createEditorController({
  elements: {
    editor: requireEl('#editor', HTMLTextAreaElement),
    statsEl: requireEl('#stats', HTMLSpanElement),
    selectionStatsEl: requireEl('#selection-stats', HTMLSpanElement),
    footerStatus: requireEl('#footer-status', HTMLSpanElement),
    btnUndoClear: requireEl('#btn-undo-clear', HTMLButtonElement),
    btnToCyr: requireEl('#btn-to-cyr', HTMLButtonElement),
    btnToLat: requireEl('#btn-to-lat', HTMLButtonElement),
    btnClear: requireEl('#btn-clear', HTMLButtonElement),
    btnCopy: requireEl('#btn-copy', HTMLButtonElement),
  },
  isLiveEnabled: () => prefs.liveEnabled,
  getLocale: () => prefs.locale,
  onHideWindow: hideMainWindow,
});

const shortcutsModal = initShortcutsModal(app, hotkeyBadge, () => {
  hotkeyBadge.focus();
});

const virtualKeyboard = createVirtualKeyboard(vkContainer, {
  onInsert: (snippet) => {
    editorCtrl.insertSnippet(snippet);
  },
  onBackspace: () => {
    editorCtrl.backspace();
  },
});

function renderMappingHints(): void {
  cheatsheet.innerHTML = MAPPING_HINTS.map(
    (h) =>
      `<button class="ui-chip ui-chip-btn" type="button" data-insert="${h.cyr}" aria-label="${t('toolbar.insertHintAria', { char: h.cyr })}"><span class="hint-lat">${h.lat}</span><span class="hint-cyr">${h.cyr}</span></button>`,
  ).join('');
}

function syncThemeBtn(): void {
  const isLight = prefs.theme === 'light';
  btnTheme.innerHTML = isLight ? MOON_ICON_SVG : SUN_ICON_SVG;
  btnTheme.setAttribute('aria-pressed', String(isLight));
  btnTheme.setAttribute('aria-label', isLight ? t('window.themeDarkAria') : t('window.themeLightAria'));
}

function syncHotkeyBadge(active: boolean): void {
  hotkeyActive = active;
  hotkeyBadge.classList.toggle('is-warn', !active);
  hotkeyBadge.setAttribute('aria-label', t('app.hotkeyAria'));
  shortcutsModal.sync(active);
}

function syncUi(): void {
  btnModeRu.classList.toggle('is-active', prefs.liveEnabled);
  btnModeRu.setAttribute('aria-pressed', String(prefs.liveEnabled));
  btnModeLatin.classList.toggle('is-active', !prefs.liveEnabled);
  btnModeLatin.setAttribute('aria-pressed', String(!prefs.liveEnabled));
  btnHints.classList.toggle('is-active', prefs.showHints);
  btnVk.classList.toggle('is-active', prefs.showKeyboard);
  btnPin.classList.toggle('is-active', prefs.alwaysOnTop);
  btnPin.setAttribute('aria-pressed', String(prefs.alwaysOnTop));
  panelHints.classList.toggle('is-hidden', !prefs.showHints);
  panelVk.classList.toggle('is-hidden', !prefs.showKeyboard);
  editorCtrl.syncMode();
  syncThemeBtn();
}

function syncTrayLocale(): void {
  void setTrayLocale({
    tooltip: t('tray.tooltip'),
    toggleLabel: t('tray.toggle'),
    quitLabel: t('tray.quit'),
    windowTitle: t('app.documentTitle'),
  });
}

function syncMaximizeBtn(maximized: boolean): void {
  currentMaximized = maximized;
  btnMax.innerHTML = maximized ? RESTORE_ICON_SVG : MAXIMIZE_ICON_SVG;
  btnMax.dataset['state'] = maximized ? 'maximized' : 'restored';
  btnMax.setAttribute('aria-label', maximized ? t('window.restoreAria') : t('window.maximizeAria'));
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
  logInfo('prefs', `Locale switched to ${nextLocale}`);
});

function applyTranslations(): void {
  document.title = t('app.documentTitle');
  brandName.textContent = t('app.name');
  brandSub.textContent = `· ${t('app.subtitle')}`;
  hotkeyBadge.textContent = t('app.hotkeyBadge');
  syncHotkeyBadge(hotkeyActive);

  btnPin.setAttribute('aria-label', t('window.pinAria'));
  btnMin.setAttribute('aria-label', t('window.minimizeAria'));
  btnClose.setAttribute('aria-label', t('window.closeAria'));

  modeSwitch.setAttribute('aria-label', t('toolbar.modeAria'));
  btnModeRu.textContent = t('toolbar.modeRussian');
  btnModeLatin.textContent = t('toolbar.modeLatin');
  btnHints.textContent = t('toolbar.mapLabel');
  btnVk.textContent = t('toolbar.keysLabel');

  panelHints.setAttribute('aria-label', t('toolbar.mapAria'));
  panelVk.setAttribute('aria-label', t('toolbar.keysAria'));

  if (prefs.showKeyboard) {
    virtualKeyboard.render();
  }
  renderMappingHints();
  langMenu.syncLocale(prefs.locale);
  syncUi();
  syncMaximizeBtn(currentMaximized);
  editorCtrl.syncLocale();
  syncTrayLocale();
}

function setLiveMode(enabled: boolean): void {
  if (prefs.liveEnabled !== enabled) {
    prefs.liveEnabled = enabled;
    savePrefs(prefs);
    syncUi();
    logInfo('prefs', `Typing mode set to ${enabled ? 'russian' : 'latin'}`);
  }
  editorCtrl.focus();
}

btnTheme.addEventListener('click', () => {
  prefs.theme = prefs.theme === 'light' ? 'dark' : 'light';
  applyThemeAttribute();
  savePrefs(prefs);
  syncUi();
  logInfo('prefs', `Theme switched to ${prefs.theme}`);
});

btnModeRu.addEventListener('click', () => {
  setLiveMode(true);
});

btnModeLatin.addEventListener('click', () => {
  setLiveMode(false);
});

btnHints.addEventListener('click', () => {
  prefs.showHints = !prefs.showHints;
  savePrefs(prefs);
  syncUi();
});

cheatsheet.addEventListener('mousedown', (e) => {
  if (e.target instanceof Element && e.target.closest('.ui-chip-btn')) {
    e.preventDefault();
  }
});

cheatsheet.addEventListener('click', (e) => {
  const chip = e.target instanceof Element ? e.target.closest<HTMLButtonElement>('.ui-chip-btn') : null;
  const snippet = chip?.dataset['insert'];
  if (snippet) {
    editorCtrl.insertSnippet(snippet);
  }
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

hotkeyBadge.addEventListener('click', () => {
  langMenu.close();
  shortcutsModal.toggle();
});

window.addEventListener('keydown', (e) => {
  const mod = (e.ctrlKey || e.metaKey) && !e.altKey;
  const lowerKey = e.key.toLowerCase();
  if (e.key === 'F1') {
    e.preventDefault();
    langMenu.close();
    shortcutsModal.toggle();
  } else if (e.key === 'F2') {
    e.preventDefault();
    setLiveMode(!prefs.liveEnabled);
  } else if (e.key === 'Escape') {
    e.preventDefault();
    if (shortcutsModal.isOpen()) {
      shortcutsModal.close({ restoreFocus: true });
      return;
    }
    if (langMenu.isOpen()) {
      langMenu.close({ restoreFocus: true });
      return;
    }
    void hideMainWindow();
  } else if (mod && e.key === 'Enter') {
    e.preventDefault();
    void editorCtrl.copy(true);
  } else if (mod && !e.shiftKey && lowerKey === 'z') {
    e.preventDefault();
    editorCtrl.undo();
  } else if (mod && ((e.shiftKey && lowerKey === 'z') || (!e.shiftKey && lowerKey === 'y'))) {
    e.preventDefault();
    editorCtrl.redo();
  }
});

onWindowFocusRequest(() => {
  editorCtrl.focus(true);
});

renderMappingHints();
syncUi();
if (prefs.showKeyboard) {
  virtualKeyboard.render();
}
syncTrayLocale();
void setAlwaysOnTop(prefs.alwaysOnTop);
void isMainWindowMaximized().then(syncMaximizeBtn);
void isGlobalShortcutActive().then(syncHotkeyBadge);
editorCtrl.focus();
logInfo('main', 'Stroka frontend ready');
