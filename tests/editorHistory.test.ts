import { describe, expect, it } from 'vitest';

import { createEditorHistory } from '../src/editorHistory';

describe('editor history (undo/redo)', () => {
  it('groups live typing bursts by word boundary and restores exact caret', () => {
    const history = createEditorHistory();

    history.captureBeforeUserEdit({ value: '', selectionStart: 0, selectionEnd: 0 });
    history.commitUserEdit({ value: 'п', selectionStart: 1, selectionEnd: 1 }, 'insertText', 100);
    history.captureBeforeUserEdit({ value: 'п', selectionStart: 1, selectionEnd: 1 });
    history.commitUserEdit({ value: 'пр', selectionStart: 2, selectionEnd: 2 }, 'insertText', 140);
    history.captureBeforeUserEdit({ value: 'пр', selectionStart: 2, selectionEnd: 2 });
    history.commitUserEdit({ value: 'пр ', selectionStart: 3, selectionEnd: 3 }, 'insertText', 180);

    // Space followed by a new word starts a fresh undo group.
    history.captureBeforeUserEdit({ value: 'пр ', selectionStart: 3, selectionEnd: 3 });
    history.commitUserEdit({ value: 'пр д', selectionStart: 4, selectionEnd: 4 }, 'insertText', 210);
    history.captureBeforeUserEdit({ value: 'пр д', selectionStart: 4, selectionEnd: 4 });
    history.commitUserEdit({ value: 'пр да', selectionStart: 5, selectionEnd: 5 }, 'insertText', 240);

    expect(history.undo()).toEqual({ value: 'пр ', selectionStart: 3, selectionEnd: 3 });
    expect(history.undo()).toEqual({ value: '', selectionStart: 0, selectionEnd: 0 });
    expect(history.undo()).toBeNull();

    expect(history.redo()).toEqual({ value: 'пр ', selectionStart: 3, selectionEnd: 3 });
    expect(history.redo()).toEqual({ value: 'пр да', selectionStart: 5, selectionEnd: 5 });
    expect(history.redo()).toBeNull();
  });

  it('always isolates pastes and programmatic batch transforms or clears', () => {
    const history = createEditorHistory();

    history.captureBeforeUserEdit({ value: '', selectionStart: 0, selectionEnd: 0 });
    history.commitUserEdit({ value: 'privet', selectionStart: 6, selectionEnd: 6 }, 'insertFromPaste', 100);

    history.commitProgrammatic({ value: 'привет', selectionStart: 6, selectionEnd: 6 });
    history.commitProgrammatic({ value: '', selectionStart: 0, selectionEnd: 0 });

    expect(history.undo()).toEqual({ value: 'привет', selectionStart: 6, selectionEnd: 6 });
    expect(history.undo()).toEqual({ value: 'privet', selectionStart: 6, selectionEnd: 6 });
    expect(history.undo()).toEqual({ value: '', selectionStart: 0, selectionEnd: 0 });
  });

  it('truncates redo stack on new edit after undo and enforces max capacity', () => {
    const history = createEditorHistory({ value: '', selectionStart: 0, selectionEnd: 0 }, 3);

    history.commitProgrammatic({ value: '1', selectionStart: 1, selectionEnd: 1 });
    history.commitProgrammatic({ value: '2', selectionStart: 1, selectionEnd: 1 });
    history.commitProgrammatic({ value: '3', selectionStart: 1, selectionEnd: 1 });

    // Bounded to 3 entries: ['1', '2', '3']
    expect(history.undo()?.value).toBe('2');
    expect(history.undo()?.value).toBe('1');
    expect(history.undo()).toBeNull();

    history.commitProgrammatic({ value: 'branch', selectionStart: 6, selectionEnd: 6 });
    expect(history.canRedo()).toBe(false);
    expect(history.undo()?.value).toBe('1');
  });
});

