import { describe, expect, it } from 'vitest';

import { applyLiveTranslit, cyrillicToLatin, latinToCyrillic } from './translit';

function typeSequence(seq: string, preset: 'standard' | 'phonetic' = 'standard'): string {
  let value = '';
  let cursor = 0;
  for (const ch of seq) {
    const nextValue = value.slice(0, cursor) + ch + value.slice(cursor);
    const res = applyLiveTranslit(value, nextValue, cursor + 1, preset);
    value = res.value;
    cursor = res.cursor;
  }
  return value;
}

describe('translit engine', () => {
  it('converts full words live character-by-character', () => {
    expect(typeSequence('privet')).toBe('привет');
    expect(typeSequence('spasibo')).toBe('спасибо');
    expect(typeSequence('khorosho')).toBe('хорошо');
    expect(typeSequence('zhizn\'')).toBe('жизнь');
    expect(typeSequence('borshch')).toBe('борщ');
    expect(typeSequence('ya lyublyu')).toBe('я люблю');
    expect(typeSequence('jozhik')).toBe('ёжик');
    expect(typeSequence('pod\'\'ezd')).toBe('подъезд');
    expect(typeSequence('pod#ezd')).toBe('подъезд');
  });

  it('preserves uppercase and title case during live typing', () => {
    expect(typeSequence('Privet')).toBe('Привет');
    expect(typeSequence('Zdravstvuj')).toBe('Здравствуй');
    expect(typeSequence('Shchuka')).toBe('Щука');
    expect(typeSequence('SHCH')).toBe('Щ');
    expect(typeSequence('Ya')).toBe('Я');
  });

  it('supports mid-text insertion with accurate cursor tracking', () => {
    // Existing: "приет", cursor after "при" (index 3), insert "v" -> "привет", cursor 4
    const next = 'при' + 'v' + 'ет';
    const res = applyLiveTranslit('приет', next, 4, 'standard');
    expect(res.value).toBe('привет');
    expect(res.cursor).toBe(4);

    // Existing: "смир", cursor after "с" (1), insert "h" -> "шмир", cursor 1
    const res2 = applyLiveTranslit('смир', 'сhмир', 2, 'standard');
    expect(res2.value).toBe('шмир');
    expect(res2.cursor).toBe(1);
  });

  it('handles deletions without modifying surrounding text', () => {
    const res = applyLiveTranslit('привет', 'приве', 5, 'standard');
    expect(res.value).toBe('приве');
    expect(res.cursor).toBe(5);
  });

  it('supports standard vs phonetic presets', () => {
    expect(latinToCyrillic('w q x', 'standard')).toBe('щ я х');
    expect(latinToCyrillic('w q x', 'phonetic')).toBe('в к кс');
  });

  it('converts Cyrillic back to Latin cleanly', () => {
    expect(cyrillicToLatin('Привет, борщ и подъезд!')).toBe("Privet, borshch i pod#ezd!");
  });
});

