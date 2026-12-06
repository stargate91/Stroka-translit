import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';

/**
 * Copy text using Tauri clipboard plugin, falling back to the Web Clipboard API in browser preview.
 */
export async function copyTextToClipboard(text: string): Promise<void> {
  try {
    await writeText(text);
  } catch {
    await navigator.clipboard.writeText(text);
  }
}

export async function hideMainWindow(): Promise<void> {
  try {
    await invoke('hide_main_window');
  } catch {
    // Browser preview no-op
  }
}

export async function minimizeMainWindow(): Promise<void> {
  try {
    await getCurrentWindow().minimize();
  } catch {
    // Browser preview no-op
  }
}

export async function toggleMaximizeMainWindow(): Promise<boolean> {
  try {
    const win = getCurrentWindow();
    await win.toggleMaximize();
    return await win.isMaximized();
  } catch {
    return false;
  }
}

export async function isMainWindowMaximized(): Promise<boolean> {
  try {
    return await getCurrentWindow().isMaximized();
  } catch {
    return false;
  }
}

export async function setAlwaysOnTop(enabled: boolean): Promise<void> {
  try {
    await invoke('set_always_on_top', { enabled });
  } catch {
    // Browser preview no-op
  }
}

export function onWindowFocusRequest(handler: () => void): void {
  void listen('focus-editor', () => {
    handler();
  }).catch(() => {
    // Browser preview no-op
  });
}

