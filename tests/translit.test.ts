import { describe, expect, it } from 'vitest';

import { applyLiveTranslit, cyrillicToLatin, latinToCyrillic } from '../src/translit';

function typeSequence(seq: string): string {
  let value = '';
  let cursor = 0;
  for (const ch of seq) {
    const nextValue = value.slice(0, cursor) + ch + value.slice(cursor);
    const res = applyLiveTranslit(value, nextValue, cursor + 1);
    value = res.value;
    cursor = res.cursor;
  }
  return value;
}

describe('translit engine (translit.ru Основной exact parity)', () => {
  it('converts full words live character-by-character', () => {
    expect(typeSequence('privet')).toBe('привет');
    expect(typeSequence('spasibo')).toBe('спасибо');
    expect(typeSequence('horosho')).toBe('хорошо');
    expect(typeSequence("zhizn'")).toBe('жизнь');
    expect(typeSequence('borshh')).toBe('борщ');
    expect(typeSequence('ja ljublju')).toBe('я люблю');
    expect(typeSequence('jozhik')).toBe('ёжик');
    expect(typeSequence('pod#ezd')).toBe('подъезд');
    expect(typeSequence('podtvzezd')).toBe('подъезд');
    expect(typeSequence('ex eh ye')).toBe('ех ех ые');
    expect(typeSequence('ä ö ü q w')).toBe('э ё ю я щ');
  });

  it('supports translit.ru signs, doubled uppercase signs, and + escape', () => {
    expect(typeSequence("mjz '' ##")).toBe('ь Ь Ъ');
    expect(typeSequence('j+o s+h')).toBe('йо сх');
  });

  it('preserves uppercase and title case during live typing', () => {
    expect(typeSequence('Privet')).toBe('Привет');
    expect(typeSequence('Zdravstvuj')).toBe('Здравствуй');
    expect(typeSequence('Shhuka')).toBe('Щука');
    expect(typeSequence('SHH')).toBe('Щ');
    expect(typeSequence('Ja')).toBe('Я');
    expect(typeSequence('Tvz Mjz')).toBe('Ъ Ь');
  });

  it('supports mid-text insertion with accurate cursor tracking', () => {
    const next = 'при' + 'v' + 'ет';
    const res = applyLiveTranslit('приет', next, 4);
    expect(res.value).toBe('привет');
    expect(res.cursor).toBe(4);

    const res2 = applyLiveTranslit('смир', 'сhмир', 2);
    expect(res2.value).toBe('шмир');
    expect(res2.cursor).toBe(1);
  });

  it('handles deletions without modifying surrounding text', () => {
    const res = applyLiveTranslit('привет', 'приве', 5);
    expect(res.value).toBe('приве');
    expect(res.cursor).toBe(5);
  });

  it('converts batch Latin and Cyrillic with lossless round-trip parity', () => {
    const cyr = 'Съешь ещё этих мягких французских булок! ЪЬЭЮЯЁЩ';
    const lat = cyrillicToLatin(cyr);
    expect(lat).toBe("S#esh' eshhjo jetih mjagkih francuzskih bulok! ##''JeJuJaJoShh");
    expect(latinToCyrillic(lat)).toBe(cyr);
    expect(latinToCyrillic('w q x ex eh')).toBe('щ я х ех ех');
  });
});
