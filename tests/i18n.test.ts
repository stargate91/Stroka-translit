import { describe, expect, it } from 'vitest';

import { getLocale, setLocale, t } from '../src/i18n';

describe('i18n engine', () => {
  it('resolves static English UI strings', () => {
    setLocale('en');
    expect(getLocale()).toBe('en');
    expect(t('app.name')).toBe('Stroka');
    expect(t('toolbar.liveOn')).toBe('Auto Russian: ON');
    expect(t('actions.copyHide')).toBe('Copy & Hide');
  });

  it('interpolates template placeholders cleanly', () => {
    expect(
      t('footer.stats', {
        chars: 12,
        charLabel: t('footer.charMany'),
        words: 3,
        wordLabel: t('footer.wordMany'),
      }),
    ).toBe('12 characters · 3 words');
    expect(
      t('footer.stats', {
        chars: 1,
        charLabel: t('footer.charOne'),
        words: 1,
        wordLabel: t('footer.wordOne'),
      }),
    ).toBe('1 character · 1 word');
  });
});
