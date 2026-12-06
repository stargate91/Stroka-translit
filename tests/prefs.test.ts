import { describe, expect, it } from 'vitest';

import { type KeyValueStorage, loadPrefs, savePrefs } from '../src/prefs';

function createMemoryStorage(initial: Record<string, string> = {}): KeyValueStorage {
  const map = new Map<string, string>(Object.entries(initial));
  return {
    getItem(key: string): string | null {
      return map.get(key) ?? null;
    },
    setItem(key: string, value: string): void {
      map.set(key, value);
    },
  };
}

describe('prefs persistence', () => {
  it('returns defaults when storage is empty or corrupt', () => {
    expect(loadPrefs(createMemoryStorage())).toEqual({
      liveEnabled: true,
      showKeyboard: false,
      showHints: false,
      alwaysOnTop: false,
      locale: 'en',
      theme: 'dark',
    });

    expect(loadPrefs(createMemoryStorage({ stroka_prefs_v1: '{bad-json' }))).toEqual({
      liveEnabled: true,
      showKeyboard: false,
      showHints: false,
      alwaysOnTop: false,
      locale: 'en',
      theme: 'dark',
    });

    expect(
      loadPrefs(createMemoryStorage({ stroka_prefs_v1: JSON.stringify({ locale: 'fr', theme: 'neon' }) })),
    ).toEqual({
      liveEnabled: true,
      showKeyboard: false,
      showHints: false,
      alwaysOnTop: false,
      locale: 'en',
      theme: 'dark',
    });
  });

  it('migrates legacy translit_ru_prefs_v1 entries and persists updates', () => {
    const storage = createMemoryStorage({
      translit_ru_prefs_v1: JSON.stringify({ liveEnabled: false, alwaysOnTop: true }),
    });

    const loaded = loadPrefs(storage);
    expect(loaded).toEqual({
      liveEnabled: false,
      showKeyboard: false,
      showHints: false,
      alwaysOnTop: true,
      locale: 'en',
      theme: 'dark',
    });

    savePrefs({ ...loaded, showHints: true, locale: 'ru', theme: 'light' }, storage);
    expect(loadPrefs(storage).showHints).toBe(true);
    expect(loadPrefs(storage).locale).toBe('ru');
    expect(loadPrefs(storage).theme).toBe('light');
  });
});

