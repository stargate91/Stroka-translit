export interface EditorSnapshot {
  value: string;
  selectionStart: number;
  selectionEnd: number;
}

export interface EditorHistory {
  captureBeforeUserEdit(snapshot: EditorSnapshot): void;
  syncCurrentSelection(selectionStart: number, selectionEnd: number): void;
  commitUserEdit(snapshot: EditorSnapshot, inputType?: string, nowMs?: number): boolean;
  commitProgrammatic(snapshot: EditorSnapshot): boolean;
  canUndo(): boolean;
  canRedo(): boolean;
  undo(): EditorSnapshot | null;
  redo(): EditorSnapshot | null;
}

type GroupKind = 'insert' | 'delete';

const BURST_WINDOW_MS = 700;
const DEFAULT_MAX_ENTRIES = 100;

function cloneSnapshot(snapshot: EditorSnapshot): EditorSnapshot {
  return {
    value: snapshot.value,
    selectionStart: snapshot.selectionStart,
    selectionEnd: snapshot.selectionEnd,
  };
}

function isWordBoundaryInsert(before: EditorSnapshot, after: EditorSnapshot): boolean {
  if (after.value.includes('\n') && !before.value.includes('\n')) {
    return true;
  }
  const pos = before.selectionStart;
  if (pos <= 0 || after.selectionStart <= pos) {
    return false;
  }
  const prevChar = before.value[pos - 1] ?? '';
  const insertedText = after.value.slice(pos, after.selectionStart);
  if (insertedText.includes('\n')) {
    return true;
  }
  const prevIsSpace = /\s/.test(prevChar);
  const nextIsNonSpace = /\S/.test(insertedText);
  return prevIsSpace && nextIsNonSpace;
}

/**
 * Maintain a bounded Undo/Redo history across both live transliteration edits and programmatic transforms.
 */
export function createEditorHistory(
  initial: EditorSnapshot = { value: '', selectionStart: 0, selectionEnd: 0 },
  maxEntries = DEFAULT_MAX_ENTRIES,
): EditorHistory {
  const entries: EditorSnapshot[] = [cloneSnapshot(initial)];
  let index = 0;
  let pendingBefore: EditorSnapshot | null = null;
  let lastUserCommitAt = 0;
  let lastGroupKind: GroupKind | null = null;

  function trimToCapacity(): void {
    while (entries.length > maxEntries) {
      entries.shift();
      index = Math.max(0, index - 1);
    }
  }

  function pushSnapshot(next: EditorSnapshot): void {
    if (index < entries.length - 1) {
      entries.splice(index + 1);
    }
    entries.push(cloneSnapshot(next));
    index = entries.length - 1;
    trimToCapacity();
  }

  return {
    captureBeforeUserEdit(snapshot: EditorSnapshot): void {
      pendingBefore ??= cloneSnapshot(snapshot);
    },

    syncCurrentSelection(selectionStart: number, selectionEnd: number): void {
      const current = entries[index];
      if (!current) {
        return;
      }
      current.selectionStart = selectionStart;
      current.selectionEnd = selectionEnd;
    },

    commitUserEdit(snapshot: EditorSnapshot, inputType = '', nowMs = Date.now()): boolean {
      const before = pendingBefore ?? entries[index];
      pendingBefore = null;
      const current = entries[index];
      if (!current || !before) {
        pushSnapshot(snapshot);
        return true;
      }

      if (snapshot.value === current.value) {
        current.selectionStart = snapshot.selectionStart;
        current.selectionEnd = snapshot.selectionEnd;
        return false;
      }

      if (before.value === current.value) {
        current.selectionStart = before.selectionStart;
        current.selectionEnd = before.selectionEnd;
      }

      const discreteInput =
        inputType === 'insertFromPaste' ||
        inputType === 'insertFromDrop' ||
        inputType.startsWith('history');
      const kind: GroupKind = inputType.startsWith('delete') ? 'delete' : 'insert';
      const atHead = index === entries.length - 1;
      const withinWindow = nowMs - lastUserCommitAt <= BURST_WINDOW_MS;
      const sameCaretBurst =
        before.value === current.value &&
        (kind !== 'insert' || !isWordBoundaryInsert(before, snapshot));

      const canCoalesce =
        index > 0 &&
        atHead &&
        !discreteInput &&
        lastGroupKind === kind &&
        withinWindow &&
        sameCaretBurst;

      if (canCoalesce) {
        entries[index] = cloneSnapshot(snapshot);
      } else {
        pushSnapshot(snapshot);
      }

      lastGroupKind = discreteInput ? null : kind;
      lastUserCommitAt = nowMs;
      return true;
    },

    commitProgrammatic(snapshot: EditorSnapshot): boolean {
      pendingBefore = null;
      lastGroupKind = null;
      const current = entries[index];
      if (current?.value === snapshot.value) {
        current.selectionStart = snapshot.selectionStart;
        current.selectionEnd = snapshot.selectionEnd;
        return false;
      }
      pushSnapshot(snapshot);
      return true;
    },

    canUndo(): boolean {
      return index > 0;
    },

    canRedo(): boolean {
      return index < entries.length - 1;
    },

    undo(): EditorSnapshot | null {
      pendingBefore = null;
      lastGroupKind = null;
      if (index <= 0) {
        return null;
      }
      index -= 1;
      const target = entries[index];
      return target ? cloneSnapshot(target) : null;
    },

    redo(): EditorSnapshot | null {
      pendingBefore = null;
      lastGroupKind = null;
      if (index >= entries.length - 1) {
        return null;
      }
      index += 1;
      const target = entries[index];
      return target ? cloneSnapshot(target) : null;
    },
  };
}
