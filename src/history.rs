#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EditorSnapshot {
    pub value: String,
    pub selection_start: usize,
    pub selection_end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserInputKind {
    Insert,
    Delete,
    Discrete,
}

const BURST_WINDOW_MS: u64 = 700;
const DEFAULT_MAX_ENTRIES: usize = 100;

fn is_word_boundary_insert(before: &EditorSnapshot, after: &EditorSnapshot) -> bool {
    if after.value.contains('\n') && !before.value.contains('\n') {
        return true;
    }
    let pos = before.selection_start;
    if pos == 0 || after.selection_start <= pos {
        return false;
    }
    let before_chars: Vec<char> = before.value.chars().collect();
    let after_chars: Vec<char> = after.value.chars().collect();
    let Some(&prev_char) = before_chars.get(pos - 1) else {
        return false;
    };
    let end = after.selection_start.min(after_chars.len());
    if end <= pos {
        return false;
    }
    let inserted = &after_chars[pos..end];
    if inserted.contains(&'\n') {
        return true;
    }
    prev_char.is_whitespace() && inserted.iter().any(|ch| !ch.is_whitespace())
}

/// Bounded Undo/Redo stack across live transliteration bursts, pastes, and batch commands.
pub struct EditorHistory {
    entries: Vec<EditorSnapshot>,
    index: usize,
    max_entries: usize,
    pending_before: Option<EditorSnapshot>,
    last_user_commit_ms: u64,
    last_group_kind: Option<UserInputKind>,
}

impl Default for EditorHistory {
    fn default() -> Self {
        Self::new(EditorSnapshot::default(), DEFAULT_MAX_ENTRIES)
    }
}

impl EditorHistory {
    #[must_use]
    pub fn new(initial: EditorSnapshot, max_entries: usize) -> Self {
        Self {
            entries: vec![initial],
            index: 0,
            max_entries: max_entries.max(1),
            pending_before: None,
            last_user_commit_ms: 0,
            last_group_kind: None,
        }
    }

    pub fn capture_before_user_edit(&mut self, snapshot: EditorSnapshot) {
        if self.pending_before.is_none() {
            self.pending_before = Some(snapshot);
        }
    }

    pub fn sync_current_selection(&mut self, selection_start: usize, selection_end: usize) {
        if let Some(current) = self.entries.get_mut(self.index) {
            current.selection_start = selection_start;
            current.selection_end = selection_end;
        }
    }

    pub fn commit_user_edit(
        &mut self,
        snapshot: EditorSnapshot,
        kind: UserInputKind,
        now_ms: u64,
    ) -> bool {
        let before = self
            .pending_before
            .take()
            .or_else(|| self.entries.get(self.index).cloned());

        let Some(before) = before else {
            self.push_snapshot(snapshot);
            return true;
        };

        let Some(current) = self.entries.get_mut(self.index) else {
            self.push_snapshot(snapshot);
            return true;
        };

        if snapshot.value == current.value {
            current.selection_start = snapshot.selection_start;
            current.selection_end = snapshot.selection_end;
            return false;
        }

        let before_matches_current = before.value == current.value;
        if before_matches_current {
            current.selection_start = before.selection_start;
            current.selection_end = before.selection_end;
        }

        let discrete_input = kind == UserInputKind::Discrete;
        let at_head = self.index + 1 == self.entries.len();
        let within_window = now_ms.saturating_sub(self.last_user_commit_ms) <= BURST_WINDOW_MS;
        let same_caret_burst = before_matches_current
            && (kind != UserInputKind::Insert || !is_word_boundary_insert(&before, &snapshot));

        let can_coalesce = self.index > 0
            && at_head
            && !discrete_input
            && self.last_group_kind == Some(kind)
            && within_window
            && same_caret_burst;

        if can_coalesce {
            if let Some(slot) = self.entries.get_mut(self.index) {
                *slot = snapshot;
            }
        } else {
            self.push_snapshot(snapshot);
        }

        self.last_group_kind = if discrete_input { None } else { Some(kind) };
        self.last_user_commit_ms = now_ms;
        true
    }

    pub fn commit_programmatic(&mut self, snapshot: EditorSnapshot) -> bool {
        self.pending_before = None;
        self.last_group_kind = None;
        if let Some(current) = self.entries.get_mut(self.index) {
            if current.value == snapshot.value {
                current.selection_start = snapshot.selection_start;
                current.selection_end = snapshot.selection_end;
                return false;
            }
        }
        self.push_snapshot(snapshot);
        true
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.index > 0
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.index + 1 < self.entries.len()
    }

    pub fn undo(&mut self) -> Option<EditorSnapshot> {
        self.pending_before = None;
        self.last_group_kind = None;
        if self.index == 0 {
            return None;
        }
        self.index -= 1;
        self.entries.get(self.index).cloned()
    }

    pub fn redo(&mut self) -> Option<EditorSnapshot> {
        self.pending_before = None;
        self.last_group_kind = None;
        if self.index + 1 >= self.entries.len() {
            return None;
        }
        self.index += 1;
        self.entries.get(self.index).cloned()
    }

    fn push_snapshot(&mut self, snapshot: EditorSnapshot) {
        if self.index + 1 < self.entries.len() {
            self.entries.truncate(self.index + 1);
        }
        self.entries.push(snapshot);
        self.index = self.entries.len().saturating_sub(1);
        while self.entries.len() > self.max_entries {
            self.entries.remove(0);
            self.index = self.index.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(value: &str, pos: usize) -> EditorSnapshot {
        EditorSnapshot {
            value: value.to_string(),
            selection_start: pos,
            selection_end: pos,
        }
    }

    #[test]
    fn groups_live_typing_bursts_by_word_boundary() {
        let mut history = EditorHistory::default();

        history.capture_before_user_edit(snap("", 0));
        history.commit_user_edit(snap("п", 1), UserInputKind::Insert, 100);
        history.capture_before_user_edit(snap("п", 1));
        history.commit_user_edit(snap("пр", 2), UserInputKind::Insert, 140);
        history.capture_before_user_edit(snap("пр", 2));
        history.commit_user_edit(snap("пр ", 3), UserInputKind::Insert, 180);

        history.capture_before_user_edit(snap("пр ", 3));
        history.commit_user_edit(snap("пр д", 4), UserInputKind::Insert, 210);
        history.capture_before_user_edit(snap("пр д", 4));
        history.commit_user_edit(snap("пр да", 5), UserInputKind::Insert, 240);

        assert_eq!(history.undo(), Some(snap("пр ", 3)));
        assert_eq!(history.undo(), Some(snap("", 0)));
        assert_eq!(history.undo(), None);

        assert_eq!(history.redo(), Some(snap("пр ", 3)));
        assert_eq!(history.redo(), Some(snap("пр да", 5)));
        assert_eq!(history.redo(), None);
    }

    #[test]
    fn isolates_pastes_and_programmatic_batch_transforms() {
        let mut history = EditorHistory::default();

        history.capture_before_user_edit(snap("", 0));
        history.commit_user_edit(snap("privet", 6), UserInputKind::Discrete, 100);
        history.commit_programmatic(snap("привет", 6));
        history.commit_programmatic(snap("", 0));

        assert_eq!(history.undo(), Some(snap("привет", 6)));
        assert_eq!(history.undo(), Some(snap("privet", 6)));
        assert_eq!(history.undo(), Some(snap("", 0)));
    }

    #[test]
    fn truncates_redo_tail_and_enforces_capacity() {
        let mut history = EditorHistory::new(snap("", 0), 3);

        history.commit_programmatic(snap("1", 1));
        history.commit_programmatic(snap("2", 1));
        history.commit_programmatic(snap("3", 1));

        assert_eq!(history.undo().map(|s| s.value), Some("2".to_string()));
        assert_eq!(history.undo().map(|s| s.value), Some("1".to_string()));
        assert_eq!(history.undo(), None);

        history.commit_programmatic(snap("branch", 6));
        assert!(!history.can_redo());
        assert_eq!(history.undo().map(|s| s.value), Some("1".to_string()));
    }
}
