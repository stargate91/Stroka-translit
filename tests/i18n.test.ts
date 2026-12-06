import { afterEach, describe, expect, it } from 'vitest';

import { formatStats, getLocale, isLocaleCode, setLocale, t, tp } from '../src/i18n';

describe('i18n engine', () => {
  afterEach(() => {
    setLocale('en');
  });

  it('validates supported locale codes', () => {
    expect(isLocaleCode('en')).toBe(true);
    expect(isLocaleCode('hu')).toBe(true);
    expect(isLocaleCode('ru')).toBe(true);
    expect(isLocaleCode('de')).toBe(false);
    expect(isLocaleCode('')).toBe(false);
    expect(isLocaleCode(null)).toBe(false);
    expect(isLocaleCode(42)).toBe(false);
  });

  it('resolves static English UI strings and plurals', () => {
    setLocale('en');
    expect(getLocale()).toBe('en');
    expect(t('app.name')).toBe('Stroka');
    expect(t('toolbar.liveOn')).toBe('Auto Russian: ON');
    expect(t('actions.copyHide')).toBe('Copy & Hide');
    expect(tp('footer.chars', 1)).toBe('1 character');
    expect(tp('footer.chars', 2)).toBe('2 characters');
    expect(formatStats(0, 0)).toBe('0 characters · 0 words');
    expect(formatStats(1, 1)).toBe('1 character · 1 word');
    expect(formatStats(12, 3)).toBe('12 characters · 3 words');
  });

  it('resolves Hungarian strings and invariable plural stats', () => {
    setLocale('hu');
    expect(getLocale()).toBe('hu');
    expect(t('toolbar.liveOn')).toBe('Auto orosz: BE');
    expect(t('actions.copyHide')).toBe('Másolás & Elrejtés');
    expect(formatStats(0, 0)).toBe('0 karakter · 0 szó');
    expect(formatStats(1, 1)).toBe('1 karakter · 1 szó');
    expect(formatStats(4, 1)).toBe('4 karakter · 1 szó');
    expect(formatStats(12, 3)).toBe('12 karakter · 3 szó');
  });

  it('resolves Russian strings with CLDR 3-way plural forms', () => {
    setLocale('ru');
    expect(getLocale()).toBe('ru');
    expect(t('toolbar.liveOn')).toBe('Авто-русский: ВКЛ');
    expect(t('actions.copyHide')).toBe('Копировать и скрыть');
    expect(formatStats(0, 0)).toBe('0 символов · 0 слов');
    expect(formatStats(1, 1)).toBe('1 символ · 1 слово');
    expect(formatStats(2, 3)).toBe('2 символа · 3 слова');
    expect(formatStats(4, 1)).toBe('4 символа · 1 слово');
    expect(formatStats(5, 11)).toBe('5 символов · 11 слов');
    expect(formatStats(21, 22)).toBe('21 символ · 22 слова');
    expect(formatStats(25, 114)).toBe('25 символов · 114 слов');
  });
});
