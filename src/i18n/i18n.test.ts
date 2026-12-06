import { describe, expect, it } from 'vitest';

import { getLocale, setLocale, t } from './index';

describe('i18n engine', () => {
  it('resolves static English UI strings', () => {
    setLocale('en');
    expect(getLocale()).toBe('en');
    expect(t('app.name')).toBe('Stroka');
    expect(t('toolbar.liveOn')).toBe('Auto Russian: ON');
    expect(t('actions.copyHide')).toBe('Copy & Hide');
  });

  it('interpolates template placeholders cleanly', () => {
    expect(t('footer.stats', { chars: 12, words: 3 })).toBe('12 characters · 3 words');
  });
});
