//! Stateful `iced` editor buffer bridge: UTF-8 character index conversion,
//! live transliteration, virtual keyboard edits, and Undo/Redo history integration.

use std::sync::Arc;

use iced::widget::text_editor::{self, Cursor, Position};

use crate::history::{EditorHistory, EditorSnapshot, UserInputKind};
use crate::translit::{cyrillic_to_latin, latin_to_cyrillic, live_char_patch};

/// Encapsulates the editor buffer, Undo/Redo stack, and `Undo clear` flag
/// independently of the `iced` window/tray lifecycle.
pub struct EditorState {
    content: text_editor::Content,
    prev_text: String,
    history: EditorHistory,
    can_undo_clear: bool,
    char_count: usize,
    word_count: usize,
    selected_chars: usize,
}

impl EditorState {
    /// Creates an empty editor buffer with the given undo history capacity.
    #[must_use]
    pub fn new(history_capacity: usize) -> Self {
        Self {
            content: text_editor::Content::new(),
            prev_text: String::new(),
            history: EditorHistory::new(EditorSnapshot::default(), history_capacity),
            can_undo_clear: false,
            char_count: 0,
            word_count: 0,
            selected_chars: 0,
        }
    }

    /// Borrowed `iced` editor content for rendering.
    #[must_use]
    pub const fn content(&self) -> &text_editor::Content {
        &self.content
    }

    /// Current UTF-8 editor string without allocating.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.prev_text
    }

    /// Whether the buffer currently contains any characters.
    #[must_use]
    pub const fn has_text(&self) -> bool {
        self.char_count > 0
    }

    /// Cached UTF-8 character count.
    #[must_use]
    pub const fn char_count(&self) -> usize {
        self.char_count
    }

    /// Cached whitespace-delimited word count.
    #[must_use]
    pub const fn word_count(&self) -> usize {
        self.word_count
    }

    /// Cached selected character count.
    #[must_use]
    pub const fn selected_chars(&self) -> usize {
        self.selected_chars
    }

    /// Whether the `Undo clear` badge should be shown.
    #[must_use]
    pub const fn can_undo_clear(&self) -> bool {
        self.can_undo_clear
    }

    /// Returns `true` when the caret is positioned on the last line of the buffer.
    #[must_use]
    pub fn is_caret_on_last_line(&self) -> bool {
        let lines = self.content.line_count().max(1);
        self.content.cursor().position.line + 1 >= lines
    }

    /// Processes an interactive `text_editor::Action`, running incremental live transliteration
    /// when `live_enabled` is true and recording cohesive undo bursts.
    pub fn handle_action(&mut self, action: text_editor::Action, live_enabled: bool, now_ms: u64) {
        if !action.is_edit() {
            let is_scroll = matches!(action, text_editor::Action::Scroll { .. });
            self.content.perform(action);
            if !is_scroll {
                let (sel_start, sel_end) = capture_selection_range(&self.content);
                self.selected_chars = sel_end.saturating_sub(sel_start);
                self.history.sync_current_selection(sel_start, sel_end);
            }
            return;
        }

        let input_kind = match &action {
            text_editor::Action::Edit(text_editor::Edit::Insert(_) | text_editor::Edit::Enter) => {
                UserInputKind::Insert
            }
            text_editor::Action::Edit(text_editor::Edit::Backspace | text_editor::Edit::Delete) => {
                UserInputKind::Delete
            }
            _ => UserInputKind::Discrete,
        };

        let (before_start, before_end) = capture_selection_range(&self.content);
        self.history.capture_before_user_edit(EditorSnapshot {
            value: self.prev_text.clone(),
            selection_start: before_start,
            selection_end: before_end,
        });
        self.can_undo_clear = false;

        if let text_editor::Action::Edit(text_editor::Edit::Insert(ch)) = action {
            let new_caret =
                self.apply_incremental_insert(ch, live_enabled, before_start, before_end);
            self.refresh_cached_metrics(new_caret, new_caret);
            self.history.commit_user_edit(
                EditorSnapshot {
                    value: self.prev_text.clone(),
                    selection_start: new_caret,
                    selection_end: new_caret,
                },
                input_kind,
                now_ms,
            );
            return;
        }

        self.content.perform(action);
        self.prev_text = self.content.text();

        let (sel_start, sel_end) = capture_selection_range(&self.content);
        self.refresh_cached_metrics(sel_start, sel_end);
        self.history.commit_user_edit(
            EditorSnapshot {
                value: self.prev_text.clone(),
                selection_start: sel_start,
                selection_end: sel_end,
            },
            input_kind,
            now_ms,
        );
    }

    fn apply_incremental_insert(
        &mut self,
        ch: char,
        live_enabled: bool,
        before_start: usize,
        before_end: usize,
    ) -> usize {
        let start_byte = if before_start == self.char_count {
            self.prev_text.len()
        } else {
            char_offset_to_bytes(&self.prev_text, before_start)
        };
        let end_byte = if before_end == before_start {
            start_byte
        } else if before_end == self.char_count {
            self.prev_text.len()
        } else {
            char_offset_to_bytes(&self.prev_text, before_end)
        };

        let (replace_back, replacement) = if live_enabled {
            let lookback_byte = step_back_bytes(&self.prev_text, start_byte, 3);
            live_char_patch(&self.prev_text[lookback_byte..start_byte], ch)
        } else {
            (0, ch.to_string())
        };

        if before_start != before_end && replace_back > 0 {
            self.content
                .perform(text_editor::Action::Edit(text_editor::Edit::Backspace));
        }
        for _ in 0..replace_back {
            self.content
                .perform(text_editor::Action::Edit(text_editor::Edit::Backspace));
        }

        let mut rep_chars = replacement.chars();
        match (rep_chars.next(), rep_chars.next()) {
            (Some(single), None) => {
                self.content
                    .perform(text_editor::Action::Edit(text_editor::Edit::Insert(single)));
            }
            _ => {
                self.content
                    .perform(text_editor::Action::Edit(text_editor::Edit::Paste(
                        Arc::new(replacement.clone()),
                    )));
            }
        }

        let cut_byte = step_back_bytes(&self.prev_text, start_byte, replace_back);
        let inserted_chars = replacement.chars().count();
        self.prev_text
            .replace_range(cut_byte..end_byte, &replacement);
        before_start.saturating_sub(replace_back) + inserted_chars
    }

    /// Replaces any active selection (or inserts at caret) with `snippet`.
    pub fn insert_snippet(&mut self, snippet: &str) {
        let (sel_start, sel_end) = capture_selection_range(&self.content);
        self.history.sync_current_selection(sel_start, sel_end);

        let chars: Vec<char> = self.prev_text.chars().collect();
        let start = sel_start.min(chars.len());
        let end = sel_end.min(chars.len());

        let mut next = String::new();
        next.extend(&chars[..start]);
        next.push_str(snippet);
        next.extend(&chars[end..]);

        let next_cursor = start + snippet.chars().count();
        self.commit_programmatic(next, next_cursor, false);
    }

    /// Removes the active selection or the character immediately preceding the caret.
    pub fn virtual_backspace(&mut self) {
        let (sel_start, sel_end) = capture_selection_range(&self.content);
        if sel_start != sel_end {
            let chars: Vec<char> = self.prev_text.chars().collect();
            let start = sel_start.min(chars.len());
            let end = sel_end.min(chars.len());
            let mut next = String::new();
            next.extend(&chars[..start]);
            next.extend(&chars[end..]);
            self.commit_programmatic(next, start, false);
        } else if sel_start > 0 {
            let chars: Vec<char> = self.prev_text.chars().collect();
            let pos = sel_start.min(chars.len());
            let mut next = String::new();
            next.extend(&chars[..pos - 1]);
            next.extend(&chars[pos..]);
            self.commit_programmatic(next, pos - 1, false);
        }
    }

    /// Batch-converts the entire buffer from Latin to Cyrillic.
    pub fn to_cyrillic(&mut self) {
        let converted = latin_to_cyrillic(&self.prev_text);
        let len = converted.chars().count();
        self.commit_programmatic(converted, len, false);
    }

    /// Batch-converts the entire buffer from Cyrillic back to Latin.
    pub fn to_latin(&mut self) {
        let converted = cyrillic_to_latin(&self.prev_text);
        let len = converted.chars().count();
        self.commit_programmatic(converted, len, false);
    }

    /// Clears the buffer while flagging `Undo clear` until the next edit.
    pub fn clear(&mut self) {
        self.commit_programmatic(String::new(), 0, true);
    }

    /// Restores the cleared text when `can_undo_clear` is active.
    pub fn undo_clear(&mut self) {
        if self.can_undo_clear {
            self.undo();
        }
    }

    /// Steps backward one entry in `EditorHistory`.
    pub fn undo(&mut self) {
        if let Some(prev) = self.history.undo() {
            let (s, e) = (prev.selection_start, prev.selection_end);
            self.content = build_content(&prev.value, s, e);
            self.prev_text = prev.value;
            self.can_undo_clear = false;
            self.refresh_cached_metrics(s.min(e), s.max(e));
        }
    }

    /// Steps forward one entry in `EditorHistory`.
    pub fn redo(&mut self) {
        if let Some(next) = self.history.redo() {
            let (s, e) = (next.selection_start, next.selection_end);
            self.content = build_content(&next.value, s, e);
            self.prev_text = next.value;
            self.can_undo_clear = false;
            self.refresh_cached_metrics(s.min(e), s.max(e));
        }
    }

    /// Collapses selection and moves the caret to the end of the buffer (on window show/restore).
    pub fn move_caret_to_end(&mut self) {
        let cursor = self.content.cursor();
        let current_end = position_to_char_index(&self.content, cursor.position);
        let total_chars = self.char_count;
        if current_end != total_chars || cursor.selection.is_some() {
            self.content = build_content(&self.prev_text, total_chars, total_chars);
            self.selected_chars = 0;
        }
    }

    fn refresh_cached_metrics(&mut self, sel_start: usize, sel_end: usize) {
        self.char_count = self.prev_text.chars().count();
        self.word_count = count_words(&self.prev_text);
        self.selected_chars = sel_end.saturating_sub(sel_start);
    }

    fn commit_programmatic(&mut self, next_value: String, cursor_chars: usize, from_clear: bool) {
        if next_value == self.prev_text {
            return;
        }
        let (sel_start, sel_end) = capture_selection_range(&self.content);
        self.history.sync_current_selection(sel_start, sel_end);

        self.content = build_content(&next_value, cursor_chars, cursor_chars);
        self.prev_text.clone_from(&next_value);
        self.history.commit_programmatic(EditorSnapshot {
            value: next_value,
            selection_start: cursor_chars,
            selection_end: cursor_chars,
        });
        self.can_undo_clear = from_clear;
        self.refresh_cached_metrics(cursor_chars, cursor_chars);
    }
}

/// Counts whitespace-delimited words matching the JS word counter behavior.
#[must_use]
pub fn count_words(text: &str) -> usize {
    let mut words = 0usize;
    let mut in_word = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            in_word = false;
        } else if !in_word {
            in_word = true;
            words += 1;
        }
    }
    words
}

/// Converts a `text_editor::Position` (0-based line + UTF-8 byte column) into a global char index.
#[must_use]
pub fn position_to_char_index(content: &text_editor::Content, pos: Position) -> usize {
    let mut total_chars = 0usize;
    let mut lines = content.lines().enumerate().peekable();

    while let Some((idx, line)) = lines.next() {
        if idx == pos.line {
            let safe_col = clamp_utf8_boundary(&line.text, pos.column);
            return total_chars + line.text[..safe_col].chars().count();
        }
        total_chars += line.text.chars().count();
        if lines.peek().is_some() {
            let ending = if line.ending == text_editor::LineEnding::None {
                text_editor::LineEnding::default().as_str()
            } else {
                line.ending.as_str()
            };
            total_chars += ending.chars().count();
        }
    }

    total_chars
}

/// Converts a global UTF-8 character index into a `text_editor::Position` matching `content.lines()`.
#[must_use]
pub fn char_index_to_position(content: &text_editor::Content, char_idx: usize) -> Position {
    let mut remaining = char_idx;
    let mut last_line = 0usize;
    let mut last_bytes = 0usize;
    let mut lines = content.lines().enumerate().peekable();

    while let Some((idx, line)) = lines.next() {
        last_line = idx;
        last_bytes = line.text.len();

        let line_chars = line.text.chars().count();
        if remaining <= line_chars {
            let byte_col = char_offset_to_bytes(&line.text, remaining);
            return Position {
                line: idx,
                column: byte_col,
            };
        }

        remaining -= line_chars;
        if lines.peek().is_some() {
            let ending = if line.ending == text_editor::LineEnding::None {
                text_editor::LineEnding::default().as_str()
            } else {
                line.ending.as_str()
            };
            let ending_chars = ending.chars().count();
            if remaining <= ending_chars {
                return Position {
                    line: idx + 1,
                    column: 0,
                };
            }
            remaining -= ending_chars;
        }
    }

    Position {
        line: last_line,
        column: last_bytes,
    }
}

/// Returns normalized ascending `(selection_start, selection_end)` UTF-8 char indices
/// without cloning the editor buffer string.
#[must_use]
pub fn capture_selection_range(content: &text_editor::Content) -> (usize, usize) {
    let cursor = content.cursor();
    let caret = position_to_char_index(content, cursor.position);
    let anchor = cursor
        .selection
        .map_or(caret, |sel| position_to_char_index(content, sel));
    (caret.min(anchor), caret.max(anchor))
}

/// Captures an `EditorSnapshot` using normalized ascending character indices (`selection_start <= selection_end`).
#[must_use]
pub fn capture_snapshot(content: &text_editor::Content) -> EditorSnapshot {
    let (selection_start, selection_end) = capture_selection_range(content);
    EditorSnapshot {
        value: content.text(),
        selection_start,
        selection_end,
    }
}

/// Returns the active caret's UTF-8 character index.
#[must_use]
pub fn caret_char_index(content: &text_editor::Content) -> usize {
    position_to_char_index(content, content.cursor().position)
}

/// Returns the number of selected characters in `content` without cloning the text buffer.
#[must_use]
pub fn selected_char_count(content: &text_editor::Content) -> usize {
    let (start, end) = capture_selection_range(content);
    end.saturating_sub(start)
}

/// Replaces `content` with `text` and positions caret/selection at exact UTF-8 character offsets.
#[must_use]
pub fn build_content(
    text: &str,
    selection_start_chars: usize,
    selection_end_chars: usize,
) -> text_editor::Content {
    let mut content = text_editor::Content::with_text(text);
    let pos = char_index_to_position(&content, selection_start_chars);
    let selection = if selection_end_chars == selection_start_chars {
        None
    } else {
        Some(char_index_to_position(&content, selection_end_chars))
    };
    content.move_to(Cursor {
        position: pos,
        selection,
    });
    content
}

fn clamp_utf8_boundary(s: &str, byte_idx: usize) -> usize {
    let mut clamped = byte_idx.min(s.len());
    while clamped > 0 && !s.is_char_boundary(clamped) {
        clamped -= 1;
    }
    clamped
}

fn char_offset_to_bytes(s: &str, char_offset: usize) -> usize {
    s.char_indices()
        .nth(char_offset)
        .map_or(s.len(), |(byte_idx, _)| byte_idx)
}

fn step_back_bytes(s: &str, byte_end: usize, count: usize) -> usize {
    if count == 0 || byte_end == 0 {
        return byte_end;
    }
    s[..byte_end]
        .char_indices()
        .rev()
        .nth(count - 1)
        .map_or(0, |(idx, _)| idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiline_cyrillic_char_and_position_roundtrip() {
        let sample = "Привет\nмир ёж";
        let content = build_content(sample, 10, 13);
        let snap = capture_snapshot(&content);

        assert_eq!(snap.value, sample);
        assert_eq!(snap.selection_start, 10);
        assert_eq!(snap.selection_end, 13);
        assert_eq!(selected_char_count(&content), 3);
        assert_eq!(count_words(sample), 3);
    }

    #[test]
    fn caret_roundtrips_at_line_boundaries() {
        let sample = "абв\nгде";
        for idx in 0..=sample.chars().count() {
            let content = build_content(sample, idx, idx);
            let measured = caret_char_index(&content);
            assert_eq!(measured, idx);
        }
    }

    #[test]
    fn editor_state_live_typing_snippet_backspace_and_undo_clear() {
        let mut editor = EditorState::new(100);
        let mut t = 100u64;
        for ch in ['b', 'o', 'r', 's', 'h', 'h'] {
            editor.handle_action(
                text_editor::Action::Edit(text_editor::Edit::Insert(ch)),
                true,
                t,
            );
            t += 40;
        }
        assert_eq!(editor.text(), "борщ");
        assert_eq!(editor.content().text(), "борщ");
        assert_eq!(editor.char_count(), 4);
        assert_eq!(editor.word_count(), 1);

        // Overwrite a selected range while forming a digraph (`с[мир]` + `h` -> `ш`).
        editor.clear();
        editor.insert_snippet("смир");
        editor.handle_action(
            text_editor::Action::Move(text_editor::Motion::DocumentStart),
            true,
            t,
        );
        editor.handle_action(
            text_editor::Action::Move(text_editor::Motion::Right),
            true,
            t,
        );
        editor.handle_action(
            text_editor::Action::Select(text_editor::Motion::End),
            true,
            t,
        );
        editor.handle_action(
            text_editor::Action::Edit(text_editor::Edit::Insert('h')),
            true,
            t,
        );
        assert_eq!(editor.text(), "ш");
        assert_eq!(editor.content().text(), "ш");

        editor.clear();
        editor.insert_snippet("борщ");

        editor.insert_snippet("!");
        assert_eq!(editor.text(), "борщ!");

        editor.virtual_backspace();
        assert_eq!(editor.text(), "борщ");

        editor.to_latin();
        assert_eq!(editor.text(), "borshh");

        editor.to_cyrillic();
        assert_eq!(editor.text(), "борщ");

        editor.clear();
        assert_eq!(editor.text(), "");
        assert!(editor.can_undo_clear());

        editor.undo_clear();
        assert_eq!(editor.text(), "борщ");
        assert!(!editor.can_undo_clear());

        editor.undo();
        assert_eq!(editor.text(), "borshh");
        editor.redo();
        assert_eq!(editor.text(), "борщ");
    }

    #[test]
    fn caret_last_line_detection_tracks_multiline_position() {
        let mut editor = EditorState::new(10);
        assert!(editor.is_caret_on_last_line());

        editor.insert_snippet("первая\nвторая");
        assert!(editor.is_caret_on_last_line());

        editor.handle_action(
            text_editor::Action::Move(text_editor::Motion::DocumentStart),
            false,
            10,
        );
        assert!(!editor.is_caret_on_last_line());

        editor.move_caret_to_end();
        assert!(editor.is_caret_on_last_line());
    }
}
