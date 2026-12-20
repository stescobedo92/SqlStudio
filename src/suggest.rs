//! The autocompletion popup in the editor. Column lists come from a fixed,
//! parameterized metadata request that only starts while the connection is
//! idle. Accepting a suggestion only inserts text, a snippet included.
//! Nothing here runs a query.
use crate::studio::{Connection, Ctx, Studio};
use sql_studio::{
    completion::{self, Catalog, Column, Item, ItemKind, Scope},
    db::Request,
    editor::Editor,
};
use std::ops::Range;

/// Visible rows.
pub const ROWS: usize = 8;

/// A cached column list belongs to one connection, database and object.
pub type Key = (String, String, String);

pub fn column_key(database: &str, schema: &str, name: &str) -> Key {
    // Names compare without case under SQL Server's default collations.
    (
        database.to_lowercase(),
        schema.to_lowercase(),
        name.to_lowercase(),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// Ctrl+Space.
    Manual,
    /// One character typed in the editor.
    Typed(char),
    /// The text or the caret changed while the popup was open.
    Refresh,
    /// A column list arrived.
    Loaded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Close,
    Moved,
    Accept(usize),
    Pass,
}

pub struct Popup {
    pub items: Vec<Item>,
    pub selected: usize,
    pub top: usize,
    /// The editor bytes an accepted item replaces.
    pub range: Range<usize>,
    pub manual: bool,
    /// Columns are still loading for this list.
    pub waiting: bool,
    /// The connection is busy, so only cached columns are shown.
    pub busy: bool,
    /// Connection id and tab the popup belongs to.
    pub owner: (u64, usize),
    cursor: usize,
    length: usize,
}

impl Popup {
    /// Keys while the popup is open. Anything it does not use passes through.
    pub fn key(&mut self, key: &str, ctrl: bool, shift: bool) -> Step {
        let count = self.items.len();
        if key == "escape" {
            return Step::Close;
        }
        if ctrl || count == 0 {
            return Step::Pass;
        }
        self.selected = match key {
            "up" => (self.selected + count - 1) % count,
            "down" => (self.selected + 1) % count,
            "pageup" => self.selected.saturating_sub(ROWS),
            "pagedown" => (self.selected + ROWS).min(count - 1),
            "enter" | "tab" if !shift => return Step::Accept(self.selected),
            _ => return Step::Pass,
        };
        self.reveal();
        Step::Moved
    }

    fn reveal(&mut self) {
        self.top = self
            .top
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(ROWS));
    }
}

/// Replaces `range` with `text` as one undoable edit and leaves the caret after it.
pub fn replace(editor: &mut Editor, range: Range<usize>, text: &str) -> bool {
    if range.start > range.end
        || !editor.text.is_char_boundary(range.start)
        || !editor.text.is_char_boundary(range.end)
    {
        return false;
    }
    editor.place(range.start, false);
    editor.place(range.end, true);
    editor.replace(text, true);
    true
}

impl Connection {
    pub fn cached_columns(&self, schema: &str, name: &str) -> Option<&[Column]> {
        self.columns
            .get(&column_key(&self.database, schema, name))
            .map(Vec::as_slice)
    }
}

impl Studio {
    /// The editor has the keyboard and no dialog or menu covers it.
    pub fn editing(&self) -> bool {
        !self.grid_focus
            && !self.desk.composing
            && self.desk.prompt.is_none()
            && self.form.is_none()
            && self.menu.is_none()
            && self.confirm.is_none()
            && !self.about
            && !self.queries.open
            && !self.updating_vault
            && self.palette.is_none()
            && self.compare.is_none()
    }

    pub fn complete(&mut self, trigger: Trigger, ctx: &mut Ctx<'_>) {
        let owner = (self.conn().id, self.conn().active);
        let previous = self.completion.take().filter(|p| p.owner == owner);
        if !self.editing() || !self.doc().editor.selection().is_empty() {
            return;
        }
        self.load_snippets();
        let snippets = self.snippet_list();
        let editor = &self.doc().editor;
        let (text, cursor) = (editor.text.as_str(), editor.cursor);
        let Some(site) = completion::site(text, cursor) else {
            return;
        };
        let manual = trigger == Trigger::Manual
            || previous
                .as_ref()
                .is_some_and(|p| p.manual && p.range.start == site.range.start);
        let auto = !matches!(site.scope, Scope::Any);
        let dismissed = self.dismissed == Some((owner, site.range.start));
        let open = match trigger {
            Trigger::Manual => true,
            Trigger::Typed('.') => auto && !dismissed,
            Trigger::Typed(c) if c.is_alphanumeric() || matches!(c, '_' | '[' | '"') => {
                manual || auto && !dismissed
            }
            Trigger::Typed(_) => false,
            Trigger::Refresh | Trigger::Loaded => previous.is_some() && (manual || auto),
        };
        if !open {
            return;
        }
        let c = self.conn();
        let catalog = Catalog {
            objects: &c.objects,
            demo: c.demo(),
            database: &c.database,
        };
        let sources = completion::sources(text, cursor);
        let columns = |schema: &str, name: &str| c.cached_columns(schema, name);
        let (mut items, missing) = completion::suggest(&site, &sources, &catalog, cursor, &columns);
        // A snippet is a statement: it joins the list where any word may go.
        if site.scope == Scope::Any && site.quote.is_none() {
            items.extend(crate::studio::snippets::completion_items(&snippets));
        }
        let items = completion::rank(items, &site.prefix, 200);
        let idle = !c.busy && !c.cancelling && c.driver.is_some() && c.opening.is_none();
        let fetching = c.lookup.is_some();
        if items.is_empty() && (missing.is_empty() || !idle && !fetching) {
            return;
        }
        let selected = previous
            .as_ref()
            .and_then(|p| p.items.get(p.selected))
            .and_then(|old| items.iter().position(|i| i == old))
            .unwrap_or(0);
        let mut popup = Popup {
            waiting: !missing.is_empty() && (idle || fetching),
            busy: !missing.is_empty() && !idle && !fetching,
            items,
            selected,
            top: previous.map_or(0, |p| p.top),
            range: site.range,
            manual,
            owner,
            cursor,
            length: text.len(),
        };
        popup.reveal();
        self.completion = Some(popup);
        if idle && let Some((schema, name)) = missing.into_iter().next() {
            self.lookup_columns(schema, name, ctx);
        }
    }

    /// After any key: keep an open popup in step with the text and the caret.
    pub fn after_key(&mut self, ctx: &mut Ctx<'_>) {
        let Some(p) = &self.completion else {
            return;
        };
        let editor = &self.doc().editor;
        if !self.editing() {
            self.completion = None;
        } else if p.cursor != editor.cursor || p.length != editor.text.len() {
            self.complete(Trigger::Refresh, ctx);
        }
    }

    /// Returns true when the popup used the key.
    pub fn completion_key(&mut self, key: &str, ctrl: bool, shift: bool) -> bool {
        let Some(popup) = &mut self.completion else {
            return false;
        };
        match popup.key(key, ctrl, shift) {
            Step::Close => {
                let owner = popup.owner;
                self.dismissed = Some((owner, popup.range.start));
                self.completion = None;
                true
            }
            Step::Moved => true,
            Step::Accept(index) => {
                self.accept_completion(index);
                true
            }
            Step::Pass => {
                if ctrl && key != " " || matches!(key, "enter" | "tab") {
                    self.completion = None;
                }
                false
            }
        }
    }

    pub fn accept_completion(&mut self, index: usize) {
        let Some(popup) = self.completion.take() else {
            return;
        };
        let Some(item) = popup.items.get(index) else {
            return;
        };
        if popup.owner != (self.conn().id, self.conn().active) {
            return;
        }
        if item.kind == ItemKind::Snippet {
            let body = item.insert.clone();
            return self.insert_snippet(Some(popup.range.clone()), &body);
        }
        let m = self.metrics();
        let doc = self.doc_mut();
        if replace(&mut doc.editor, popup.range, &item.insert) {
            doc.editor.reveal(m.lines, m.cols);
            doc.set_dirty(true);
        }
    }

    // Only while idle, one object at a time, never for the user's own query.
    fn lookup_columns(&mut self, schema: String, name: String, ctx: &mut Ctx<'_>) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static TICKET: AtomicU64 = AtomicU64::new(1);
        let language = self.preferences.language;
        let c = self.conn_mut();
        let key = column_key(&c.database, &schema, &name);
        if c.busy || c.cancelling || c.opening.is_some() || c.columns.contains_key(&key) {
            return;
        }
        let Some(driver) = &c.driver else {
            return;
        };
        let task = driver.send_localized(Request::Columns { schema, name }, language);
        let ticket = TICKET.fetch_add(1, Ordering::Relaxed);
        let id = c.id;
        c.busy = true;
        c.lookup = Some((ticket, key));
        ctx.spawn(task, move |s, result, ctx| {
            let Some(i) = s.index_of(id) else {
                return;
            };
            let c = &mut s.connections[i];
            let Some((_, key)) = c.lookup.take_if(|(n, _)| *n == ticket) else {
                return;
            };
            c.busy = false;
            c.cancelling = false;
            match result {
                Ok(reply) => {
                    if !reply.connected {
                        c.driver = None;
                    }
                    // A failed lookup caches an empty list until the next refresh.
                    if reply.connected && !reply.cancelled && reply.database.to_lowercase() == key.0
                    {
                        let columns = if reply.error.is_none() {
                            reply
                                .objects
                                .into_iter()
                                .filter(|o| o.kind == "column")
                                .map(|o| Column {
                                    name: o.name,
                                    kind: o.schema,
                                })
                                .collect()
                        } else {
                            vec![]
                        };
                        c.columns.insert(key, columns);
                    }
                }
                Err(_) => c.driver = None,
            }
            s.after_lookup(i, ctx);
            if s.current == i {
                s.complete(Trigger::Loaded, ctx);
            }
            ctx.notify();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sql_studio::{
        completion::ItemKind,
        db::{Auth, DbObject},
        preferences::Language,
        profiles::Profile,
    };

    fn popup(items: usize) -> Popup {
        Popup {
            items: (0..items)
                .map(|n| Item {
                    name: format!("c{n}"),
                    insert: format!("c{n}"),
                    kind: ItemKind::Column,
                    detail: String::new(),
                })
                .collect(),
            selected: 0,
            top: 0,
            range: 0..0,
            manual: false,
            waiting: false,
            busy: false,
            owner: (1, 0),
            cursor: 0,
            length: 0,
        }
    }

    #[test]
    fn popup_keys_move_accept_close_and_pass_the_rest() {
        let mut p = popup(12);
        assert_eq!(p.key("down", false, false), Step::Moved);
        assert_eq!(p.key("enter", false, false), Step::Accept(1));
        assert_eq!(p.key("up", false, false), Step::Moved);
        assert_eq!(p.key("up", false, false), Step::Moved);
        assert_eq!((p.selected, p.top), (11, 4));
        assert_eq!(p.key("down", false, false), Step::Moved);
        assert_eq!(p.selected, 0);
        assert_eq!(p.key("pagedown", false, false), Step::Moved);
        assert_eq!(p.key("tab", false, false), Step::Accept(8));
        assert_eq!(p.key("escape", false, false), Step::Close);
        // Ctrl+Enter still runs, Shift+Tab and editing keys keep their meaning.
        for (key, ctrl, shift) in [
            ("enter", true, false),
            ("tab", false, true),
            ("left", false, false),
            ("backspace", false, false),
            ("home", false, false),
        ] {
            assert_eq!(p.key(key, ctrl, shift), Step::Pass, "{key}");
        }
        let mut empty = popup(0);
        assert_eq!(empty.key("enter", false, false), Step::Pass);
        assert_eq!(empty.key("down", false, false), Step::Pass);
        assert_eq!(empty.key("escape", false, false), Step::Close);
    }

    #[test]
    fn accepting_replaces_the_typed_name_as_one_edit() {
        let mut e = Editor::new("SELECT o.Cus FROM Orders o");
        e.place(12, false);
        assert!(replace(&mut e, 9..12, "[Customer Name]"));
        assert_eq!(e.text, "SELECT o.[Customer Name] FROM Orders o");
        assert_eq!(e.cursor, 24);
        e.history(false);
        assert_eq!(e.text, "SELECT o.Cus FROM Orders o");
        assert!(!replace(&mut e, 20..99, "x"));
        let mut multi = Editor::new("SELECT é");
        assert!(!replace(&mut multi, 8..9, "x"));
        assert_eq!(multi.text, "SELECT é");
    }

    #[test]
    fn column_cache_is_per_database_and_cleared_with_the_catalog() {
        let mut c = Connection::new(
            Profile {
                server: "localhost".into(),
                auth: Auth::Windows,
                ..Profile::demo()
            },
            Language::En.translator(),
        );
        c.database = "Shop".into();
        let columns = vec![Column {
            name: "Id".into(),
            kind: "int".into(),
        }];
        c.columns
            .insert(column_key("Shop", "dbo", "Orders"), columns.clone());
        assert_eq!(c.cached_columns("dbo", "Orders"), Some(&columns[..]));
        assert_eq!(c.cached_columns("DBO", "orders"), Some(&columns[..]));
        c.database = "Archive".into();
        assert_eq!(c.cached_columns("dbo", "Orders"), None);
        c.database = "Shop".into();
        // Refresh catalog and a database switch both load a new catalog.
        c.set_catalog(
            vec!["Shop".into()],
            vec![DbObject {
                schema: "dbo".into(),
                name: "Orders".into(),
                kind: "table".into(),
            }],
        );
        assert_eq!(c.cached_columns("dbo", "Orders"), None);
        assert!(c.columns.is_empty() && c.lookup.is_none());
    }
}
