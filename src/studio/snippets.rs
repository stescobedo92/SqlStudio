//! Snippets in the editor: Edit → Insert snippet… (Ctrl+J), the snippets in
//! the autocompletion list and in the command palette, and the placeholders
//! that Tab and Shift+Tab visit after an insertion. Inserting a snippet only
//! edits the editor text. Nothing here runs SQL.
use super::{Ctx, Studio};
use crate::workbench::{Dialog, Prompt};
use sql_studio::{
    completion::{Item, ItemKind},
    editor::Editor,
    snippets::{self, Dialect, Snippet, Tabstops, UserSnippet},
};
use std::ops::Range;

/// The editor's size limit, as for typing and pasting.
const EDITOR_LIMIT: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The range is not in the text.
    Range,
    /// The text would exceed the editor's 4 MiB.
    TooLarge,
}

/// Inserts a snippet over `range` as one undo step and selects its first
/// placeholder. Lines after the first take the indentation of the caret line.
pub fn place(
    editor: &mut Editor,
    range: Range<usize>,
    body: &str,
) -> Result<Option<Tabstops>, Refusal> {
    let text = &editor.text;
    if range.start > range.end
        || range.end > text.len()
        || !text.is_char_boundary(range.start)
        || !text.is_char_boundary(range.end)
    {
        return Err(Refusal::Range);
    }
    let line = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
    let indent: String = text[line..range.start]
        .chars()
        .take_while(|c| matches!(c, ' ' | '\t'))
        .collect();
    let expansion = snippets::expand(body, &indent);
    if text.len() - range.len() + expansion.text.len() > EDITOR_LIMIT {
        return Err(Refusal::TooLarge);
    }
    editor.edit(range.clone(), &expansion.text);
    let stops = Tabstops::new(&expansion, range.start, &editor.text);
    match &stops {
        Some(stops) => editor.select(stops.current()),
        None => editor.place(range.start + expansion.exit, false),
    }
    Ok(stops)
}

/// Tab, Shift+Tab, Enter on the last placeholder and Esc while a snippet is
/// active. Returns true when the key was used.
pub fn navigate(editor: &mut Editor, stops: &mut Option<Tabstops>, key: &str, shift: bool) -> bool {
    let Some(active) = stops else {
        return false;
    };
    match key {
        "tab" if shift => editor.select(active.back()),
        "tab" => match active.forward() {
            Some(range) => editor.select(range),
            None => {
                editor.place(active.exit(), false);
                *stops = None;
            }
        },
        "enter" if active.is_last() => {
            editor.place(active.exit(), false);
            *stops = None;
        }
        "escape" => *stops = None,
        _ => return false,
    }
    true
}

/// Snippets as autocompletion items, matched by their prefix.
pub fn completion_items(list: &[Snippet]) -> Vec<Item> {
    list.iter()
        .map(|s| Item {
            name: s.prefix.clone(),
            insert: s.body.clone(),
            kind: ItemKind::Snippet,
            detail: s.title.clone(),
        })
        .collect()
}

#[derive(Default)]
pub struct Snippets {
    /// The user's snippets, read from snippets.json on first use.
    pub user: Vec<UserSnippet>,
    loaded: bool,
    /// snippets.json could not be read, so it is never overwritten.
    broken: bool,
    /// The user snippet the Snippet dialog edits, or `None` for a new one.
    pub editing: Option<usize>,
    /// The SQL the Snippet dialog saves.
    pub body: String,
    /// The active snippet's placeholders, with the connection and tab they belong to.
    pub stops: Option<((u64, usize), Tabstops)>,
}

impl Studio {
    pub fn dialect(&self) -> Dialect {
        if self.conn().demo() {
            Dialect::Sqlite
        } else {
            Dialect::TSql
        }
    }

    /// Reads snippets.json once. The UI test never touches the real file.
    pub fn load_snippets(&mut self) {
        if std::mem::replace(&mut self.snippets.loaded, true) || self.checking_ui {
            return;
        }
        match snippets::load() {
            Ok(list) => self.snippets.user = list,
            Err(_) => {
                self.snippets.broken = true;
                let t = self.t();
                self.notice = Some((
                    t(
                        "Could not load snippets.json. Fix or delete it to keep your snippets.",
                        "No se pudo cargar snippets.json. Corrígelo o elimínalo para guardar fragmentos.",
                    )
                    .into(),
                    true,
                ));
            }
        }
    }

    /// The user's snippets and the built-in ones for this connection.
    pub fn snippet_list(&self) -> Vec<Snippet> {
        snippets::available(&self.snippets.user, self.dialect(), self.t())
    }

    /// Inserts a snippet over `range`, or over the selection, and starts its
    /// placeholders. Nothing runs.
    pub fn insert_snippet(&mut self, range: Option<Range<usize>>, body: &str) {
        let t = self.t();
        let m = self.metrics();
        let owner = (self.conn().id, self.conn().active);
        let doc = self.doc_mut();
        let range = range.unwrap_or_else(|| doc.editor.selection());
        match place(&mut doc.editor, range, body) {
            Ok(stops) => {
                doc.set_dirty(true);
                doc.editor.reveal(m.lines, m.cols);
                self.snippets.stops = stops.map(|stops| (owner, stops));
                self.grid_focus = false;
            }
            Err(Refusal::TooLarge) => self.error(t(
                "Files are limited to 4 MiB.",
                "El editor admite hasta 4 MiB por archivo.",
            )),
            Err(Refusal::Range) => {}
        }
    }

    /// Keys for an active snippet in the editor. True when the key was used.
    pub fn snippet_key(&mut self, key: &str, ctrl: bool, shift: bool) -> bool {
        let owner = (self.conn().id, self.conn().active);
        if ctrl
            || self
                .snippets
                .stops
                .as_ref()
                .is_none_or(|(o, _)| *o != owner)
        {
            return false;
        }
        let m = self.metrics();
        let mut stops = self.snippets.stops.take().map(|(_, stops)| stops);
        let editor = &mut self.connections[self.current].doc_mut().editor;
        let used = navigate(editor, &mut stops, key, shift);
        editor.reveal(m.lines, m.cols);
        self.snippets.stops = stops.map(|stops| (owner, stops));
        used
    }

    /// After every input: placeholders follow the edits, and the snippet ends
    /// when the caret leaves the current one or another tab takes the editor.
    pub fn follow_snippet(&mut self) {
        let Some((owner, stops)) = &mut self.snippets.stops else {
            return;
        };
        let c = &self.connections[self.current];
        let editor = &c.doc().editor;
        if *owner != (c.id, c.active) || !stops.follow(&editor.text, editor.selection()) {
            self.snippets.stops = None;
        }
    }

    fn snippet_prompt(&mut self, fields: [Editor; 2]) {
        self.desk.prompt = Some(Prompt {
            kind: Dialog::Snippet,
            fields,
            focus: 0,
            error: String::new(),
        });
        self.desk.composing = false;
        self.grid_focus = false;
    }

    /// Edit → Save selection as snippet…
    pub fn save_selection(&mut self) {
        let t = self.t();
        self.load_snippets();
        let body = self.doc().editor.selected().to_owned();
        let problem = if body.trim().is_empty() {
            Some(t(
                "Select the SQL to save as a snippet.",
                "Selecciona el SQL que quieres guardar como fragmento.",
            ))
        } else if body.len() > snippets::MAX_BODY {
            Some(snippets::Problem::Body.message(t))
        } else {
            None
        };
        if let Some(problem) = problem {
            self.notice = Some((problem.into(), true));
            return;
        }
        self.snippets.editing = None;
        self.snippets.body = body;
        self.snippet_prompt(Default::default());
    }

    /// Edit in the snippet picker: the title and prefix of a user snippet.
    pub fn edit_snippet(&mut self, index: usize) {
        let Some(snippet) = self.snippets.user.get(index) else {
            return;
        };
        let mut fields = [Editor::new(&snippet.title), Editor::new(&snippet.prefix)];
        for field in &mut fields {
            field.key("end", false, false, false);
        }
        self.snippets.editing = Some(index);
        self.snippets.body = snippet.body.clone();
        self.snippet_prompt(fields);
    }

    /// Accept in the Snippet dialog. Returns the problem to show otherwise.
    pub fn accept_snippet(&mut self, form: &Prompt) -> Result<(), String> {
        let t = self.t();
        let snippet = UserSnippet {
            title: form.fields[0].text.trim().into(),
            prefix: form.fields[1].text.trim().into(),
            body: self.snippets.body.clone(),
        };
        let mut list = self.snippets.user.clone();
        snippets::upsert(&mut list, self.snippets.editing, snippet)
            .map_err(|problem| problem.message(t).to_owned())?;
        self.store_snippets(list)?;
        self.snippets.body.clear();
        self.notice = Some((t("Snippet saved.", "Fragmento guardado.").into(), false));
        Ok(())
    }

    /// Delete in the snippet picker, after its confirmation.
    pub fn delete_snippet(&mut self, index: usize) {
        let mut list = self.snippets.user.clone();
        if index >= list.len() {
            return;
        }
        list.remove(index);
        let t = self.t();
        self.notice = Some(match self.store_snippets(list) {
            Ok(()) => (t("Snippet deleted.", "Fragmento eliminado.").into(), false),
            Err(problem) => (problem, true),
        });
    }

    /// Writes the list and keeps it. On failure the previous list stays.
    fn store_snippets(&mut self, list: Vec<UserSnippet>) -> Result<(), String> {
        let t = self.t();
        if self.snippets.broken {
            return Err(t(
                "Fix or delete snippets.json first. SQL Studio never replaces a file it cannot read.",
                "Corrige o elimina antes snippets.json. SQL Studio nunca reemplaza un archivo que no puede leer.",
            )
            .into());
        }
        if !self.checking_ui {
            snippets::save(&list).map_err(|e| {
                format!(
                    "{} {e}",
                    t(
                        "Could not save snippets.json.",
                        "No se pudo guardar snippets.json."
                    )
                )
            })?;
        }
        self.snippets.user = list;
        self.refresh_palette(false);
        Ok(())
    }

    /// Opens the picker on Ctrl+J, after loading the user's snippets.
    pub fn open_snippets(&mut self, ctx: &mut Ctx<'_>) {
        self.load_snippets();
        self.open_palette(crate::palette::Mode::Snippets, ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{Connection, Status};
    use sql_studio::{db::Auth, preferences::Language, profiles::Profile};

    fn update() -> &'static str {
        snippets::BUILTIN
            .iter()
            .find(|b| b.prefix == "upd")
            .unwrap()
            .tsql
    }

    #[test]
    fn inserting_a_snippet_only_edits_the_text() {
        let mut c = Connection::new(
            Profile {
                server: "db.example.com".into(),
                auth: Auth::Windows,
                ..Profile::demo()
            },
            Language::En.translator(),
        );
        let editor = &mut c.doc_mut().editor;
        *editor = Editor::new("SELECT 1;\n    upd");
        let end = editor.text.len();
        let stops = place(editor, end - 3..end, update()).unwrap().unwrap();
        let text = editor.text.clone();
        assert!(text.starts_with("SELECT 1;\n    BEGIN TRANSACTION;\n"));
        // Every later line keeps the indentation of the line it started on.
        assert!(text.contains("\n    UPDATE dbo.TableName\n    SET ColumnName"));
        assert_eq!(editor.selected(), "dbo.TableName");
        assert_eq!(stops.current(), editor.selection());
        // Nothing ran: no request, no result, no history entry.
        assert!(!c.busy && c.run.is_none());
        let doc = c.doc();
        assert!(matches!(doc.status, Status::Ready) && doc.result.sets.is_empty());
        // One undo step takes the whole snippet back.
        let editor = &mut c.doc_mut().editor;
        editor.history(false);
        assert_eq!(editor.text, "SELECT 1;\n    upd");
        assert_eq!(place(editor, 4..99, "x"), Err(Refusal::Range));
        let mut plain = Editor::new("");
        assert_eq!(place(&mut plain, 0..0, "GO"), Ok(None));
        assert_eq!((plain.text.as_str(), plain.cursor), ("GO", 2));
        let mut full = Editor::new(&"x".repeat(EDITOR_LIMIT - 2));
        assert_eq!(place(&mut full, 0..0, "abc"), Err(Refusal::TooLarge));
    }

    #[test]
    fn tab_visits_placeholders_and_indents_again_after_the_last() {
        let mut editor = Editor::default();
        let mut stops = place(&mut editor, 0..0, "SET ${1:c} = ${2:v};$0\n").unwrap();
        let text = editor.text.clone();
        assert!(navigate(&mut editor, &mut stops, "tab", false));
        assert_eq!(
            (editor.selected(), editor.text.as_str()),
            ("v", text.as_str())
        );
        assert!(navigate(&mut editor, &mut stops, "tab", true));
        assert_eq!(editor.selected(), "c");
        // Enter before the last placeholder is an ordinary new line.
        assert!(!navigate(&mut editor, &mut stops, "enter", false));
        // Other keys keep their meaning.
        assert!(!navigate(&mut editor, &mut stops, "left", false));
        navigate(&mut editor, &mut stops, "tab", false);
        // Enter on the last placeholder ends the snippet at $0, without a new line.
        assert!(navigate(&mut editor, &mut stops, "enter", false));
        assert!(stops.is_none());
        assert_eq!((editor.text.as_str(), editor.cursor), (text.as_str(), 10));
        assert!(!navigate(&mut editor, &mut stops, "tab", false));
        // With no snippet active, Tab indents as before.
        editor.key("tab", false, false, true);
        assert_eq!(editor.text, "SET c = v;    \n");
        // Tab after the last placeholder also ends it; Esc ends it anywhere.
        let mut editor = Editor::default();
        let mut stops = place(&mut editor, 0..0, "${1:a} ${2:b}").unwrap();
        navigate(&mut editor, &mut stops, "tab", false);
        assert!(navigate(&mut editor, &mut stops, "tab", false));
        assert!(stops.is_none() && editor.cursor == editor.text.len());
        let mut stops = place(&mut editor, 0..0, "${1:x}").unwrap();
        assert!(navigate(&mut editor, &mut stops, "escape", false));
        assert!(stops.is_none() && editor.selected() == "x");
    }

    #[test]
    fn snippets_join_the_completion_list_after_keywords() {
        let t = Language::En.translator();
        let list = snippets::available(&[], Dialect::TSql, t);
        let items = completion_items(&list);
        assert_eq!(items.len(), list.len());
        let update = items.iter().find(|i| i.name == "upd").unwrap();
        assert_eq!(update.kind, ItemKind::Snippet);
        assert_eq!(update.detail, "Update rows in a transaction");
        let mut all = items;
        all.push(Item {
            name: "UPDATE".into(),
            insert: "UPDATE".into(),
            kind: ItemKind::Keyword,
            detail: String::new(),
        });
        let ranked = sql_studio::completion::rank(all, "upd", 10);
        let names: Vec<_> = ranked.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["UPDATE", "upd"]);
    }
}
