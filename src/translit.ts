export type TranslitPreset = 'standard' | 'phonetic';

export interface PresetInfo {
  id: TranslitPreset;
  label: string;
  description: string;
}

export const PRESETS: readonly PresetInfo[] = [
  {
    id: 'standard',
    label: 'Translit.ru',
    description: 'Standard translit.ru / translit.net mapping (w→щ, q→я, x→х, #→ъ, \'→ь)',
  },
  {
    id: 'phonetic',
    label: 'Phonetic',
    description: 'English-friendly mapping (w→в, x→кс, shch→щ, zh→ж)',
  },
];

interface RulePair {
  from: string;
  to: string;
}

const COMMON_COMBOS: readonly RulePair[] = [
  // Four-letter & three-letter Cyrillic combinations (already-converted prefix + new char, or batch)
  { from: 'шч', to: 'щ' }, // sh + ch -> щ
  { from: 'Шч', to: 'Щ' },
  { from: 'ШЧ', to: 'Щ' },
  { from: 'сч', to: 'щ' }, // s + ch -> щ (translit.ru standard)
  { from: 'Сч', to: 'Щ' },
  { from: 'СЧ', to: 'Щ' },
  { from: 'шх', to: 'щ' }, // sh + h -> щ
  { from: 'Шх', to: 'Щ' },
  { from: 'ШХ', to: 'Щ' },

  // Digraphs formed live from Cyrillic prefix + newly converted Cyrillic or Latin
  { from: 'зх', to: 'ж' }, // z + h -> ж
  { from: 'Зх', to: 'Ж' },
  { from: 'ЗХ', to: 'Ж' },
  { from: 'кх', to: 'х' }, // k + h -> х
  { from: 'Кх', to: 'Х' },
  { from: 'КХ', to: 'Х' },
  { from: 'тс', to: 'ц' }, // t + s -> ц
  { from: 'Тс', to: 'Ц' },
  { from: 'ТС', to: 'Ц' },
  { from: 'цх', to: 'ч' }, // c + h -> ч
  { from: 'Цх', to: 'Ч' },
  { from: 'ЦХ', to: 'Ч' },
  { from: 'сх', to: 'ш' }, // s + h -> ш
  { from: 'Сх', to: 'Ш' },
  { from: 'СХ', to: 'Ш' },
  { from: 'ех', to: 'э' }, // e + h -> э
  { from: 'Ех', to: 'Э' },
  { from: 'ЕХ', to: 'Э' },

  // Y- / J- iotated vowels
  { from: 'ыа', to: 'я' }, // y + a -> я
  { from: 'Ыа', to: 'Я' },
  { from: 'ЫА', to: 'Я' },
  { from: 'ыо', to: 'ё' }, // y + o -> ё
  { from: 'Ыо', to: 'Ё' },
  { from: 'ЫО', to: 'Ё' },
  { from: 'ыу', to: 'ю' }, // y + u -> ю
  { from: 'Ыу', to: 'Ю' },
  { from: 'ЫУ', to: 'Ю' },
  { from: 'ые', to: 'э' }, // y + e -> э
  { from: 'Ые', to: 'Э' },
  { from: 'ЫЕ', to: 'Э' },

  { from: 'йа', to: 'я' }, // j + a -> я
  { from: 'Йа', to: 'Я' },
  { from: 'ЙА', to: 'Я' },
  { from: 'йо', to: 'ё' }, // j + o -> ё
  { from: 'Йо', to: 'Ё' },
  { from: 'ЙО', to: 'Ё' },
  { from: 'йу', to: 'ю' }, // j + u -> ю
  { from: 'Йу', to: 'Ю' },
  { from: 'ЙУ', to: 'Ю' },
  { from: 'йе', to: 'э' }, // j + e -> э
  { from: 'Йе', to: 'Э' },
  { from: 'ЙЕ', to: 'Э' },

  // Signs: '' -> ъ, ь + ' -> ъ
  { from: "ь'", to: 'ъ' },
  { from: "Ь'", to: 'Ъ' },
  { from: 'ьь', to: 'ъ' },
  { from: 'Ьь', to: 'Ъ' },
  { from: 'ЬЬ', to: 'Ъ' },
];

const STANDARD_SINGLE: Readonly<Record<string, string>> = {
  a: 'а', A: 'А',
  b: 'б', B: 'Б',
  v: 'в', V: 'В',
  g: 'г', G: 'Г',
  d: 'д', D: 'Д',
  e: 'е', E: 'Е',
  z: 'з', Z: 'З',
  i: 'и', I: 'И',
  j: 'й', J: 'Й',
  k: 'к', K: 'К',
  l: 'л', L: 'Л',
  m: 'м', M: 'М',
  n: 'н', N: 'Н',
  o: 'о', O: 'О',
  p: 'п', P: 'П',
  r: 'р', R: 'Р',
  s: 'с', S: 'С',
  t: 'т', T: 'Т',
  u: 'у', U: 'У',
  f: 'ф', F: 'Ф',
  h: 'х', H: 'Х',
  x: 'х', X: 'Х',
  c: 'ц', C: 'Ц',
  w: 'щ', W: 'Щ',
  y: 'ы', Y: 'Ы',
  q: 'я', Q: 'Я',
  "'": 'ь',
  '#': 'ъ',
};

const PHONETIC_SINGLE: Readonly<Record<string, string>> = {
  ...STANDARD_SINGLE,
  w: 'в', W: 'В',
  q: 'к', Q: 'К',
  x: 'кс', X: 'КС',
};

const BATCH_LATIN_TOKENS: readonly RulePair[] = [
  { from: 'shch', to: 'щ' }, { from: 'Shch', to: 'Щ' }, { from: 'SHCH', to: 'Щ' },
  { from: 'sch', to: 'щ' }, { from: 'Sch', to: 'Щ' }, { from: 'SCH', to: 'Щ' },
  { from: 'shh', to: 'щ' }, { from: 'Shh', to: 'Щ' }, { from: 'SHH', to: 'Щ' },
  { from: 'zh', to: 'ж' }, { from: 'Zh', to: 'Ж' }, { from: 'ZH', to: 'Ж' },
  { from: 'kh', to: 'х' }, { from: 'Kh', to: 'Х' }, { from: 'KH', to: 'Х' },
  { from: 'ts', to: 'ц' }, { from: 'Ts', to: 'Ц' }, { from: 'TS', to: 'Ц' },
  { from: 'ch', to: 'ч' }, { from: 'Ch', to: 'Ч' }, { from: 'CH', to: 'Ч' },
  { from: 'sh', to: 'ш' }, { from: 'Sh', to: 'Ш' }, { from: 'SH', to: 'Ш' },
  { from: 'eh', to: 'э' }, { from: 'Eh', to: 'Э' }, { from: 'EH', to: 'Э' },
  { from: 'ya', to: 'я' }, { from: 'Ya', to: 'Я' }, { from: 'YA', to: 'Я' },
  { from: 'yo', to: 'ё' }, { from: 'Yo', to: 'Ё' }, { from: 'YO', to: 'Ё' },
  { from: 'yu', to: 'ю' }, { from: 'Yu', to: 'Ю' }, { from: 'YU', to: 'Ю' },
  { from: 'ye', to: 'э' }, { from: 'Ye', to: 'Э' }, { from: 'YE', to: 'Э' },
  { from: 'ja', to: 'я' }, { from: 'Ja', to: 'Я' }, { from: 'JA', to: 'Я' },
  { from: 'jo', to: 'ё' }, { from: 'Jo', to: 'Ё' }, { from: 'JO', to: 'Ё' },
  { from: 'ju', to: 'ю' }, { from: 'Ju', to: 'Ю' }, { from: 'JU', to: 'Ю' },
  { from: 'je', to: 'э' }, { from: 'Je', to: 'Э' }, { from: 'JE', to: 'Э' },
  { from: "''", to: 'ъ' },
];

const CYR_TO_LAT: Readonly<Record<string, string>> = {
  а: 'a', А: 'A',
  б: 'b', Б: 'B',
  в: 'v', В: 'V',
  г: 'g', Г: 'G',
  д: 'd', Д: 'D',
  е: 'e', Е: 'E',
  ё: 'yo', Ё: 'Yo',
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
  х: 'kh', Х: 'Kh',
  ц: 'ts', Ц: 'Ts',
  ч: 'ch', Ч: 'Ch',
  ш: 'sh', Ш: 'Sh',
  щ: 'shch', Щ: 'Shch',
  ъ: '#', Ъ: '#',
  ы: 'y', Ы: 'Y',
  ь: "'", Ь: "'",
  э: 'eh', Э: 'Eh',
  ю: 'yu', Ю: 'Yu',
  я: 'ya', Я: 'Ya',
};

function getSingleMap(preset: TranslitPreset): Readonly<Record<string, string>> {
  return preset === 'phonetic' ? PHONETIC_SINGLE : STANDARD_SINGLE;
}

/**
 * Convert an entire Latin string to Cyrillic using longest-match rules.
 */
export function latinToCyrillic(input: string, preset: TranslitPreset = 'standard'): string {
  const singleMap = getSingleMap(preset);
  let out = '';
  let i = 0;

  while (i < input.length) {
    let matched = false;
    for (const { from, to } of BATCH_LATIN_TOKENS) {
      if (input.startsWith(from, i)) {
        out += to;
        i += from.length;
        matched = true;
        break;
      }
    }
    if (matched) continue;

    const ch = input.charAt(i);
    out += singleMap[ch] ?? ch;
    i += 1;
  }
  return out;
}

/**
 * Convert Cyrillic text back into Latin transliteration.
 */
export function cyrillicToLatin(input: string): string {
  let out = '';
  for (const ch of input) {
    out += CYR_TO_LAT[ch] ?? ch;
  }
  return out;
}

export interface LiveTranslitResult {
  value: string;
  cursor: number;
}

/**
 * Apply transliteration incrementally only to newly inserted characters right before `cursorPos`,
 * collapsing Cyrillic digraph/trigraph combos (`с`+`h`→`ш`, `ш`+`ч`→`щ`, `ы`+`а`→`я`, `ь`+`'`→`ъ`)
 * while preserving the user's exact caret position during mid-text edits.
 */
export function applyLiveTranslit(
  prevValue: string,
  nextValue: string,
  cursorPos: number,
  preset: TranslitPreset = 'standard',
): LiveTranslitResult {
  const insertedLen = nextValue.length - prevValue.length;
  // Deletion or no net insertion: leave text and cursor untouched
  if (insertedLen <= 0 || cursorPos <= 0) {
    return { value: nextValue, cursor: cursorPos };
  }

  const singleMap = getSingleMap(preset);
  const insertStart = Math.max(0, cursorPos - insertedLen);
  const insertedRaw = nextValue.slice(insertStart, cursorPos);

  // If user pasted multiple chars, convert the whole inserted slice via batch longest-match first
  const convertedInsert =
    insertedRaw.length > 1
      ? latinToCyrillic(insertedRaw, preset)
      : (singleMap[insertedRaw] ?? insertedRaw);

  const before = nextValue.slice(0, insertStart);
  const after = nextValue.slice(cursorPos);

  // Merge newly typed characters with up to 2 preceding Cyrillic chars (e.g. с+х->ш, ш+ч->щ, ь+'->ъ)
  let combinedTail = before + convertedInsert;
  let merged = true;
  while (merged) {
    merged = false;
    for (const { from, to } of COMMON_COMBOS) {
      if (combinedTail.endsWith(from)) {
        combinedTail = combinedTail.slice(0, -from.length) + to;
        merged = true;
        break;
      }
    }
  }

  const finalValue = combinedTail + after;
  const finalCursor = combinedTail.length;
  return { value: finalValue, cursor: finalCursor };
}

export const MAPPING_HINTS: readonly { lat: string; cyr: string }[] = [
  { lat: 'zh', cyr: 'ж' },
  { lat: 'kh', cyr: 'х' },
  { lat: 'ts / c', cyr: 'ц' },
  { lat: 'ch', cyr: 'ч' },
  { lat: 'sh', cyr: 'ш' },
  { lat: 'shch / w', cyr: 'щ' },
  { lat: 'yo / jo', cyr: 'ё' },
  { lat: 'yu / ju', cyr: 'ю' },
  { lat: 'ya / ja / q', cyr: 'я' },
  { lat: 'eh / ye / je', cyr: 'э' },
  { lat: 'y', cyr: 'ы' },
  { lat: 'j', cyr: 'й' },
  { lat: "'", cyr: 'ь' },
  { lat: "'' / #", cyr: 'ъ' },
];
