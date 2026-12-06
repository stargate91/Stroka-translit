import { logWarn } from '../logger';
import en from './locales/en.json';
import hu from './locales/hu.json';
import ru from './locales/ru.json';

type PluralTable = {
  other: string;
} & Partial<Record<Intl.LDMLPluralRule, string>>;

type NormalizeLocaleShape<T> = T extends string
  ? string
  : T extends { other: string }
    ? PluralTable
    : { [K in keyof T]: NormalizeLocaleShape<T[K]> };

type TranslationDictionary = NormalizeLocaleShape<typeof en>;

type NestedKeys<T> = T extends string | { other: string }
  ? never
  : {
      [K in keyof T & string]: T[K] extends string
        ? K
        : T[K] extends { other: string }
          ? never
          : `${K}.${NestedKeys<T[K]>}`;
    }[keyof T & string];

type NestedPluralKeys<T> = T extends string | { other: string }
  ? never
  : {
      [K in keyof T & string]: T[K] extends { other: string }
        ? K
        : T[K] extends string
          ? never
          : `${K}.${NestedPluralKeys<T[K]>}`;
    }[keyof T & string];

export type TranslationKey = NestedKeys<typeof en>;
export type PluralKey = NestedPluralKeys<typeof en>;
export type LocaleCode = 'en' | 'hu' | 'ru';

export interface LocaleOption {
  code: LocaleCode;
  shortLabel: string;
  nativeName: string;
}

export const SUPPORTED_LOCALES: readonly LocaleOption[] = [
  { code: 'en', shortLabel: 'EN', nativeName: 'English' },
  { code: 'hu', shortLabel: 'HU', nativeName: 'Magyar' },
  { code: 'ru', shortLabel: 'RU', nativeName: 'Русский' },
];

const LOCALES: Record<LocaleCode, TranslationDictionary> = {
  en,
  hu,
  ru,
};

const PLURAL_RULES: Record<LocaleCode, Intl.PluralRules> = {
  en: new Intl.PluralRules('en'),
  hu: new Intl.PluralRules('hu'),
  ru: new Intl.PluralRules('ru'),
};

const NUMBER_FORMATS: Record<LocaleCode, Intl.NumberFormat> = {
  en: new Intl.NumberFormat('en'),
  hu: new Intl.NumberFormat('hu'),
  ru: new Intl.NumberFormat('ru'),
};

let activeLocale: LocaleCode = 'en';

function resolveNode(dict: TranslationDictionary, key: string): unknown {
  let current: unknown = dict;
  for (const segment of key.split('.')) {
    if (typeof current !== 'object' || current === null) {
      return undefined;
    }
    current = Reflect.get(current, segment);
  }
  return current;
}

function resolveString(dict: TranslationDictionary, key: string): string | undefined {
  const node = resolveNode(dict, key);
  return typeof node === 'string' ? node : undefined;
}

function isPluralTable(node: unknown): node is PluralTable {
  return (
    typeof node === 'object' &&
    node !== null &&
    typeof Reflect.get(node, 'other') === 'string'
  );
}

function resolvePluralTable(dict: TranslationDictionary, key: string): PluralTable | undefined {
  const node = resolveNode(dict, key);
  return isPluralTable(node) ? node : undefined;
}

function interpolate(
  template: string,
  params?: Readonly<Record<string, string | number>>,
): string {
  if (!params) {
    return template;
  }
  return template.replace(/\{\{(\w+)\}\}/g, (match, name: string) => {
    const val = params[name];
    return val === undefined ? match : String(val);
  });
}

export function isLocaleCode(raw: unknown): raw is LocaleCode {
  return raw === 'en' || raw === 'hu' || raw === 'ru';
}

export function getLocale(): LocaleCode {
  return activeLocale;
}

export function setLocale(locale: LocaleCode): void {
  activeLocale = locale;
}

export function t(
  key: TranslationKey,
  params?: Readonly<Record<string, string | number>>,
): string {
  const dict = LOCALES[activeLocale];
  const resolved = resolveString(dict, key) ?? resolveString(LOCALES.en, key);
  if (resolved === undefined) {
    logWarn('i18n', `Missing translation key: ${key}`);
  }
  return interpolate(resolved ?? key, params);
}

export function formatNumber(count: number): string {
  return NUMBER_FORMATS[activeLocale].format(count);
}

/**
 * Resolve a CLDR pluralized string (`one`, `few`, `many`, `other`) via `Intl.PluralRules`.
 */
export function tp(
  key: PluralKey,
  count: number,
  params?: Readonly<Record<string, string | number>>,
): string {
  const dict = LOCALES[activeLocale];
  const table = resolvePluralTable(dict, key) ?? resolvePluralTable(LOCALES.en, key);
  if (!table) {
    logWarn('i18n', `Missing plural translation key: ${key}`);
    return formatNumber(count);
  }
  const category = PLURAL_RULES[activeLocale].select(count);
  const template = table[category] ?? table.other;
  return interpolate(template, { ...params, count: formatNumber(count) });
}

/**
 * Format localized character and word counters using active locale pluralization rules.
 */
export function formatStats(chars: number, words: number): string {
  return t('footer.stats', {
    charsPart: tp('footer.chars', chars),
    wordsPart: tp('footer.words', words),
  });
}

/**
 * Format the active editor selection character count for the status bar.
 */
export function formatSelection(selectedChars: number): string {
  return t('footer.selected', { count: formatNumber(selectedChars) });
}
