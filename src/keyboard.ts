import { t } from './i18n';

interface VirtualKey {
  lower: string;
  upper: string;
}

const RUSSIAN_KEYBOARD_ROWS: readonly (readonly VirtualKey[])[] = [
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

export interface VirtualKeyboardActions {
  onInsert: (text: string) => void;
  onBackspace: () => void;
}

function createKeyButton(
  label: string,
  className: string,
  onClick: () => void,
): HTMLButtonElement {
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.className = className;
  btn.textContent = label;
  btn.addEventListener('mousedown', (e) => {
    e.preventDefault();
  });
  btn.addEventListener('click', onClick);
  return btn;
}

/**
 * Mount a stateful on-screen Russian keyboard inside `container` without stealing editor focus.
 */
export function createVirtualKeyboard(
  container: HTMLElement,
  actions: VirtualKeyboardActions,
): { render: () => void } {
  let shiftOn = false;

  const render = (): void => {
    container.innerHTML = '';

    for (const row of RUSSIAN_KEYBOARD_ROWS) {
      const rowEl = document.createElement('div');
      rowEl.className = 'vk-row';
      for (const k of row) {
        const label = shiftOn ? k.upper : k.lower;
        rowEl.appendChild(
          createKeyButton(label, 'vk-key', () => {
            actions.onInsert(label);
          }),
        );
      }
      container.appendChild(rowEl);
    }

    const bottomRow = document.createElement('div');
    bottomRow.className = 'vk-row';
    bottomRow.append(
      createKeyButton(
        t('keyboard.shift'),
        `vk-key fn${shiftOn ? ' is-active' : ''}`,
        () => {
          shiftOn = !shiftOn;
          render();
        },
      ),
      createKeyButton(t('keyboard.space'), 'vk-key space', () => {
        actions.onInsert(' ');
      }),
      createKeyButton(t('keyboard.backspace'), 'vk-key fn', () => {
        actions.onBackspace();
      }),
    );
    container.appendChild(bottomRow);
  };

  return { render };
}
