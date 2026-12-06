import { logWarn } from '../logger';
import en from './locales/en.json';

type TranslationDictionary = typeof en;

type NestedKeys<T> = T extends string
  ? never
  : {
      [K in keyof T & string]: T[K] extends string ? K : `${K}.${NestedKeys<T[K]>}`;
    }[keyof T & string];

export type TranslationKey = NestedKeys<TranslationDictionary>;
export type LocaleCode = 'en';

const LOCALES: Record<LocaleCode, TranslationDictionary> = {
  en,
};

let activeLocale: LocaleCode = 'en';

function resolvePath(dict: TranslationDictionary, key: string): string | undefined {
  let current: unknown = dict;
  for (const segment of key.split('.')) {
    if (typeof current !== 'object' || current === null) {
      return undefined;
    }
    current = Reflect.get(current, segment);
  }
  return typeof current === 'string' ? current : undefined;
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
  const resolved = resolvePath(dict, key) ?? resolvePath(LOCALES.en, key);
  if (resolved === undefined) {
    logWarn('i18n', `Missing translation key: ${key}`);
  }
  const template = resolved ?? key;
  if (!params) {
    return template;
  }
  return template.replace(/\{\{(\w+)\}\}/g, (match, name: string) => {
    const val = params[name];
    return val === undefined ? match : String(val);
  });
}
