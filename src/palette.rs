//! The command palette (Ctrl+Shift+P): one search over the menu commands, the
//! tabs, the snippets, the recent query history and the objects of the active
//! connection. The snippet picker (Ctrl+J) is the same list with snippets only.
//!
//! A command is pressed exactly like its menu item, a tab like the tab bar and
//! an object like Object Explorer, so every confirmation, the Production guard
//! and the other checks of those paths still apply. A history entry opens in
//! a new tab and a snippet is inserted in the editor. Neither ever runs.
use crate::{
    actions::Input,
    studio::{Cmd, Connection, Ctx, Menu, Studio},
};
use sql_studio::{
    editor::Editor,
    fuzzy,
    history::{Id, queries::Entry},
    preferences::Translate,
    snippets::Snippet,
};
use warpui::{TypedActionView, clipboard::ClipboardContent, keymap::Keystroke};

/// Rows kept after ranking.
pub const LIMIT: usize = 200;
/// Items remembered as recently used, newest first.
pub const RECENT: usize = 8;
/// Newest query history entries offered.
pub const HISTORY: usize = 50;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Ctrl+Shift+P: every source.
    #[default]
    Everything,
    /// Ctrl+J: snippets only.
    Snippets,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Command,
    Tab,
    Snippet,
    History,
    Object,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Pressed like the menu item, tab or Object Explorer row it comes from.
    Press(Cmd),
    /// Opens the query history entry in a new tab without running it.
    History(Id),
    /// Inserts the snippet in the editor. `user` is its index among the
    /// user's snippets, for Edit and Delete.
    Snippet { body: String, user: Option<usize> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub kind: Kind,
    /// The kind as shown, such as `command` or `table`.
    pub tag: &'static str,
    pub label: String,
    /// The menu, object type or database beside the label.
    pub detail: String,
    /// A shortcut, a check mark for an option that is on, or a snippet's
    /// prefix, which matches like the label.
    pub hint: String,
    pub action: Action,
    /// Identifies the item in the recently used list.
    pub key: String,
}

/// Every enabled item of the menus, in menu order. Submenus, disabled items
/// and the palette itself are left out.
pub fn commands(
    menus: &[(Menu, &str)],
    items: impl Fn(Menu) -> Vec<(String, &'static str, Cmd)>,
    t: Translate,
) -> Vec<Item> {
    let mut list = vec![];
    for &(menu, name) in menus {
        for (label, hint, cmd) in items(menu) {
            if matches!(cmd, Cmd::Nothing | Cmd::OpenMenu(_) | Cmd::Palette) {
                continue;
            }
            list.push(Item {
                kind: Kind::Command,
                tag: t("command", "comando"),
                key: format!("command:{cmd:?}"),
                label,
                detail: name.to_owned(),
                hint: hint.to_owned(),
                action: Action::Press(cmd),
            });
        }
    }
    list
}

/// The other tabs of the connection.
pub fn tabs(c: &Connection, t: Translate) -> Vec<Item> {
    c.tabs
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != c.active)
        .map(|(i, doc)| {
            let label = doc.tab_label();
            Item {
                kind: Kind::Tab,
                tag: t("tab", "pestaña"),
                key: format!("tab:{label}"),
                label,
                detail: String::new(),
                hint: String::new(),
                action: Action::Press(Cmd::Tab(i)),
            }
        })
        .collect()
}

/// Objects of the active database, as Object Explorer lists them.
pub fn objects(c: &Connection, t: Translate) -> Vec<Item> {
    c.objects
        .iter()
        .enumerate()
        .filter_map(|(i, o)| {
            let tag = match o.kind.as_str() {
                "table" => t("table", "tabla"),
                "view" => t("view", "vista"),
                "proc" => t("procedure", "procedimiento"),
                "function" => t("function", "función"),
                "synonym" => t("synonym", "sinónimo"),
                "sequence" => t("sequence", "secuencia"),
                "trigger" => t("trigger", "desencadenador"),
                _ => return None,
            };
            let label = if c.demo() {
                o.name.clone()
            } else {
                format!("{}.{}", o.schema, o.name)
            };
            Some(Item {
                kind: Kind::Object,
                tag,
                key: format!("object:{}:{}:{label}", c.id, c.database),
                label,
                detail: c.database.clone(),
                hint: String::new(),
                action: Action::Press(Cmd::Object(i)),
            })
        })
        .collect()
}

/// The newest complete entries of the query history. A truncated entry can
/// only be copied from the history dialog, so it is left out.
pub fn history(entries: &[Entry], t: Translate) -> Vec<Item> {
    entries
        .iter()
        .filter(|e| !e.truncated)
        .take(HISTORY)
        .map(|e| Item {
            kind: Kind::History,
            tag: t("history", "historial"),
            key: format!(
                "history:{}",
                e.id.iter().map(|b| format!("{b:02x}")).collect::<String>()
            ),
            label: e.title().to_owned(),
            detail: if e.server.is_empty() {
                t("Local sample", "Ejemplo local").into()
            } else {
                e.database.clone()
            },
            hint: String::new(),
            action: Action::History(e.id),
        })
        .collect()
}

/// Snippets, matched by title and by prefix.
pub fn snippets(list: &[Snippet], t: Translate) -> Vec<Item> {
    list.iter()
        .map(|s| Item {
            kind: Kind::Snippet,
            tag: if s.user.is_some() {
                t("my snippet", "mi fragmento")
            } else {
                t("snippet", "fragmento")
            },
            key: format!("snippet:{}:{}", s.prefix, s.title),
            label: s.title.clone(),
            detail: s.description.clone(),
            hint: s.prefix.clone(),
            action: Action::Snippet {
                body: s.body.clone(),
                user: s.user,
            },
        })
        .collect()
}

/// How much a recently used item gains within its class of match.
const BOOST: usize = 16;

/// Ranks by how the label matches, then by recent use, then in source order.
pub fn rank(items: Vec<Item>, query: &str, recent: &[String]) -> Vec<Item> {
    let mut scored: Vec<_> = items
        .into_iter()
        .filter_map(|item| {
            let label = fuzzy::score(query, &item.label);
            let prefix = (item.kind == Kind::Snippet)
                .then(|| fuzzy::score(query, &item.hint))
                .flatten();
            let found = label.into_iter().chain(prefix).min()?;
            let boost = recent
                .iter()
                .position(|k| *k == item.key)
                .map_or(0, |i| BOOST - i);
            let order = (
                found.class,
                found.cost.saturating_sub(boost),
                std::cmp::Reverse(boost),
            );
            Some((order, item))
        })
        .collect();
    // A stable sort keeps the source order between equal matches.
    scored.sort_by_key(|(order, _)| *order);
    scored
        .into_iter()
        .take(LIMIT)
        .map(|(_, item)| item)
        .collect()
}

/// Moves `key` to the front of the recently used list.
pub fn remember(recent: &mut Vec<String>, key: String) {
    recent.retain(|k| *k != key);
    recent.insert(0, key);
    recent.truncate(RECENT);
}

/// Opens a history entry in a new tab of `c`. Its SQL is inserted, never run.
pub fn open_history(c: &mut Connection, entries: &[Entry], id: Id, name: String) -> bool {
    entries
        .iter()
        .find(|e| e.id == id)
        .is_some_and(|entry| c.open_entry(entry, name))
}

/// Height of a row.
pub const ROW: f32 = 36.;
/// The search field holds one line of up to this many bytes.
const QUERY_BYTES: usize = 256;

/// The palette's frame in a window with a full page of rows, and how many
/// rows a page has.
pub fn frame(w: f32, h: f32) -> ((f32, f32, f32, f32), usize) {
    let width = (w - 40.).min(700.);
    let rows = ((h - 56. - 132.) / ROW).clamp(1., 10.) as usize;
    let height = 112. + rows as f32 * ROW;
    ((((w - width) / 2.).round(), 56., width, height), rows)
}

#[derive(Default)]
pub struct Palette {
    pub mode: Mode,
    pub query: Editor,
    /// The ranked items for the query.
    pub items: Vec<Item>,
    pub selected: usize,
    pub top: usize,
}

impl Palette {
    fn select(&mut self, index: usize, page: usize) {
        self.selected = index.min(self.items.len().saturating_sub(1));
        self.top = self
            .top
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(page));
    }
}

impl Studio {
    fn palette_page(&self) -> usize {
        let (w, h) = self.size.get();
        frame(w, h).1
    }

    /// A dialog above the open palette. It gets the keys and the mouse first.
    pub fn palette_covered(&self) -> bool {
        self.confirm.is_some() || self.desk.prompt.is_some() || self.form.is_some() || self.about
    }

    /// View → Command palette (Ctrl+Shift+P) or Edit → Insert snippet…
    /// (Ctrl+J). The same key again closes it, the other one switches.
    pub fn open_palette(&mut self, mode: Mode, ctx: &mut Ctx<'_>) {
        match &mut self.palette {
            Some(p) if p.mode == mode => {
                self.palette = None;
                return;
            }
            Some(p) => {
                p.mode = mode;
                p.query = Editor::default();
                self.refresh_palette(true);
                return;
            }
            None => {}
        }
        self.load_snippets();
        self.menu = None;
        self.completion = None;
        self.grid_focus = false;
        self.desk.composing = false;
        if let Some(find) = &mut self.find {
            find.focused = false;
        }
        // The encrypted history loads on first use, as Query → History does.
        if self.queries.entries.is_empty() {
            self.sync_queries(ctx);
        }
        self.palette = Some(Palette {
            mode,
            ..Default::default()
        });
        self.refresh_palette(true);
    }

    fn palette_items(&self, mode: Mode, query: &str) -> Vec<Item> {
        let t = self.t();
        if mode == Mode::Snippets {
            return rank(snippets(&self.snippet_list(), t), query, &self.recent);
        }
        let menus: Vec<(Menu, &str)> = crate::ui::menus(t)
            .iter()
            .map(|(menu, name, _)| (*menu, *name))
            .collect();
        let mut items = commands(&menus, |menu| crate::ui::items(self, menu), t);
        items.extend(tabs(self.conn(), t));
        items.extend(snippets(&self.snippet_list(), t));
        items.extend(history(&self.queries.entries, t));
        // Objects can be thousands. They join once there is something to match.
        if !query.trim().is_empty() {
            items.extend(objects(self.conn(), t));
        }
        rank(items, query, &self.recent)
    }

    /// Ranks the items again. `restart` selects the best match, otherwise the
    /// selected item stays selected when it is still listed.
    pub fn refresh_palette(&mut self, restart: bool) {
        let Some((mode, query)) = self
            .palette
            .as_ref()
            .map(|p| (p.mode, p.query.text.clone()))
        else {
            return;
        };
        let items = self.palette_items(mode, &query);
        let page = self.palette_page();
        let Some(p) = &mut self.palette else {
            return;
        };
        let kept = p.items.get(p.selected).map(|i| i.key.clone());
        p.items = items;
        let index = kept
            .filter(|_| !restart)
            .and_then(|key| p.items.iter().position(|i| i.key == key))
            .unwrap_or(0);
        if restart {
            p.top = 0;
        }
        p.select(index, page);
    }

    /// Keys while the palette is open. Typing edits the search.
    pub fn palette_key(&mut self, k: &Keystroke, ctx: &mut Ctx<'_>) {
        let key = k.key.to_ascii_lowercase();
        let ctrl = k.ctrl || k.cmd;
        let page = self.palette_page();
        let Some(p) = &mut self.palette else {
            return;
        };
        let (count, at) = (p.items.len(), p.selected);
        match key.as_str() {
            "escape" => self.palette = None,
            "p" if ctrl && k.shift => self.open_palette(Mode::Everything, ctx),
            "j" if ctrl => self.open_palette(Mode::Snippets, ctx),
            "enter" => self.palette_accept(at, ctx),
            "up" if count > 0 => p.select((at + count - 1) % count, page),
            "down" if count > 0 => p.select((at + 1) % count, page),
            "pageup" => p.select(at.saturating_sub(page), page),
            "pagedown" => p.select(at + page, page),
            "c" | "x" if ctrl => {
                let text = p.query.selected().to_owned();
                if !text.is_empty() {
                    ctx.clipboard().write(ClipboardContent::plain_text(text));
                    if key == "x" {
                        self.palette_text("");
                    }
                }
            }
            "v" if ctrl => {
                let text = ctx.clipboard().read().plain_text;
                self.palette_text(&text);
            }
            "tab" => {}
            _ => {
                let before = p.query.text.clone();
                p.query.key(&key, ctrl, k.shift, false);
                if p.query.text != before {
                    self.refresh_palette(true);
                }
            }
        }
    }

    /// Typed or pasted text: its first line goes into the search.
    pub fn palette_text(&mut self, text: &str) {
        let Some(p) = &mut self.palette else {
            return;
        };
        let line = text.lines().next().unwrap_or_default();
        if p.query.text.len() - p.query.selection().len() + line.len() <= QUERY_BYTES {
            p.query.replace(line, false);
            self.refresh_palette(true);
        }
    }

    pub fn palette_scroll(&mut self, dy: f32) {
        let page = self.palette_page();
        if let Some(p) = &mut self.palette {
            let max = p.items.len().saturating_sub(page);
            let step = if dy > 0. { -3 } else { 3 };
            p.top = p.top.saturating_add_signed(step).min(max);
        }
    }

    /// Closes the palette and does what the item stands for.
    pub fn palette_accept(&mut self, index: usize, ctx: &mut Ctx<'_>) {
        let Some(item) = self
            .palette
            .as_ref()
            .and_then(|p| p.items.get(index))
            .cloned()
        else {
            return;
        };
        self.palette = None;
        remember(&mut self.recent, item.key);
        match item.action {
            // The input a click on the menu item, the tab or the tree row sends.
            Action::Press(cmd) => self.handle_action(&Input::Press(cmd, 0., 0., false, 1), ctx),
            Action::History(id) => {
                let name = format!("{}{}.sql", self.t()("Query", "Consulta"), self.next_tab);
                let c = &mut self.connections[self.current];
                if open_history(c, &self.queries.entries, id, name) {
                    self.next_tab += 1;
                    self.grid_focus = false;
                }
            }
            Action::Snippet { body, .. } => self.insert_snippet(None, &body),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::Status;
    use sql_studio::{
        db::{Auth, DbObject},
        preferences::Language,
        profiles::Profile,
    };

    fn t() -> Translate {
        Language::En.translator()
    }

    fn server() -> Connection {
        let mut c = Connection::new(
            Profile {
                server: "db.example.com".into(),
                auth: Auth::Windows,
                ..Profile::demo()
            },
            t(),
        );
        c.database = "Sales".into();
        c
    }

    fn menu(menu: Menu) -> Vec<(String, &'static str, Cmd)> {
        match menu {
            Menu::File => vec![
                ("New query".into(), "Ctrl+N", Cmd::New),
                ("Close tab".into(), "Ctrl+W", Cmd::Close(0)),
            ],
            Menu::View => vec![
                ("Command palette…".into(), "Ctrl+Shift+P", Cmd::Palette),
                ("Light theme".into(), "✓", Cmd::Nothing),
                (
                    "Dark theme".into(),
                    "",
                    Cmd::SetTheme(sql_studio::preferences::Theme::Dark),
                ),
            ],
            Menu::Query => vec![
                ("Execute".into(), "F5", Cmd::Run),
                ("Environment".into(), "›", Cmd::OpenMenu(Menu::Environment)),
            ],
            _ => vec![],
        }
    }

    fn labels(items: &[Item]) -> Vec<&str> {
        items.iter().map(|i| i.label.as_str()).collect()
    }

    #[test]
    fn commands_keep_menu_labels_shortcuts_and_commands() {
        let list = commands(
            &[
                (Menu::File, "File"),
                (Menu::View, "View"),
                (Menu::Query, "Query"),
            ],
            menu,
            t(),
        );
        assert_eq!(
            labels(&list),
            ["New query", "Close tab", "Dark theme", "Execute"]
        );
        let run = &list[3];
        assert_eq!(
            (run.kind, run.detail.as_str(), run.hint.as_str()),
            (Kind::Command, "Query", "F5")
        );
        // The palette presses exactly the command its menu item holds.
        assert_eq!(run.action, Action::Press(Cmd::Run));
        assert_eq!(list[1].action, Action::Press(Cmd::Close(0)));
        assert!(list.iter().all(|i| !matches!(
            i.action,
            Action::Press(Cmd::Nothing | Cmd::Palette | Cmd::OpenMenu(_))
        )));
    }

    #[test]
    fn tabs_objects_and_history_are_sources() {
        let mut c = server();
        c.add_tab(sql_studio_doc("Report.sql"));
        c.active = 0;
        let tabs = tabs(&c, t());
        assert_eq!(labels(&tabs), ["Report.sql"]);
        assert_eq!(tabs[0].action, Action::Press(Cmd::Tab(1)));
        c.set_catalog(
            vec!["Sales".into()],
            ["table", "view", "proc", "column"]
                .map(|kind| DbObject {
                    schema: "dbo".into(),
                    name: format!("Orders_{kind}"),
                    kind: kind.into(),
                })
                .into(),
        );
        let objects = objects(&c, t());
        assert_eq!(
            labels(&objects),
            ["dbo.Orders_table", "dbo.Orders_view", "dbo.Orders_proc"]
        );
        assert_eq!(objects[0].tag, "table");
        // Chosen like a click in Object Explorer.
        assert_eq!(objects[2].action, Action::Press(Cmd::Object(2)));
        let entries = [
            Entry::new(2, "db.example.com", "Sales", "DELETE FROM Orders;"),
            Entry::new(
                1,
                "db.example.com",
                "Sales",
                &"x".repeat(sql_studio::history::queries::MAX_SQL + 1),
            ),
        ];
        let history = history(&entries, t());
        assert_eq!(labels(&history), ["DELETE FROM Orders;"]);
        assert_eq!(history[0].action, Action::History(entries[0].id));
        assert_eq!(history[0].detail, "Sales");
    }

    fn sql_studio_doc(name: &str) -> crate::studio::Document {
        crate::studio::Document::new(name.into(), "SELECT 1;")
    }

    fn item(label: &str) -> Item {
        Item {
            kind: Kind::Command,
            tag: "command",
            label: label.into(),
            detail: String::new(),
            hint: String::new(),
            action: Action::Press(Cmd::Nothing),
            key: label.into(),
        }
    }

    #[test]
    fn ranking_puts_prefixes_first_and_recent_items_slightly_higher() {
        let items: Vec<_> = [
            "Replace…",
            "Display estimated plan",
            "Include actual plan",
            "Plan cache",
            "Plan",
        ]
        .map(item)
        .into();
        assert_eq!(
            labels(&rank(items.clone(), "plan", &[])),
            [
                "Plan",
                "Plan cache",
                "Display estimated plan",
                "Include actual plan"
            ]
        );
        // A recent item moves up within its class, never above a better class.
        let recent = vec!["Include actual plan".to_string(), "Plan cache".to_string()];
        assert_eq!(
            labels(&rank(items.clone(), "plan", &recent)),
            [
                "Plan cache",
                "Plan",
                "Include actual plan",
                "Display estimated plan"
            ]
        );
        // Without a query, recent items come first and the rest keep their order.
        assert_eq!(
            labels(&rank(items.clone(), "", &recent)),
            [
                "Include actual plan",
                "Plan cache",
                "Replace…",
                "Display estimated plan",
                "Plan"
            ]
        );
        assert_eq!(rank(items, "zzz", &recent), []);
        let many: Vec<_> = (0..LIMIT + 50)
            .map(|n| item(&format!("Item {n}")))
            .collect();
        assert_eq!(rank(many, "item", &[]).len(), LIMIT);
    }

    #[test]
    fn snippets_match_by_title_or_prefix_and_only_insert() {
        use sql_studio::snippets::{Dialect, UserSnippet, available};
        let mine = UserSnippet {
            title: "Monthly sales".into(),
            prefix: "ms".into(),
            body: "SELECT 1;".into(),
        };
        let items = snippets(&available(&[mine], Dialect::TSql, t()), t());
        assert_eq!((items[0].kind, items[0].tag), (Kind::Snippet, "my snippet"));
        assert_eq!(
            items[0].action,
            Action::Snippet {
                body: "SELECT 1;".into(),
                user: Some(0)
            }
        );
        // The prefix finds a snippet whose title starts differently, first.
        assert_eq!(rank(items.clone(), "ms", &[])[0].label, "Monthly sales");
        let found = rank(items.clone(), "merge", &[]);
        assert_eq!(found[0].label, "Merge rows from a source");
        assert_eq!(found[0].hint, "merge");
        // Choosing a snippet inserts its text. No snippet presses a command.
        assert!(items.iter().all(|i| matches!(
            i.action,
            Action::Snippet { ref body, .. } if !body.is_empty()
        )));
    }

    #[test]
    fn recent_items_are_unique_newest_first_and_bounded() {
        let mut recent = vec![];
        for n in 0..RECENT + 3 {
            remember(&mut recent, format!("k{n}"));
        }
        remember(&mut recent, "k5".into());
        assert_eq!(recent.len(), RECENT);
        assert_eq!(recent[..3], ["k5", "k10", "k9"]);
    }

    #[test]
    fn a_history_item_opens_its_sql_without_running_it() {
        let mut c = server();
        let entries = [Entry::new(
            1,
            "db.example.com",
            "Sales",
            "DELETE FROM Orders;",
        )];
        let tabs = c.tabs.len();
        assert!(open_history(
            &mut c,
            &entries,
            entries[0].id,
            "Query4.sql".into()
        ));
        assert_eq!((c.tabs.len(), c.active), (tabs + 1, tabs));
        let doc = c.doc();
        assert_eq!(doc.editor.text, "DELETE FROM Orders;");
        assert_eq!(doc.name, "Query4.sql");
        assert!(matches!(doc.status, Status::Ready));
        assert!(doc.result.sets.is_empty() && doc.result.error.is_none());
        assert!(!c.busy && c.run.is_none());
        assert!(!open_history(
            &mut c,
            &entries,
            [9; 16],
            "Query5.sql".into()
        ));
        assert_eq!(c.tabs.len(), tabs + 1);
    }
}
