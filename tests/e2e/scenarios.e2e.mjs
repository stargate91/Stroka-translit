import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import net from 'node:net';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { preview } from 'vite';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const CHROME_CANDIDATES = [
  process.env.CHROME_PATH,
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
].filter(Boolean);

function findChromePath() {
  for (const p of CHROME_CANDIDATES) {
    if (p && fs.existsSync(p)) {
      return p;
    }
  }
  throw new Error('Could not find Chrome executable on this machine.');
}

async function getFreePort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.unref();
    srv.on('error', reject);
    srv.listen(0, '127.0.0.1', () => {
      const addr = srv.address();
      if (addr && typeof addr === 'object') {
        const port = addr.port;
        srv.close(() => resolve(port));
      } else {
        reject(new Error('Failed to get free port'));
      }
    });
  });
}

async function waitForServer(url, timeoutMs = 15000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(url);
      if (res.ok) {
        return;
      }
    } catch {
      // Retry until ready
    }
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`Vite preview server did not become ready at ${url}`);
}

function buildTauriHarnessScript(initConfig = {}) {
  return ({ config }) => {
    const state = {
      ipcs: [],
      logs: [],
      listeners: new Map(),
      nextCbId: 100,
      maximized: Boolean(config.maximized),
      minimized: false,
      clipboardFailTauri: Boolean(config.clipboardFailTauri),
      hotkeyBlocked: Boolean(config.hotkeyBlocked),
      themeCss: config.themeCss ?? null,
    };

    window.__STROKA_E2E__ = state;

    if (config.seedLocalStorage) {
      for (const [k, v] of Object.entries(config.seedLocalStorage)) {
        window.localStorage.setItem(k, v);
      }
    }

    if (config.failStorageSet) {
      Storage.prototype.setItem = function failSetItem() {
        throw new DOMException('QuotaExceededError', 'QuotaExceededError');
      };
    }

    if (config.clipboardFailWeb) {
      Object.defineProperty(navigator, 'clipboard', {
        configurable: true,
        value: {
          writeText: async () => {
            throw new DOMException('Clipboard denied', 'NotAllowedError');
          },
          readText: async () => {
            throw new DOMException('Clipboard denied', 'NotAllowedError');
          },
        },
      });
    }

    window.__TAURI_INTERNALS__ = {
      metadata: {
        currentWindow: { label: 'main' },
        currentWebview: { label: 'main', windowLabel: 'main' },
      },
      transformCallback(callback) {
        const id = state.nextCbId++;
        window.__TAURI_CALLBACKS__ = window.__TAURI_CALLBACKS__ || {};
        window.__TAURI_CALLBACKS__[id] = callback;
        return id;
      },
      unregisterCallback(id) {
        if (window.__TAURI_CALLBACKS__) {
          delete window.__TAURI_CALLBACKS__[id];
        }
      },
      async invoke(cmd, args = {}) {
        state.ipcs.push({ cmd, args });

        if (cmd === 'log_frontend_event') {
          state.logs.push(args);
          return null;
        }
        if (cmd === 'read_user_theme') {
          return state.themeCss;
        }
        if (cmd === 'is_global_shortcut_active') {
          return !state.hotkeyBlocked;
        }
        if (cmd === 'hide_main_window') {
          return null;
        }
        if (cmd === 'set_always_on_top') {
          return null;
        }
        if (cmd === 'begin_window_drag' || cmd === 'step_window_drag' || cmd === 'end_window_drag') {
          return null;
        }
        if (cmd === 'plugin:clipboard-manager|write_text') {
          if (state.clipboardFailTauri) {
            throw new Error('Simulated Tauri clipboard plugin failure');
          }
          await navigator.clipboard.writeText(args.text ?? '');
          return null;
        }
        if (cmd === 'plugin:event|listen') {
          const eventName = args.event;
          const cbId = args.handler;
          const arr = state.listeners.get(eventName) ?? [];
          arr.push(cbId);
          state.listeners.set(eventName, arr);
          return cbId;
        }
        if (cmd === 'plugin:event|unlisten') {
          return null;
        }
        if (cmd === 'plugin:window|minimize') {
          state.minimized = true;
          return null;
        }
        if (cmd === 'plugin:window|toggle_maximize') {
          state.maximized = !state.maximized;
          window.dispatchEvent(new Event('resize'));
          return null;
        }
        if (cmd === 'plugin:window|is_maximized') {
          return state.maximized;
        }
        return null;
      },
    };

    window.__STROKA_EMIT__ = (eventName, payload = null) => {
      const cbs = state.listeners.get(eventName) ?? [];
      for (const id of cbs) {
        const fn = window.__TAURI_CALLBACKS__?.[id];
        if (typeof fn === 'function') {
          fn({ event: eventName, payload });
        }
      }
    };
  };
}

async function run() {
  const port = await getFreePort();
  const baseUrl = `http://127.0.0.1:${port}/`;

  const previewServer = await preview({
    root: ROOT,
    preview: {
      host: '127.0.0.1',
      port,
      strictPort: true,
    },
  });

  let browser;
  const results = [];

  async function testScenario(id, name, fn, initConfig = {}, viewport = { width: 600, height: 450 }) {
    const context = await browser.newContext({
      viewport,
      permissions: ['clipboard-read', 'clipboard-write'],
    });
    const page = await context.newPage();
    const consoleWarnings = [];
    const consoleErrors = [];
    page.on('console', (msg) => {
      if (msg.type() === 'warning') consoleWarnings.push(msg.text());
      if (msg.type() === 'error') consoleErrors.push(msg.text());
    });
    await page.addInitScript(buildTauriHarnessScript(initConfig), { config: initConfig });
    await page.goto(baseUrl, { waitUntil: 'networkidle' });

    try {
      await fn({ page, context, consoleWarnings, consoleErrors, baseUrl });
      results.push({ id, name, status: 'PASS' });
      console.log(`PASS  ${id} ${name}`);
    } catch (err) {
      results.push({ id, name, status: 'FAIL', reason: err?.message ?? String(err) });
      console.error(`FAIL  ${id} ${name}\n   -> ${err?.message ?? String(err)}`);
    } finally {
      await context.close();
    }
  }

  try {
    await waitForServer(baseUrl);
    browser = await chromium.launch({
      executablePath: findChromePath(),
      headless: true,
    });

    // Feature 1: Live Latin-to-Cyrillic Typing
    await testScenario('E2E-01', 'Digraph/trigraph collapse while typing continuously', async ({ page }) => {
      await page.click('#editor');
      await page.keyboard.type('borshh');
      assert.equal(await page.inputValue('#editor'), 'борщ');
      assert.equal(await page.$eval('#editor', (el) => el.selectionStart), 4);
      assert.equal(await page.textContent('#stats'), '4 characters · 1 word');
    });

    await testScenario('E2E-02', 'Mid-word insertion merges Cyrillic combo without corrupting suffix', async ({ page }) => {
      await page.click('#editor');
      await page.keyboard.type('smir');
      assert.equal(await page.inputValue('#editor'), 'смир');
      await page.$eval('#editor', (el) => el.setSelectionRange(1, 1));
      await page.keyboard.type('h');
      assert.equal(await page.inputValue('#editor'), 'шмир');
      assert.equal(await page.$eval('#editor', (el) => el.selectionStart), 1);
    });

    await testScenario('E2E-03', 'Pasting multi-line mixed-case text converts only newly pasted chunk', async ({ page }) => {
      await page.click('#editor');
      await page.keyboard.type('privet, ');
      assert.equal(await page.inputValue('#editor'), 'привет, ');
      await page.evaluate(async () => {
        await navigator.clipboard.writeText('Shhuka\nPrivet 2026!');
      });
      await page.keyboard.press('Control+v');
      assert.equal(await page.inputValue('#editor'), 'привет, Щука\nПривет 2026!');
    });

    await testScenario('E2E-04', 'IME composition skips intermediate conversion until composition finishes', async ({ page }) => {
      await page.click('#editor');
      await page.evaluate(() => {
        const el = document.querySelector('#editor');
        el.value = 'a';
        el.setSelectionRange(1, 1);
        el.dispatchEvent(new InputEvent('input', { data: 'a', isComposing: true, bubbles: true }));
      });
      assert.equal(await page.inputValue('#editor'), 'a');
      await page.keyboard.type('b');
      assert.equal(await page.inputValue('#editor'), 'aб');
    });

    await testScenario('E2E-05', 'Deleting selected range does not trigger phantom transliteration', async ({ page }) => {
      await page.click('#editor');
      await page.keyboard.type('horosho i privet');
      assert.equal(await page.inputValue('#editor'), 'хорошо и привет');
      await page.$eval('#editor', (el) => el.setSelectionRange(6, 12));
      await page.keyboard.press('Backspace');
      assert.equal(await page.inputValue('#editor'), 'хорошовет');
      assert.equal(await page.$eval('#editor', (el) => el.selectionStart), 6);
    });

    // Feature 2: Manual Typing & Batch Conversion
    await testScenario('E2E-06', 'F2 turns Auto Russian OFF and preserves URLs inside Cyrillic prose', async ({ page }) => {
      await page.click('#editor');
      await page.keyboard.type('otkroj ');
      await page.keyboard.press('F2');
      assert.equal(await page.getAttribute('#btn-mode-latin', 'aria-pressed'), 'true');
      assert.equal(await page.getAttribute('#btn-mode-ru', 'aria-pressed'), 'false');
      await page.keyboard.type('https://swaya.xyz');
      assert.equal(await page.inputValue('#editor'), 'открой https://swaya.xyz');
    });

    await testScenario('E2E-07', 'Batch To Russian converts Latin tokens preserving numbers and signs', async ({ page }) => {
      await page.keyboard.press('F2');
      await page.click('#editor');
      await page.keyboard.type('Privet, borshh #1 ex!');
      await page.click('#btn-to-cyr');
      assert.equal(await page.inputValue('#editor'), 'Привет, борщ ъ1 ех!');
      assert.equal(await page.evaluate(() => document.activeElement?.id), 'editor');
    });

    await testScenario('E2E-08', 'Batch To Latin round-trips Cyrillic sentence cleanly', async ({ page }) => {
      await page.keyboard.press('F2');
      await page.click('#editor');
      await page.keyboard.type('Привет, ёжик и подъезд!');
      await page.click('#btn-to-lat');
      assert.equal(await page.inputValue('#editor'), 'Privet, jozhik i pod#ezd!');
    });

    await testScenario('E2E-09', 'Clear resets buffer, stats, and allows immediate typing', async ({ page }) => {
      await page.click('#editor');
      await page.keyboard.type('mnogo teksta');
      await page.click('#btn-clear');
      assert.equal(await page.inputValue('#editor'), '');
      assert.equal(await page.textContent('#stats'), '0 characters · 0 words');
      await page.keyboard.type('da');
      assert.equal(await page.inputValue('#editor'), 'да');
    });

    // Feature 3: On-Screen Keyboard & Guide Matrix
    await testScenario('E2E-10', 'Virtual key click inserts at middle caret without stealing editor focus', async ({ page }) => {
      await page.click('#btn-vk');
      await page.click('#editor');
      await page.keyboard.type('privt');
      await page.$eval('#editor', (el) => el.setSelectionRange(4, 4));
      await page.locator('.vk-key', { hasText: /^е$/ }).click();
      assert.equal(await page.inputValue('#editor'), 'привет');
      assert.equal(await page.$eval('#editor', (el) => el.selectionStart), 5);
      assert.equal(await page.evaluate(() => document.activeElement?.id), 'editor');
    });

    await testScenario('E2E-11', 'Virtual Shift toggles uppercase keys and resets when toggled off', async ({ page }) => {
      await page.click('#btn-vk');
      await page.locator('.vk-key.fn', { hasText: 'Shift' }).click();
      await page.locator('.vk-key', { hasText: /^Я$/ }).click();
      await page.locator('.vk-key.fn', { hasText: 'Shift' }).click();
      await page.locator('.vk-key', { hasText: /^а$/ }).click();
      assert.equal(await page.inputValue('#editor'), 'Яа');
    });

    await testScenario('E2E-12', 'Virtual Backspace deletes active selection instead of single char', async ({ page }) => {
      await page.click('#btn-vk');
      await page.click('#editor');
      await page.keyboard.type('sobor');
      await page.$eval('#editor', (el) => el.setSelectionRange(2, 5));
      await page.locator('.vk-key.fn', { hasText: 'Back' }).click();
      assert.equal(await page.inputValue('#editor'), 'со');
    });

    await testScenario(
      'E2E-13',
      'Opening both Guide and Keyboard at 480x320 keeps Copy in viewport',
      async ({ page }) => {
        await page.click('#btn-hints');
        await page.click('#btn-vk');
        const box = await page.locator('#btn-copy').boundingBox();
        assert.ok(box, 'Copy button should have bounding box');
        assert.ok(box.y >= 0 && box.y + box.height <= 320, `Copy clipped outside 320px viewport: bottom=${box.y + box.height}`);
      },
      {},
      { width: 480, height: 320 },
    );

    // Feature 4: Clipboard Export & Auto-Hide
    await testScenario('E2E-14', 'Copy writes Chrome clipboard, flashes Copied!, keeps open, then reverts', async ({ page }) => {
      await page.click('#editor');
      await page.keyboard.type('spasibo!');
      await page.click('#btn-copy');
      await page.waitForFunction(() => document.querySelector('#btn-copy')?.textContent === 'Copied!');
      assert.equal(await page.textContent('#btn-copy'), 'Copied!');
      const clip = await page.evaluate(() => navigator.clipboard.readText());
      assert.equal(clip, 'спасибо!');
      const hidden = await page.evaluate(() => window.__STROKA_E2E__.ipcs.some((c) => c.cmd === 'hide_main_window'));
      assert.equal(hidden, false);
      await page.waitForTimeout(1050);
      assert.equal(await page.textContent('#btn-copy'), 'Copy');
    });

    await testScenario('E2E-15', 'Rapid double-click on Copy does not freeze label as Copied!', async ({ page }) => {
      await page.click('#editor');
      await page.keyboard.type('privet');
      await page.click('#btn-copy');
      await page.waitForTimeout(150);
      await page.click('#btn-copy');
      await page.waitForTimeout(1150);
      assert.equal(await page.textContent('#btn-copy'), 'Copy');
    });

    await testScenario('E2E-16', 'Ctrl+Enter copies non-empty text and calls hide_main_window', async ({ page }) => {
      await page.click('#editor');
      await page.keyboard.type('poka!');
      await page.keyboard.press('Control+Enter');
      await page.waitForTimeout(50);
      const clip = await page.evaluate(() => navigator.clipboard.readText());
      assert.equal(clip, 'пока!');
      const hidden = await page.evaluate(() => window.__STROKA_E2E__.ipcs.some((c) => c.cmd === 'hide_main_window'));
      assert.equal(hidden, true);
    });

    await testScenario('E2E-17', 'Ctrl+Enter on empty editor hides without erasing existing OS clipboard', async ({ page }) => {
      await page.evaluate(async () => navigator.clipboard.writeText('existing-secret-token'));
      await page.keyboard.press('Control+Enter');
      await page.waitForTimeout(50);
      const clip = await page.evaluate(() => navigator.clipboard.readText());
      assert.equal(clip, 'existing-secret-token');
      const hidden = await page.evaluate(() => window.__STROKA_E2E__.ipcs.some((c) => c.cmd === 'hide_main_window'));
      assert.equal(hidden, true);
    });

    await testScenario(
      'E2E-18',
      'Clipboard failure logs error, avoids false Copied!, and keeps window open',
      async ({ page }) => {
        await page.click('#editor');
        await page.keyboard.type('vazhnyj tekst');
        await page.keyboard.press('Control+Enter');
        await page.waitForTimeout(80);
        assert.equal(await page.textContent('#btn-copy'), 'Copy');
        assert.equal(
          await page.$eval('#btn-copy', (el) => el.classList.contains('is-error')),
          true,
        );
        assert.equal(await page.textContent('#footer-status'), 'Clipboard unavailable');
        const ipcState = await page.evaluate(() => window.__STROKA_E2E__);
        assert.equal(ipcState.ipcs.some((c) => c.cmd === 'hide_main_window'), false);
        assert.ok(ipcState.logs.some((l) => l.level === 'error' && l.source === 'clipboard'));
      },
      { clipboardFailTauri: true, clipboardFailWeb: true },
    );

    // Feature 5 & 6 UI interactions: Esc, Close, focus-editor, titlebar drag & dblclick
    await testScenario('E2E-19', 'Esc and Close button hide Stroka while retaining draft in editor', async ({ page }) => {
      await page.click('#editor');
      await page.keyboard.type('chernovik');
      await page.keyboard.press('Escape');
      await page.click('#btn-close');
      await page.waitForTimeout(50);
      const hideCount = await page.evaluate(
        () => window.__STROKA_E2E__.ipcs.filter((c) => c.cmd === 'hide_main_window').length,
      );
      assert.equal(hideCount, 2);
      assert.equal(await page.inputValue('#editor'), 'черновик');
    });

    await testScenario('E2E-20', 'focus-editor backend event focuses editor and places caret at end', async ({ page }) => {
      await page.click('#editor');
      await page.keyboard.type('privet');
      await page.$eval('#editor', (el) => {
        el.setSelectionRange(0, 0);
        el.blur();
      });
      await page.evaluate(() => window.__STROKA_EMIT__('focus-editor'));
      assert.equal(await page.evaluate(() => document.activeElement?.id), 'editor');
      assert.equal(await page.$eval('#editor', (el) => el.selectionStart), 6);
    });

    await testScenario('E2E-21', 'Custom titlebar drag sends drag IPCs, skips buttons, and dblclick maximizes', async ({ page }) => {
      const barBox = await page.locator('.ui-titlebar-drag').boundingBox();
      assert.ok(barBox);
      const dragX = barBox.x + barBox.width - 24;
      const dragY = barBox.y + barBox.height / 2;
      await page.mouse.move(dragX, dragY);
      await page.mouse.down();
      await page.mouse.move(dragX + 50, dragY + 15, { steps: 3 });
      await page.mouse.up();
      await page.waitForTimeout(50);
      const dragCmds = await page.evaluate(() =>
        window.__STROKA_E2E__.ipcs.map((c) => c.cmd).filter((c) => c.endsWith('_window_drag')),
      );
      assert.ok(dragCmds.includes('begin_window_drag'));
      assert.ok(dragCmds.includes('step_window_drag'));
      assert.ok(dragCmds.includes('end_window_drag'));

      await page.evaluate(() => {
        window.__STROKA_E2E__.ipcs.length = 0;
      });
      const pinBox = await page.locator('#btn-pin').boundingBox();
      await page.mouse.move(pinBox.x + 8, pinBox.y + 8);
      await page.mouse.down();
      await page.mouse.move(pinBox.x + 25, pinBox.y + 20);
      await page.mouse.up();
      const dragFromBtn = await page.evaluate(() =>
        window.__STROKA_E2E__.ipcs.some((c) => c.cmd === 'begin_window_drag'),
      );
      assert.equal(dragFromBtn, false);

      await page.mouse.dblclick(dragX, dragY);
      await page.waitForTimeout(50);
      assert.equal(await page.getAttribute('#btn-max', 'data-state'), 'maximized');
      assert.equal(await page.locator('#btn-max svg').count(), 1);
    });

    // Feature 8: Preferences Persistence in real Chromium localStorage
    await testScenario('E2E-22', 'Preferences persist across full page reload and apply Always on Top on boot', async ({ page }) => {
      await page.click('#btn-pin');
      await page.click('#btn-vk');
      await page.click('#btn-hints');
      await page.click('#btn-mode-latin');
      await page.reload({ waitUntil: 'networkidle' });
      assert.equal(await page.getAttribute('#btn-mode-latin', 'aria-pressed'), 'true');
      assert.equal(await page.locator('#panel-vk').evaluate((e) => e.classList.contains('is-hidden')), false);
      assert.equal(await page.locator('#panel-hints').evaluate((e) => e.classList.contains('is-hidden')), false);
      assert.equal(await page.locator('#btn-pin').getAttribute('aria-pressed'), 'true');
      const aotCall = await page.evaluate(() =>
        window.__STROKA_E2E__.ipcs.findLast((c) => c.cmd === 'set_always_on_top'),
      );
      assert.equal(aotCall?.args?.enabled, true);
    });

    await testScenario(
      'E2E-23',
      'Legacy translit_ru_prefs_v1 migrates seamlessly to stroka_prefs_v1',
      async ({ page }) => {
        assert.equal(await page.getAttribute('#btn-mode-latin', 'aria-pressed'), 'true');
        assert.equal(await page.locator('#btn-pin').getAttribute('aria-pressed'), 'true');
        await page.click('#btn-mode-ru');
        const migrated = await page.evaluate(() => window.localStorage.getItem('stroka_prefs_v1'));
        assert.ok(migrated);
        assert.equal(JSON.parse(migrated).alwaysOnTop, true);
      },
      { seedLocalStorage: { translit_ru_prefs_v1: JSON.stringify({ liveEnabled: false, alwaysOnTop: true }) } },
    );

    await testScenario(
      'E2E-24',
      'Corrupt JSON in localStorage falls back cleanly to defaults and warns',
      async ({ page, consoleWarnings }) => {
        assert.equal(await page.getAttribute('#btn-mode-ru', 'aria-pressed'), 'true');
        assert.equal(await page.locator('#panel-vk').evaluate((e) => e.classList.contains('is-hidden')), true);
        assert.ok(consoleWarnings.some((w) => w.includes('[stroka:prefs]')));
      },
      { seedLocalStorage: { stroka_prefs_v1: '{corrupt-json' } },
    );

    await testScenario(
      'E2E-25',
      'Storage setItem quota error does not crash toggles and logs warning',
      async ({ page, consoleWarnings }) => {
        await page.click('#btn-mode-latin');
        assert.equal(await page.getAttribute('#btn-mode-latin', 'aria-pressed'), 'true');
        assert.ok(consoleWarnings.some((w) => w.includes('[stroka:prefs]')));
      },
      { failStorageSet: true },
    );

    // Feature 9: Mini Shortcuts Modal (Zero floating tooltips)
    await testScenario('E2E-26', 'Zero hover tooltips exist; hotkey badge opens clean 4-row Shortcuts modal', async ({ page }) => {
      assert.equal(await page.locator('#stroka-tooltip').count(), 0);
      assert.equal(await page.locator('[data-tooltip]').count(), 0);

      // Hovering close button does not spawn any tooltip
      const closeBox = await page.locator('#btn-close').boundingBox();
      await page.mouse.move(closeBox.x + 8, closeBox.y + 8);
      await page.waitForTimeout(150);
      assert.equal(await page.locator('#stroka-tooltip').count(), 0);

      // Clicking Ctrl+Alt+T badge opens Shortcuts modal centered cleanly in viewport
      await page.click('#hotkey-badge');
      assert.equal(await page.isVisible('#shortcuts-modal'), true);
      assert.equal(await page.getAttribute('#hotkey-badge', 'aria-expanded'), 'true');
      assert.equal(await page.locator('#shortcuts-list .shortcut-row').count(), 4);
      const modalText = await page.textContent('#shortcuts-list');
      assert.ok(modalText?.includes('Ctrl+Alt+T') && modalText.includes('F2') && modalText.includes('Ctrl+Enter') && modalText.includes('Esc'));
      assert.ok(!modalText?.includes('Ctrl+Z') && !modalText?.includes('Ctrl+Shift+C'));
      const cardBox = await page.locator('.modal-card').boundingBox();
      assert.ok(cardBox && cardBox.x >= 8 && cardBox.x + cardBox.width <= 592, `Modal clipped: ${JSON.stringify(cardBox)}`);
    });

    await testScenario('E2E-27', 'Shortcuts modal toggles on F1, closes on Esc without hiding window, and translates live', async ({ page }) => {
      await page.click('#btn-lang');
      await page.click('.lang-option[data-locale="hu"]');

      await page.keyboard.press('F1');
      assert.equal(await page.isVisible('#shortcuts-modal'), true);
      assert.equal(await page.textContent('#shortcuts-title'), 'Gyorsbillentyűk');

      // Esc closes modal cleanly without emitting hide_main_window and restores focus to #hotkey-badge
      const hideBefore = await page.evaluate(() => window.__STROKA_E2E__.ipcs.filter((i) => i.cmd === 'hide_main_window').length);
      await page.keyboard.press('Escape');
      assert.equal(await page.isVisible('#shortcuts-modal'), false);
      const hideAfter = await page.evaluate(() => window.__STROKA_E2E__.ipcs.filter((i) => i.cmd === 'hide_main_window').length);
      assert.equal(hideAfter, hideBefore);
      assert.equal(await page.evaluate(() => document.activeElement?.id), 'hotkey-badge');
    });

    // Feature 10 & 11 Frontend: External Theme Hot-Reload + Sanitization + Global Error Forwarding
    await testScenario(
      'E2E-28',
      'External theme applies on load, hot-reloads light CSS sanitized, clears cleanly when deleted',
      async ({ page }) => {
        assert.equal(await page.locator('.app-shell').evaluate((el) => getComputedStyle(el).backgroundColor), 'rgb(17, 17, 27)');

        await page.evaluate(() => {
          window.__STROKA_E2E__.themeCss = '@import url("https://evil.example/x.css"); :root { --bg-app: rgb(245, 245, 245); background: url(http://x); }';
          window.__STROKA_EMIT__('theme-changed');
        });
        await page.waitForTimeout(60);
        const injected = await page.textContent('#stroka-user-theme');
        assert.ok(!injected.includes('@import') && !injected.includes('http://x'));
        assert.equal(await page.locator('.app-shell').evaluate((el) => getComputedStyle(el).backgroundColor), 'rgb(245, 245, 245)');

        await page.evaluate(() => {
          window.__STROKA_E2E__.themeCss = null;
          window.__STROKA_EMIT__('theme-changed');
        });
        await page.waitForTimeout(60);
        assert.equal(await page.locator('.app-shell').evaluate((el) => getComputedStyle(el).backgroundColor), 'rgb(12, 12, 14)');
        const themeLogs = await page.evaluate(() => window.__STROKA_E2E__.logs.filter((l) => l.source === 'theme'));
        assert.ok(themeLogs.some((l) => l.level === 'warn' && l.message.includes('Sanitized')));
        assert.ok(themeLogs.some((l) => l.level === 'info' && l.message.includes('Removed external')));
      },
      { themeCss: ':root { --bg-app: rgb(17, 17, 27); }' },
    );

    await testScenario('E2E-29', 'Uncaught window errors and unhandled rejections forward into backend log IPC', async ({ page }) => {
      await page.evaluate(() => {
        window.dispatchEvent(new ErrorEvent('error', { message: 'Boom', filename: 'main.ts', lineno: 10, colno: 2 }));
        Promise.reject(new Error('Rejected promise boom'));
      });
      await page.waitForTimeout(60);
      const logs = await page.evaluate(() => window.__STROKA_E2E__.logs);
      assert.ok(logs.some((l) => l.level === 'error' && l.source === 'window.onerror'));
      assert.ok(logs.some((l) => l.level === 'error' && l.source === 'window.unhandledrejection'));
    });

    await testScenario('E2E-30', 'Language switcher translates UI live, renders SVG flags, handles plurals, and persists locale', async ({ page }) => {
      assert.equal(await page.evaluate(() => document.documentElement.lang), 'en');
      assert.equal(await page.locator('#btn-lang .lang-flag svg').count(), 1);

      await page.click('#btn-lang');
      assert.equal(await page.getAttribute('#btn-lang', 'aria-expanded'), 'true');
      assert.equal(await page.locator('.lang-option').count(), 3);
      assert.equal(await page.locator('.lang-option .lang-flag svg').count(), 3);

      // Escape closes dropdown first without hiding window
      const hideCountBefore = await page.evaluate(
        () => window.__STROKA_E2E__.ipcs.filter((i) => i.cmd === 'hide_main_window').length,
      );
      await page.keyboard.press('Escape');
      assert.equal(await page.getAttribute('#btn-lang', 'aria-expanded'), 'false');
      const hideCountAfter = await page.evaluate(
        () => window.__STROKA_E2E__.ipcs.filter((i) => i.cmd === 'hide_main_window').length,
      );
      assert.equal(hideCountAfter, hideCountBefore);

      // Switch to Hungarian
      await page.click('#btn-lang');
      await page.click('.lang-option[data-locale="hu"]');
      assert.equal(await page.evaluate(() => document.documentElement.lang), 'hu');
      assert.equal(await page.textContent('#btn-mode-ru'), 'Orosz');
      assert.equal(await page.textContent('#btn-mode-latin'), 'Latin');
      assert.equal(await page.textContent('#btn-copy'), 'Másolás');

      await page.click('#btn-vk');
      assert.ok((await page.textContent('#vk-container'))?.includes('Szóköz'));

      // Type draft and verify Hungarian stats + preservation across live Russian switch
      await page.click('#editor');
      await page.keyboard.type('mama');
      assert.equal(await page.inputValue('#editor'), 'мама');
      assert.equal(await page.textContent('#stats'), '4 karakter · 1 szó');

      await page.click('#btn-lang');
      await page.click('.lang-option[data-locale="ru"]');
      assert.equal(await page.evaluate(() => document.documentElement.lang), 'ru');
      assert.equal(await page.inputValue('#editor'), 'мама');
      assert.equal(await page.textContent('#btn-mode-ru'), 'Русский');
      assert.equal(await page.textContent('#btn-mode-latin'), 'Латиница');
      assert.equal(await page.textContent('#stats'), '4 символа · 1 слово');
      assert.ok((await page.textContent('#vk-container'))?.includes('Пробел'));

      // Locale persists across reload
      await page.reload();
      assert.equal(await page.evaluate(() => document.documentElement.lang), 'ru');
      assert.equal(await page.textContent('#btn-mode-ru'), 'Русский');
      assert.equal(await page.textContent('#stats'), '0 символов · 0 слов');
    });

    await testScenario('E2E-31', 'Undo/Redo, Undo-Clear recovery, and empty-state disabled guards work end to end', async ({ page }) => {
      // Empty state: conversion/clear/copy disabled cleanly
      assert.equal(await page.isDisabled('#btn-to-cyr'), true);
      assert.equal(await page.isDisabled('#btn-to-lat'), true);
      assert.equal(await page.isDisabled('#btn-clear'), true);
      assert.equal(await page.isDisabled('#btn-copy'), true);
      assert.equal(await page.locator('#btn-copy-hide').count(), 0);

      await page.click('#editor');
      await page.keyboard.type('privet mir');
      assert.equal(await page.inputValue('#editor'), 'привет мир');
      assert.equal(await page.isDisabled('#btn-clear'), false);
      assert.equal(await page.isDisabled('#btn-copy'), false);

      // Batch transform undo + redo via keyboard shortcuts
      await page.click('#btn-to-lat');
      assert.equal(await page.inputValue('#editor'), 'privet mir');
      await page.keyboard.press('Control+z');
      assert.equal(await page.inputValue('#editor'), 'привет мир');
      await page.keyboard.press('Control+y');
      assert.equal(await page.inputValue('#editor'), 'privet mir');

      // Clear shows 1-click Undo recovery pill
      await page.click('#btn-clear');
      assert.equal(await page.inputValue('#editor'), '');
      assert.equal(await page.isVisible('#btn-undo-clear'), true);
      await page.click('#btn-undo-clear');
      assert.equal(await page.inputValue('#editor'), 'privet mir');
      assert.equal(await page.isVisible('#btn-undo-clear'), false);

      // Typing after Clear dismisses Undo-Clear pill cleanly
      await page.click('#btn-clear');
      assert.equal(await page.isVisible('#btn-undo-clear'), true);
      await page.keyboard.type('da');
      assert.equal(await page.inputValue('#editor'), 'да');
      assert.equal(await page.isVisible('#btn-undo-clear'), false);
    });

    await testScenario('E2E-32', 'Keyboard language nav, raw-mode editor cues, and tray locale IPC work end to end', async ({ page }) => {
      // Initial tray locale IPC synced on boot
      const bootTray = await page.evaluate(() =>
        window.__STROKA_E2E__.ipcs.filter((i) => i.cmd === 'set_tray_locale').at(-1),
      );
      assert.equal(bootTray?.args?.quitLabel, 'Quit');

      // Keyboard navigation in #lang-menu: ArrowDown opens & navigates, Enter selects Hungarian
      await page.focus('#btn-lang');
      await page.keyboard.press('ArrowDown');
      assert.equal(await page.getAttribute('#btn-lang', 'aria-expanded'), 'true');
      await page.keyboard.press('ArrowDown');
      await page.keyboard.press('Enter');
      assert.equal(await page.evaluate(() => document.documentElement.lang), 'hu');
      assert.equal(await page.evaluate(() => document.activeElement?.id), 'btn-lang');

      const huTray = await page.evaluate(() =>
        window.__STROKA_E2E__.ipcs.filter((i) => i.cmd === 'set_tray_locale').at(-1),
      );
      assert.equal(huTray?.args?.quitLabel, 'Kilépés');

      // Raw Latin mode toggles dashed editor border and spellcheck=false
      await page.keyboard.press('F2');
      assert.equal(await page.$eval('#editor', (el) => el.classList.contains('is-raw')), true);
      assert.equal(await page.$eval('#editor', (el) => el.spellcheck), false);

      // Escape closes opened language menu and restores focus cleanly
      await page.focus('#btn-lang');
      await page.keyboard.press('ArrowDown');
      assert.equal(await page.getAttribute('#btn-lang', 'aria-expanded'), 'true');
      await page.keyboard.press('Escape');
      assert.equal(await page.getAttribute('#btn-lang', 'aria-expanded'), 'false');
      assert.equal(await page.evaluate(() => document.activeElement?.id), 'btn-lang');
    });

    await testScenario('E2E-33', 'Monochrome SVG titlebar icons, segmented mode control, and live selection counter', async ({ page }) => {
      assert.equal(await page.locator('.ui-window-controls > button.ui-btn-win svg').count(), 5);
      assert.equal(await page.locator('#mode-switch .ui-seg-btn').count(), 2);

      const boxOn = await page.locator('#mode-switch').boundingBox();
      await page.click('#btn-mode-latin');
      const boxOff = await page.locator('#mode-switch').boundingBox();
      assert.ok(boxOn && boxOff && Math.abs(boxOn.width - boxOff.width) < 0.5);
      assert.equal(await page.getAttribute('#btn-mode-latin', 'aria-pressed'), 'true');
      assert.equal(await page.getAttribute('#btn-mode-ru', 'aria-pressed'), 'false');

      await page.click('#editor');
      await page.keyboard.type('privet mir');
      assert.equal(await page.inputValue('#editor'), 'privet mir');
      assert.equal(await page.isVisible('#selection-stats'), false);

      await page.$eval('#editor', (el) => {
        el.focus();
        el.setSelectionRange(0, 6);
        el.dispatchEvent(new Event('select'));
      });
      assert.equal(await page.isVisible('#selection-stats'), true);
      assert.equal(await page.textContent('#selection-stats'), '· 6 selected');

      await page.$eval('#editor', (el) => {
        el.setSelectionRange(6, 6);
        el.dispatchEvent(new Event('select'));
      });
      assert.equal(await page.isVisible('#selection-stats'), false);
    });

    await testScenario('E2E-34', 'Clickable guide chips insert Cyrillic at caret and Dark/Light theme persists', async ({ page }) => {
      await page.click('#btn-hints');
      await page.click('#editor');
      await page.keyboard.type('boro');
      await page.locator('#cheatsheet .ui-chip-btn', { hasText: 'щ' }).click();
      assert.equal(await page.inputValue('#editor'), 'борощ');
      assert.equal(await page.evaluate(() => document.activeElement?.id), 'editor');

      // Toggle built-in Dark -> Light theme and verify background + reload persistence
      assert.equal(await page.evaluate(() => document.documentElement.dataset['theme'] ?? 'dark'), 'dark');
      await page.click('#btn-theme');
      assert.equal(await page.evaluate(() => document.documentElement.dataset['theme']), 'light');
      assert.equal(await page.locator('.app-shell').evaluate((el) => getComputedStyle(el).backgroundColor), 'rgb(244, 244, 246)');

      await page.reload();
      assert.equal(await page.evaluate(() => document.documentElement.dataset['theme']), 'light');
      assert.equal(await page.locator('.app-shell').evaluate((el) => getComputedStyle(el).backgroundColor), 'rgb(244, 244, 246)');
    });

    await testScenario(
      'E2E-35',
      'Global shortcut registration failure warns on hotkey badge and inside shortcuts modal',
      async ({ page }) => {
        assert.equal(await page.locator('#hotkey-badge').evaluate((el) => el.classList.contains('is-warn')), true);
        await page.click('#hotkey-badge');
        assert.equal(await page.isVisible('#shortcuts-warn'), true);
        assert.ok((await page.textContent('#shortcuts-warn'))?.includes('another app'));
      },
      { hotkeyBlocked: true },
    );

    const failed = results.filter((r) => r.status === 'FAIL');
    console.log(`\nBrowser E2E Summary: ${results.length - failed.length}/${results.length} passed, ${failed.length} failed.`);
    if (failed.length > 0) {
      process.exitCode = 1;
    }
  } finally {
    await browser?.close();
    await new Promise((resolve) => previewServer.httpServer.close(resolve));
  }
}

run().catch((err) => {
  console.error(err);
  process.exit(1);
});

