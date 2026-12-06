interface SuffixReplacement {
  prefix: string;
  out: string;
}

const SUFFIX_RULES: Readonly<Record<string, readonly SuffixReplacement[]>> = {
  a: [
    { prefix: 'й+', out: 'йа' },
    { prefix: 'ы+', out: 'ыа' },
    { prefix: 'Й+', out: 'Йа' },
    { prefix: 'Ы+', out: 'Ыа' },
    { prefix: 'й', out: 'я' },
    { prefix: 'ы', out: 'я' },
    { prefix: 'Й', out: 'Я' },
    { prefix: 'Ы', out: 'Я' },
    { prefix: '', out: 'а' },
  ],
  A: [
    { prefix: 'Й+', out: 'ЙА' },
    { prefix: 'Ы+', out: 'ЫА' },
    { prefix: 'Й', out: 'Я' },
    { prefix: 'Ы', out: 'Я' },
    { prefix: '', out: 'А' },
  ],
  b: [{ prefix: '', out: 'б' }],
  B: [{ prefix: '', out: 'Б' }],
  v: [{ prefix: '', out: 'в' }],
  V: [{ prefix: '', out: 'В' }],
  g: [{ prefix: '', out: 'г' }],
  G: [{ prefix: '', out: 'Г' }],
  d: [{ prefix: '', out: 'д' }],
  D: [{ prefix: '', out: 'Д' }],
  e: [
    { prefix: 'й+', out: 'йе' },
    { prefix: 'Й+', out: 'Йе' },
    { prefix: 'й', out: 'э' },
    { prefix: 'Й', out: 'Э' },
    { prefix: '', out: 'е' },
  ],
  E: [
    { prefix: 'Й+', out: 'ЙЕ' },
    { prefix: 'Й', out: 'Э' },
    { prefix: '', out: 'Е' },
  ],
  o: [
    { prefix: 'й+', out: 'йо' },
    { prefix: 'ы+', out: 'ыо' },
    { prefix: 'Й+', out: 'Йо' },
    { prefix: 'Ы+', out: 'Ыо' },
    { prefix: 'й', out: 'ё' },
    { prefix: 'ы', out: 'ё' },
    { prefix: 'Й', out: 'Ё' },
    { prefix: 'Ы', out: 'Ё' },
    { prefix: '', out: 'о' },
  ],
  O: [
    { prefix: 'Й+', out: 'ЙО' },
    { prefix: 'Ы+', out: 'ЫО' },
    { prefix: 'Й', out: 'Ё' },
    { prefix: 'Ы', out: 'Ё' },
    { prefix: '', out: 'О' },
  ],
  ö: [{ prefix: '', out: 'ё' }],
  Ö: [{ prefix: '', out: 'Ё' }],
  h: [
    { prefix: 'сх+', out: 'схх' },
    { prefix: 'Сх+', out: 'Схх' },
    { prefix: 'сх', out: 'щ' },
    { prefix: 'Сх', out: 'Щ' },
    { prefix: 'з+', out: 'зх' },
    { prefix: 'ц+', out: 'цх' },
    { prefix: 'с+', out: 'сх' },
    { prefix: 'ш+', out: 'шх' },
    { prefix: 'З+', out: 'Зх' },
    { prefix: 'Ц+', out: 'Цх' },
    { prefix: 'С+', out: 'Сх' },
    { prefix: 'Ш+', out: 'Шх' },
    { prefix: 'з', out: 'ж' },
    { prefix: 'ц', out: 'ч' },
    { prefix: 'с', out: 'ш' },
    { prefix: 'ш', out: 'щ' },
    { prefix: 'З', out: 'Ж' },
    { prefix: 'Ц', out: 'Ч' },
    { prefix: 'С', out: 'Ш' },
    { prefix: 'Ш', out: 'Щ' },
    { prefix: '', out: 'х' },
  ],
  H: [
    { prefix: 'СХ+', out: 'СХХ' },
    { prefix: 'СХ', out: 'Щ' },
    { prefix: 'З+', out: 'ЗХ' },
    { prefix: 'Ц+', out: 'ЦХ' },
    { prefix: 'С+', out: 'СХ' },
    { prefix: 'Ш+', out: 'ШХ' },
    { prefix: 'З', out: 'Ж' },
    { prefix: 'Ц', out: 'Ч' },
    { prefix: 'С', out: 'Ш' },
    { prefix: 'Ш', out: 'Щ' },
    { prefix: '', out: 'Х' },
  ],
  z: [
    { prefix: 'тв+', out: 'твз' },
    { prefix: 'мй+', out: 'мйз' },
    { prefix: 'Тв+', out: 'Твз' },
    { prefix: 'Мй+', out: 'Мйз' },
    { prefix: 'тв', out: 'ъ' },
    { prefix: 'мй', out: 'ь' },
    { prefix: 'Тв', out: 'Ъ' },
    { prefix: 'Мй', out: 'Ь' },
    { prefix: '', out: 'з' },
  ],
  Z: [
    { prefix: 'ТВ+', out: 'ТВЗ' },
    { prefix: 'МЙ+', out: 'МЙЗ' },
    { prefix: 'ТВ', out: 'Ъ' },
    { prefix: 'МЙ', out: 'Ь' },
    { prefix: '', out: 'З' },
  ],
  i: [{ prefix: '', out: 'и' }],
  I: [{ prefix: '', out: 'И' }],
  j: [{ prefix: '', out: 'й' }],
  J: [{ prefix: '', out: 'Й' }],
  k: [{ prefix: '', out: 'к' }],
  K: [{ prefix: '', out: 'К' }],
  l: [{ prefix: '', out: 'л' }],
  L: [{ prefix: '', out: 'Л' }],
  m: [{ prefix: '', out: 'м' }],
  M: [{ prefix: '', out: 'М' }],
  n: [{ prefix: '', out: 'н' }],
  N: [{ prefix: '', out: 'Н' }],
  p: [{ prefix: '', out: 'п' }],
  P: [{ prefix: '', out: 'П' }],
  r: [{ prefix: '', out: 'р' }],
  R: [{ prefix: '', out: 'Р' }],
  s: [{ prefix: '', out: 'с' }],
  S: [{ prefix: '', out: 'С' }],
  t: [{ prefix: '', out: 'т' }],
  T: [{ prefix: '', out: 'Т' }],
  u: [
    { prefix: 'й+', out: 'йу' },
    { prefix: 'ы+', out: 'ыу' },
    { prefix: 'Й+', out: 'Йу' },
    { prefix: 'Ы+', out: 'Ыу' },
    { prefix: 'й', out: 'ю' },
    { prefix: 'ы', out: 'ю' },
    { prefix: 'Й', out: 'Ю' },
    { prefix: 'Ы', out: 'Ю' },
    { prefix: '', out: 'у' },
  ],
  U: [
    { prefix: 'Й+', out: 'ЙУ' },
    { prefix: 'Ы+', out: 'ЫУ' },
    { prefix: 'Й', out: 'Ю' },
    { prefix: 'Ы', out: 'Ю' },
    { prefix: '', out: 'У' },
  ],
  f: [{ prefix: '', out: 'ф' }],
  F: [{ prefix: '', out: 'Ф' }],
  x: [{ prefix: '', out: 'х' }],
  X: [{ prefix: '', out: 'Х' }],
  c: [{ prefix: '', out: 'ц' }],
  C: [{ prefix: '', out: 'Ц' }],
  w: [{ prefix: '', out: 'щ' }],
  W: [{ prefix: '', out: 'Щ' }],
  '#': [
    { prefix: 'ъ+', out: 'ъъ' },
    { prefix: 'ъ', out: 'Ъ' },
    { prefix: '', out: 'ъ' },
  ],
  y: [{ prefix: '', out: 'ы' }],
  Y: [{ prefix: '', out: 'Ы' }],
  "'": [
    { prefix: 'ь+', out: 'ьь' },
    { prefix: 'ь', out: 'Ь' },
    { prefix: '', out: 'ь' },
  ],
  ä: [{ prefix: '', out: 'э' }],
  Ä: [{ prefix: '', out: 'Э' }],
  ü: [{ prefix: '', out: 'ю' }],
  Ü: [{ prefix: '', out: 'Ю' }],
  q: [{ prefix: '', out: 'я' }],
  Q: [{ prefix: '', out: 'Я' }],
};

const CYR_TO_LAT: Readonly<Record<string, string>> = {
  а: 'a', А: 'A',
  б: 'b', Б: 'B',
  в: 'v', В: 'V',
  г: 'g', Г: 'G',
  д: 'd', Д: 'D',
  е: 'e', Е: 'E',
  ё: 'jo', Ё: 'Jo',
  ж: 'zh', Ж: 'Zh',
  з: 'z', З: 'Z',
  и: 'i', И: 'I',
  й: 'j', Й: 'J',
  к: 'k', К: 'K',
  л: 'l', Л: 'L',
  м: 'm', М: 'M',
  н: 'n', Н: 'N',
  о: 'o', О: 'O',
  п: 'p', П: 'P',
  р: 'r', Р: 'R',
  с: 's', С: 'S',
  т: 't', Т: 'T',
  у: 'u', У: 'U',
  ф: 'f', Ф: 'F',
  х: 'h', Х: 'H',
  ц: 'c', Ц: 'C',
  ч: 'ch', Ч: 'Ch',
  ш: 'sh', Ш: 'Sh',
  щ: 'shh', Щ: 'Shh',
  ъ: '#', Ъ: '##',
  ы: 'y', Ы: 'Y',
  ь: "'", Ь: "''",
  э: 'je', Э: 'Je',
  ю: 'ju', Ю: 'Ju',
  я: 'ja', Я: 'Ja',
};

const CYR_TO_LAT_RE = /[а-яА-ЯёЁ]/g;

function stepChar(acc: string, ch: string): string {
  const rules = SUFFIX_RULES[ch];
  if (!rules) {
    return acc + ch;
  }
  for (const { prefix, out } of rules) {
    if (!prefix) {
      return acc + out;
    }
    if (acc.endsWith(prefix)) {
      return acc.slice(0, acc.length - prefix.length) + out;
    }
  }
  return acc + ch;
}

/**
 * Convert an entire Latin string to Cyrillic following translit.ru ("Основной") rules in O(N).
 */
export function latinToCyrillic(input: string): string {
  let out = '';
  for (const ch of input) {
    out = stepChar(out, ch);
  }
  return out;
}

/**
 * Convert Cyrillic text back into translit.ru ("Основной") Latin transliteration in a single O(N) pass.
 */
export function cyrillicToLatin(input: string): string {
  return input.replace(CYR_TO_LAT_RE, (ch) => CYR_TO_LAT[ch] ?? ch);
}

export interface LiveTranslitResult {
  value: string;
  cursor: number;
}

/**
 * Apply translit.ru incremental transliteration only to newly inserted characters before `cursorPos`,
 * preserving exact caret position and bounded 3-character lookbehind for combos (`shh`, `tvz`, `mjz`, `j+o`).
 */
export function applyLiveTranslit(
  prevValue: string,
  nextValue: string,
  cursorPos: number,
): LiveTranslitResult {
  let prefixLen = 0;
  const maxPrefix = Math.min(prevValue.length, nextValue.length);
  while (prefixLen < maxPrefix && prevValue[prefixLen] === nextValue[prefixLen]) {
    prefixLen += 1;
  }

  let suffixLen = 0;
  const maxSuffix = Math.min(prevValue.length - prefixLen, nextValue.length - prefixLen);
  while (
    suffixLen < maxSuffix &&
    prevValue[prevValue.length - 1 - suffixLen] === nextValue[nextValue.length - 1 - suffixLen]
  ) {
    suffixLen += 1;
  }

  const inserted = nextValue.slice(prefixLen, nextValue.length - suffixLen);
  if (!inserted || cursorPos < prefixLen) {
    return { value: nextValue, cursor: cursorPos };
  }

  // Up to 3 chars lookbehind covers `сх+h`, `тв+z`, `мй+z` without re-scanning the entire buffer.
  const lookbackStart = Math.max(0, prefixLen - 3);
  const prefixKeep = nextValue.slice(0, lookbackStart);
  let tail = nextValue.slice(lookbackStart, prefixLen);
  const after = nextValue.slice(prefixLen + inserted.length);

  for (const ch of inserted) {
    tail = stepChar(tail, ch);
  }

  const finalValue = prefixKeep + tail + after;
  const finalCursor = prefixKeep.length + tail.length;
  return { value: finalValue, cursor: finalCursor };
}

export const MAPPING_HINTS: readonly { lat: string; cyr: string }[] = [
  { lat: 'jo / yo / ö', cyr: 'ё' },
  { lat: 'zh', cyr: 'ж' },
  { lat: 'h / x', cyr: 'х' },
  { lat: 'c', cyr: 'ц' },
  { lat: 'ch', cyr: 'ч' },
  { lat: 'sh', cyr: 'ш' },
  { lat: 'shh / w', cyr: 'щ' },
  { lat: '# / tvz', cyr: 'ъ' },
  { lat: '##', cyr: 'Ъ' },
  { lat: 'y', cyr: 'ы' },
  { lat: "' / mjz", cyr: 'ь' },
  { lat: "''", cyr: 'Ь' },
  { lat: 'je / ä', cyr: 'э' },
  { lat: 'ju / yu / ü', cyr: 'ю' },
  { lat: 'ja / ya / q', cyr: 'я' },
];
