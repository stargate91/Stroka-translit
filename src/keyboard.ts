export interface VirtualKey {
  lower: string;
  upper: string;
  wide?: boolean;
}

export const RUSSIAN_KEYBOARD_ROWS: readonly (readonly VirtualKey[])[] = [
  [
    { lower: 'ё', upper: 'Ё' },
    { lower: 'й', upper: 'Й' },
    { lower: 'ц', upper: 'Ц' },
    { lower: 'у', upper: 'У' },
    { lower: 'к', upper: 'К' },
    { lower: 'е', upper: 'Е' },
    { lower: 'н', upper: 'Н' },
    { lower: 'г', upper: 'Г' },
    { lower: 'ш', upper: 'Ш' },
    { lower: 'щ', upper: 'Щ' },
    { lower: 'з', upper: 'З' },
    { lower: 'х', upper: 'Х' },
    { lower: 'ъ', upper: 'Ъ' },
  ],
  [
    { lower: 'ф', upper: 'Ф' },
    { lower: 'ы', upper: 'Ы' },
    { lower: 'в', upper: 'В' },
    { lower: 'а', upper: 'А' },
    { lower: 'п', upper: 'П' },
    { lower: 'р', upper: 'Р' },
    { lower: 'о', upper: 'О' },
    { lower: 'л', upper: 'Л' },
    { lower: 'д', upper: 'Д' },
    { lower: 'ж', upper: 'Ж' },
    { lower: 'э', upper: 'Э' },
    { lower: '«', upper: '„' },
    { lower: '»', upper: '“' },
  ],
  [
    { lower: 'я', upper: 'Я' },
    { lower: 'ч', upper: 'Ч' },
    { lower: 'с', upper: 'С' },
    { lower: 'м', upper: 'М' },
    { lower: 'и', upper: 'И' },
    { lower: 'т', upper: 'Т' },
    { lower: 'ь', upper: 'Ь' },
    { lower: 'б', upper: 'Б' },
    { lower: 'ю', upper: 'Ю' },
    { lower: '№', upper: '—' },
    { lower: ',', upper: '?' },
    { lower: '.', upper: '!' },
  ],
];

