import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';

import { isTauriRuntime, logError, logWarn } from './logger';

async function callTauri<T>(context: string, fn: () => Promise<T>, fallback: T): Promise<T> {
  if (!isTauriRuntime()) {
    return fallback;
  }
  try {
    return await fn();
  } catch (err) {
    logError('platform', `${context} failed`, err);
    return fallback;
  }
}

async function invokeTauri(context: string, fn: () => Promise<void>): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  try {
    await fn();
  } catch (err) {
    logError('platform', `${context} failed`, err);
  }
}

/**
 * Copy text using Tauri clipboard plugin, falling back to the Web Clipboard API on failure.
 */
export async function copyTextToClipboard(text: string): Promise<void> {
  if (isTauriRuntime()) {
    try {
      await writeText(text);
      return;
    } catch (err) {
      logWarn('clipboard', 'Tauri clipboard plugin failed, trying browser Clipboard API', err);
    }
  }
  try {
    await navigator.clipboard.writeText(text);
  } catch (err) {
    logError('clipboard', 'Clipboard write failed', err);
    throw err;
  }
}

export async function hideMainWindow(): Promise<void> {
  await invokeTauri('hide_main_window', () => invoke('hide_main_window'));
}

export async function minimizeMainWindow(): Promise<void> {
  await invokeTauri('window.minimize', () => getCurrentWindow().minimize());
}

export async function toggleMaximizeMainWindow(): Promise<boolean> {
  return callTauri(
    'window.toggleMaximize',
    async () => {
      const win = getCurrentWindow();
      await win.toggleMaximize();
      return win.isMaximized();
    },
    false,
  );
}

export async function isMainWindowMaximized(): Promise<boolean> {
  return callTauri('window.isMaximized', () => getCurrentWindow().isMaximized(), false);
}

export async function setAlwaysOnTop(enabled: boolean): Promise<void> {
  await invokeTauri(`set_always_on_top(${String(enabled)})`, () =>
    invoke('set_always_on_top', { enabled }),
  );
}

export interface TrayLocalePayload {
  tooltip: string;
  toggleLabel: string;
  quitLabel: string;
  windowTitle: string;
}

export async function setTrayLocale(payload: TrayLocalePayload): Promise<void> {
  await invokeTauri('set_tray_locale', () => invoke('set_tray_locale', { ...payload }));
}

export async function beginWindowDrag(): Promise<void> {
  await invokeTauri('begin_window_drag', () => invoke('begin_window_drag'));
}

export async function stepWindowDrag(): Promise<void> {
  await invokeTauri('step_window_drag', () => invoke('step_window_drag'));
}

export async function endWindowDrag(): Promise<void> {
  await invokeTauri('end_window_drag', () => invoke('end_window_drag'));
}

export async function readUserTheme(): Promise<string | null> {
  return callTauri('read_user_theme', () => invoke<string | null>('read_user_theme'), null);
}

export async function isGlobalShortcutActive(): Promise<boolean> {
  return callTauri(
    'is_global_shortcut_active',
    async () => {
      const result = await invoke<boolean | null>('is_global_shortcut_active');
      return result ?? true;
    },
    true,
  );
}

export function onThemeChange(handler: () => void): void {
  if (!isTauriRuntime()) {
    return;
  }
  void listen('theme-changed', () => {
    handler();
  }).catch((err: unknown) => {
    logError('platform', 'Failed to subscribe to theme-changed event', err);
  });
}

export function onWindowFocusRequest(handler: () => void): void {
  if (!isTauriRuntime()) {
    return;
  }
  void listen('focus-editor', () => {
    handler();
  }).catch((err: unknown) => {
    logError('platform', 'Failed to subscribe to focus-editor event', err);
  });
}
