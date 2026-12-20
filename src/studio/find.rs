//! Find and replace in the active SQL editor, Go to line and the jump to a failing line.
use super::*;
use sql_studio::editor::{find_all, source_line};
use std::ops::Range;

const FIELD_LIMIT: usize = 4096;
const EDITOR_LIMIT: usize = 4 * 1024 * 1024;

#[derive(Default)]
pub struct Find {
    /// The text to find and its replacement. Both are single lines.
    pub fields: [Editor; 2],
    pub focus: usize,
    /// Keys and typing go to the bar instead of the editor.
    pub focused: bool,
    pub replacing: bool,
    pub case: bool,
    pub word: bool,
    pub matches: Vec<Range<usize>>,
}

impl Find {
    pub fn query(&self) -> &str {
        &self.fields[0].text
    }

    pub fn refresh(&mut self, text: &str) {
        self.matches = find_all(text, self.query(), self.case, self.word);
    }

    /// Position of the match that is exactly the selection.
    pub fn current(&self, selection: &Range<usize>) -> Option<usize> {
        self.matches
            .binary_search_by_key(&selection.start, |m| m.start)
            .ok()
            .filter(|&i| self.matches[i] == *selection)
    }

    /// The next match after the selection, or the previous one before it, wrapping around.
    pub fn step(&self, selection: &Range<usize>, forward: bool) -> Option<Range<usize>> {
        let found = if forward {
            self.matches
                .iter()
                .find(|m| m.start >= selection.end)
                .or(self.matches.first())
        } else {
            self.matches
                .iter()
                .rev()
                .find(|m| m.end <= selection.start)
                .or(self.matches.last())
        };
        found.cloned()
    }

    /// The first match at or after `at`, wrapping around. Used while typing.
    pub fn from(&self, at: usize) -> Option<Range<usize>> {
        self.matches
            .iter()
            .find(|m| m.start >= at)
            .or(self.matches.first())
            .cloned()
    }
}

/// Text that no longer fits the 4 MiB editor after replacing `matches` with `with`.
pub fn too_large(len: usize, matches: &[Range<usize>], with: &str) -> bool {
    let removed: usize = matches.iter().map(|m| m.len()).sum();
    len - removed + matches.len() * with.len() > EDITOR_LIMIT
}

impl Studio {
    pub fn find_focused(&self) -> bool {
        self.find.as_ref().is_some_and(|f| f.focused)
    }

    pub fn open_find(&mut self, replace: bool) {
        self.grid_focus = false;
        let selected = self.doc().editor.selected().to_owned();
        let find = self.find.get_or_insert_with(Find::default);
        find.replacing = replace;
        if !selected.is_empty() && !selected.contains('\n') && selected.len() <= FIELD_LIMIT {
            find.fields[0] = Editor::new(&selected);
        }
        find.focus = usize::from(replace && !find.query().is_empty());
        find.focused = true;
        let field = &mut find.fields[find.focus];
        field.select(0..field.text.len());
        self.refresh_find();
    }

    pub fn close_find(&mut self) {
        self.find = None;
        self.grid_focus = false;
    }

    /// Recomputes the matches for the active editor. Inputs call this after every change.
    pub fn refresh_find(&mut self) {
        let Some(mut find) = self.find.take() else {
            return;
        };
        find.refresh(&self.doc().editor.text);
        self.find = Some(find);
    }

    fn show(&mut self, range: Range<usize>) {
        let m = self.metrics();
        let editor = &mut self.doc_mut().editor;
        editor.select(range);
        editor.reveal(m.lines, m.cols);
    }

    pub fn find_step(&mut self, forward: bool) {
        self.refresh_find();
        let selection = self.doc().editor.selection();
        if let Some(next) = self.find.as_ref().and_then(|f| f.step(&selection, forward)) {
            self.show(next);
        }
    }

    /// Typing in the bar selects the first match from where the selection starts.
    fn find_typed(&mut self) {
        self.refresh_find();
        let start = self.doc().editor.selection().start;
        if let Some(found) = self.find.as_ref().and_then(|f| f.from(start)) {
            self.show(found);
        }
    }

    pub fn find_insert(&mut self, text: &str) {
        let Some(find) = &mut self.find else {
            return;
        };
        let field = &mut find.fields[find.focus];
        if text.contains(['\n', '\r', '\0'])
            || field.text.len() - field.selection().len() + text.len() > FIELD_LIMIT
        {
            return;
        }
        field.replace(text, false);
        if find.focus == 0 {
            self.find_typed();
        }
    }

    /// Keys for a focused bar. Shortcuts such as F5 are handled before this.
    pub fn find_key(&mut self, key: &str, ctrl: bool, shift: bool) {
        let Some(find) = &mut self.find else {
            return;
        };
        match key {
            "enter" => self.find_step(!shift),
            "tab" if find.replacing => find.focus = 1 - find.focus,
            "tab" | "up" | "down" | "pageup" | "pagedown" => {}
            _ => {
                let field = &mut find.fields[find.focus];
                let before = field.text.len();
                field.key(key, ctrl, shift, false);
                if find.focus == 0 && (field.text.len() != before || key == "delete") {
                    self.find_typed();
                }
            }
        }
    }

    pub fn find_option(&mut self, word: bool) {
        if let Some(find) = &mut self.find {
            if word {
                find.word = !find.word;
            } else {
                find.case = !find.case;
            }
        }
        self.find_typed();
    }

    /// Replaces the selected match and moves on, or finds the next one first.
    pub fn replace_one(&mut self) {
        self.refresh_find();
        let selection = self.doc().editor.selection();
        let Some(find) = &self.find else {
            return;
        };
        if find.current(&selection).is_none() {
            return self.find_step(true);
        }
        let with = find.fields[1].text.clone();
        if too_large(self.doc().editor.text.len(), &[selection], &with) {
            return self.limit();
        }
        let doc = self.doc_mut();
        doc.editor.replace(&with, true);
        doc.set_dirty(true);
        self.refresh_find();
        let at = self.doc().editor.cursor;
        if let Some(next) = self.find.as_ref().and_then(|f| f.from(at)) {
            self.show(next);
        }
    }

    /// Replaces every match as one undo step.
    pub fn replace_all(&mut self) {
        self.refresh_find();
        let Some(find) = &self.find else {
            return;
        };
        if find.matches.is_empty() {
            return;
        }
        let (matches, with) = (find.matches.clone(), find.fields[1].text.clone());
        if too_large(self.doc().editor.text.len(), &matches, &with) {
            return self.limit();
        }
        let m = self.metrics();
        let doc = self.doc_mut();
        let count = doc.editor.replace_all(&matches, &with);
        doc.editor.reveal(m.lines, m.cols);
        doc.set_dirty(true);
        self.refresh_find();
        let t = self.t();
        self.notice = Some((
            format!(
                "{count} {}",
                if count == 1 {
                    t("replacement", "reemplazo")
                } else {
                    t("replacements", "reemplazos")
                }
            ),
            false,
        ));
    }

    fn limit(&mut self) {
        let t = self.t();
        self.notice = Some((
            t(
                "Files are limited to 4 MiB.",
                "El editor admite hasta 4 MiB por archivo.",
            )
            .into(),
            true,
        ));
    }

    /// Moves to a 0-based line and gives the editor the focus.
    pub fn go_to(&mut self, line: usize) {
        let m = self.metrics();
        if let Some(find) = &mut self.find {
            find.focused = false;
        }
        self.grid_focus = false;
        let editor = &mut self.doc_mut().editor;
        editor.goto_line(line);
        editor.reveal(m.lines, m.cols);
    }

    /// The editor line of the last error, outside a procedure, when there is one.
    pub fn error_target(&self) -> Option<usize> {
        let d = self.doc();
        let line = d
            .result
            .error_line
            .filter(|_| d.result.error.is_some() && !d.result.cancelled)?;
        Some(source_line(d.origin, line))
    }

    pub fn go_to_error(&mut self) {
        if let Some(line) = self.error_target() {
            self.go_to(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_wrap_around_and_typing_starts_at_the_selection() {
        let mut find = Find::default();
        find.fields[0] = Editor::new("ab");
        find.refresh("ab ab ab");
        assert_eq!(find.matches, [0..2, 3..5, 6..8]);
        assert_eq!(find.step(&(0..2), true), Some(3..5));
        assert_eq!(find.step(&(6..8), true), Some(0..2));
        assert_eq!(find.step(&(3..5), false), Some(0..2));
        assert_eq!(find.step(&(0..2), false), Some(6..8));
        assert_eq!(find.step(&(4..4), true), Some(6..8));
        assert_eq!(find.from(3), Some(3..5));
        assert_eq!(find.from(7), Some(0..2));
        assert_eq!(find.current(&(3..5)), Some(1));
        assert_eq!(find.current(&(3..4)), None);
        find.fields[0] = Editor::new("AB");
        find.case = true;
        find.refresh("ab ab ab");
        assert_eq!((find.step(&(0..0), true), find.from(0)), (None, None));
    }

    #[test]
    fn replacements_respect_the_editor_limit() {
        assert!(!too_large(10, &[Range { start: 0, end: 2 }], "abc"));
        assert!(too_large(EDITOR_LIMIT, &[0..1, 5..6], "ab"));
        assert!(!too_large(
            EDITOR_LIMIT,
            &[Range { start: 0, end: 2 }],
            "ab"
        ));
    }
}
