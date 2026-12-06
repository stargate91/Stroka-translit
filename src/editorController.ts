import { createEditorHistory, type EditorSnapshot } from './editorHistory';
import { formatSelection, formatStats, type LocaleCode, t } from './i18n';
import { logError } from './logger';
import { copyTextToClipboard } from './platform';
import { applyLiveTranslit, cyrillicToLatin, latinToCyrillic } from './translit';

interface EditorControllerElements {
  editor: HTMLTextAreaElement;
  statsEl: HTMLSpanElement;
  selectionStatsEl: HTMLSpanElement;
  footerStatus: HTMLSpanElement;
  btnUndoClear: HTMLButtonElement;
  btnToCyr: HTMLButtonElement;
  btnToLat: HTMLButtonElement;
  btnClear: HTMLButtonElement;
  btnCopy: HTMLButtonElement;
}

export interface EditorControllerOptions {
  elements: EditorControllerElements;
  isLiveEnabled: () => boolean;
  getLocale: () => LocaleCode;
  onHideWindow: () => Promise<void>;
}

export interface EditorController {
  insertSnippet(snippet: string): void;
  backspace(): void;
  undo(): void;
  redo(): void;
  copy(hideAfter: boolean): Promise<void>;
  focus(placeCaretAtEnd?: boolean): void;
  syncMode(): void;
  syncLocale(): void;
}

function countWords(text: string): number {
  let words = 0;
  let inWord = false;
  for (let i = 0; i < text.length; i += 1) {
    const code = text.charCodeAt(i);
    const isWhitespace =
      code === 32 ||
      code === 9 ||
      code === 10 ||
      code === 11 ||
      code === 12 ||
      code === 13 ||
      code === 160;
    if (isWhitespace) {
      inWord = false;
    } else if (!inWord) {
      inWord = true;
      words += 1;
    }
  }
  return words;
}

/**
 * Encapsulate editor buffer state, live transliteration, IME guards, Undo/Redo, stats, and footer actions.
 */
export function createEditorController(options: EditorControllerOptions): EditorController {
  const { elements, isLiveEnabled, getLocale, onHideWindow } = options;
  const {
    editor,
    statsEl,
    selectionStatsEl,
    footerStatus,
    btnUndoClear,
    btnToCyr,
    btnToLat,
    btnClear,
    btnCopy,
  } = elements;

  const history = createEditorHistory();
  let prevValue = '';
  let canUndoClear = false;
  let isComposing = false;
  let copyFeedbackTimer: ReturnType<typeof setTimeout> | null = null;
  let statusErrorTimer: ReturnType<typeof setTimeout> | null = null;

  function snapshotFromEditor(): EditorSnapshot {
    return {
      value: editor.value,
      selectionStart: editor.selectionStart,
      selectionEnd: editor.selectionEnd,
    };
  }

  function syncActionButtons(): void {
    const hasText = editor.value.length > 0;
    btnToCyr.disabled = !hasText;
    btnToLat.disabled = !hasText;
    btnClear.disabled = !hasText;
    btnCopy.disabled = !hasText;
    const showUndoClear = canUndoClear && footerStatus.classList.contains('is-hidden');
    btnUndoClear.classList.toggle('is-hidden', !showUndoClear);
  }

  function syncSelectionStats(): void {
    const selectedChars = Math.max(0, editor.selectionEnd - editor.selectionStart);
    if (selectedChars === 0) {
      selectionStatsEl.textContent = '';
      selectionStatsEl.classList.add('is-hidden');
    } else {
      selectionStatsEl.textContent = formatSelection(selectedChars);
      selectionStatsEl.classList.remove('is-hidden');
    }
  }

  function updateStats(): void {
    const text = editor.value;
    statsEl.textContent = formatStats(text.length, countWords(text));
    syncSelectionStats();
    syncActionButtons();
  }

  function applySnapshot(snapshot: EditorSnapshot): void {
    editor.value = snapshot.value;
    editor.setSelectionRange(snapshot.selectionStart, snapshot.selectionEnd);
    prevValue = snapshot.value;
    canUndoClear = false;
    updateStats();
    editor.focus();
  }

  function undo(): void {
    const prev = history.undo();
    if (prev) {
      applySnapshot(prev);
    }
  }

  function redo(): void {
    const next = history.redo();
    if (next) {
      applySnapshot(next);
    }
  }

  function commitValue(nextValue: string, cursorPos?: number, fromClear = false): void {
    if (nextValue === editor.value) {
      editor.focus();
      return;
    }
    history.syncCurrentSelection(editor.selectionStart, editor.selectionEnd);
    editor.value = nextValue;
    const nextCursor = cursorPos ?? nextValue.length;
    editor.setSelectionRange(nextCursor, nextCursor);
    prevValue = nextValue;
    history.commitProgrammatic({
      value: nextValue,
      selectionStart: nextCursor,
      selectionEnd: nextCursor,
    });
    canUndoClear = fromClear;
    updateStats();
    editor.focus();
  }

  function clearCopyFeedback(): void {
    if (copyFeedbackTimer !== null) {
      clearTimeout(copyFeedbackTimer);
      copyFeedbackTimer = null;
    }
    btnCopy.classList.remove('is-copied', 'is-error');
  }

  function showCopyErrorFeedback(): void {
    clearCopyFeedback();
    btnCopy.classList.add('is-error');
    copyFeedbackTimer = setTimeout(() => {
      copyFeedbackTimer = null;
      btnCopy.classList.remove('is-error');
    }, 2200);

    if (statusErrorTimer !== null) {
      clearTimeout(statusErrorTimer);
    }
    footerStatus.textContent = t('actions.copyError');
    footerStatus.classList.remove('is-hidden');
    syncActionButtons();
    statusErrorTimer = setTimeout(() => {
      statusErrorTimer = null;
      footerStatus.classList.add('is-hidden');
      footerStatus.textContent = '';
      syncActionButtons();
    }, 2800);
  }

  async function copy(hideAfter: boolean): Promise<void> {
    const content = editor.value;
    if (!content) {
      if (hideAfter) {
        await onHideWindow();
      }
      return;
    }

    try {
      await copyTextToClipboard(content);
    } catch (err) {
      logError('editor', 'Failed to copy text to clipboard', err);
      showCopyErrorFeedback();
      return;
    }

    clearCopyFeedback();
    btnCopy.classList.add('is-copied');
    btnCopy.textContent = t('actions.copied');
    copyFeedbackTimer = setTimeout(() => {
      copyFeedbackTimer = null;
      btnCopy.classList.remove('is-copied');
      btnCopy.textContent = t('actions.copy');
    }, 900);

    if (hideAfter) {
      await onHideWindow();
    }
  }

  function insertSnippet(snippet: string): void {
    const start = editor.selectionStart;
    const end = editor.selectionEnd;
    const next = editor.value.slice(0, start) + snippet + editor.value.slice(end);
    commitValue(next, start + snippet.length);
  }

  function backspace(): void {
    const start = editor.selectionStart;
    const end = editor.selectionEnd;
    if (start !== end) {
      commitValue(editor.value.slice(0, start) + editor.value.slice(end), start);
    } else if (start > 0) {
      commitValue(editor.value.slice(0, start - 1) + editor.value.slice(start), start - 1);
    } else {
      editor.focus();
    }
  }

  function syncMode(): void {
    const live = isLiveEnabled();
    editor.lang = live ? 'ru' : getLocale();
    editor.spellcheck = live;
    editor.classList.toggle('is-raw', !live);
  }

  function syncLocale(): void {
    editor.placeholder = t('editor.placeholder');
    btnToCyr.textContent = t('actions.toCyrillic');
    btnToLat.textContent = t('actions.toLatin');
    btnClear.textContent = t('actions.clear');
    clearCopyFeedback();
    btnUndoClear.textContent = t('actions.undoClear');
    if (!footerStatus.classList.contains('is-hidden')) {
      footerStatus.textContent = t('actions.copyError');
    }
    btnCopy.textContent = t('actions.copy');
    syncMode();
    updateStats();
  }

  editor.addEventListener('compositionstart', () => {
    isComposing = true;
    history.captureBeforeUserEdit(snapshotFromEditor());
  });

  editor.addEventListener('beforeinput', (e) => {
    const inputType = e.inputType;
    if (inputType === 'historyUndo' || inputType === 'historyRedo') {
      e.preventDefault();
      if (inputType === 'historyUndo') {
        undo();
      } else {
        redo();
      }
      return;
    }
    if (!isComposing) {
      history.captureBeforeUserEdit(snapshotFromEditor());
    }
  });

  editor.addEventListener('input', (e) => {
    const inputEvent = e as InputEvent;
    canUndoClear = false;
    if (!isLiveEnabled() || inputEvent.isComposing || isComposing) {
      prevValue = editor.value;
      if (!inputEvent.isComposing && !isComposing) {
        history.commitUserEdit(snapshotFromEditor(), inputEvent.inputType);
      }
      updateStats();
      return;
    }

    const result = applyLiveTranslit(prevValue, editor.value, editor.selectionStart);
    if (result.value !== editor.value) {
      editor.value = result.value;
      editor.setSelectionRange(result.cursor, result.cursor);
    }
    prevValue = editor.value;
    history.commitUserEdit(snapshotFromEditor(), inputEvent.inputType);
    updateStats();
  });

  editor.addEventListener('compositionend', () => {
    isComposing = false;
    prevValue = editor.value;
    history.commitUserEdit(snapshotFromEditor(), 'insertCompositionText');
    updateStats();
  });

  editor.addEventListener('select', syncSelectionStats);
  editor.addEventListener('keyup', syncSelectionStats);
  editor.addEventListener('mouseup', syncSelectionStats);

  btnToCyr.addEventListener('click', () => {
    commitValue(latinToCyrillic(editor.value));
  });

  btnToLat.addEventListener('click', () => {
    commitValue(cyrillicToLatin(editor.value));
  });

  btnClear.addEventListener('click', () => {
    commitValue('', 0, true);
  });

  btnUndoClear.addEventListener('click', () => {
    if (canUndoClear) {
      undo();
    }
  });

  btnCopy.addEventListener('click', () => void copy(false));

  syncMode();
  updateStats();

  return {
    insertSnippet,
    backspace,
    undo,
    redo,
    copy,
    focus(placeCaretAtEnd = false): void {
      editor.focus();
      if (placeCaretAtEnd) {
        editor.setSelectionRange(editor.value.length, editor.value.length);
      }
    },
    syncMode,
    syncLocale,
  };
}
