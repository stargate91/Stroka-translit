import { isLocaleCode, type LocaleCode } from './i18n';
import { logWarn } from './logger';

type ThemeMode = 'dark' | 'light';

export interface AppPrefs {
  liveEnabled: boolean;
  showKeyboard: boolean;
  showHints: boolean;
  alwaysOnTop: boolean;
  locale: LocaleCode;
  theme: ThemeMode;
}

export interface KeyValueStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

const PREFS_KEY = 'stroka_prefs_v1';
const LEGACY_PREFS_KEY = 'translit_ru_prefs_v1';

const DEFAULT_PREFS: AppPrefs = {
  liveEnabled: true,
  showKeyboard: false,
  showHints: false,
  alwaysOnTop: false,
  locale: 'en',
  theme: 'dark',
};

function isThemeMode(raw: unknown): raw is ThemeMode {
  return raw === 'dark' || raw === 'light';
}

function getDefaultStorage(): KeyValueStorage | null {
  try {
    return typeof localStorage !== 'undefined' ? localStorage : null;
  } catch (err) {
    logWarn('prefs', 'localStorage is unavailable', err);
    return null;
  }
}

/**
 * Load persisted UI preferences, migrating from legacy key if present.
 */
export function loadPrefs(storage: KeyValueStorage | null = getDefaultStorage()): AppPrefs {
  if (!storage) {
    return { ...DEFAULT_PREFS };
  }
  try {
    const raw = storage.getItem(PREFS_KEY) ?? storage.getItem(LEGACY_PREFS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<AppPrefs>;
      return {
        liveEnabled: parsed.liveEnabled ?? DEFAULT_PREFS.liveEnabled,
        showKeyboard: parsed.showKeyboard ?? DEFAULT_PREFS.showKeyboard,
        showHints: parsed.showHints ?? DEFAULT_PREFS.showHints,
        alwaysOnTop: parsed.alwaysOnTop ?? DEFAULT_PREFS.alwaysOnTop,
        locale: isLocaleCode(parsed.locale) ? parsed.locale : DEFAULT_PREFS.locale,
        theme: isThemeMode(parsed.theme) ? parsed.theme : DEFAULT_PREFS.theme,
      };
    }
  } catch (err) {
    logWarn('prefs', 'Failed to load stored preferences; falling back to defaults', err);
  }
  return { ...DEFAULT_PREFS };
}

/**
 * Persist UI preferences cleanly without throwing on restricted storage environments.
 */
export function savePrefs(
  prefs: AppPrefs,
  storage: KeyValueStorage | null = getDefaultStorage(),
): void {
  if (!storage) {
    return;
  }
  try {
    storage.setItem(PREFS_KEY, JSON.stringify(prefs));
  } catch (err) {
    logWarn('prefs', 'Failed to persist preferences', err);
  }
}

