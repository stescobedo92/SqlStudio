//! Safe data editing in the result grid. The driver offers a result set for
//! editing only when it comes from one table with a key and every key column
//! is in it. The loaded rows never change: edits wait in `Pending`, which the
//! grid draws on top of them. Apply sends them as one request that runs every
//! change in one transaction, and it passes the same protections as a run:
//! the Production confirmation, one operation per connection, no open
//! transaction, and the query history.
use super::*;
use sql_studio::edit::{self as edits, Conflict, EditChange, EditSource, Pending, Row, normalize};
use sql_studio::editor::Batch;

pub(super) use super::analysis::copy;

/// The in-place editor of one cell.
pub struct CellEdit {
    pub row: Row,
    pub col: usize,
    pub editor: Editor,
}

/// Editing of one result set.
pub struct Editing {
    pub set: usize,
    pub source: EditSource,
    pub pending: Pending,
    pub cell: Option<CellEdit>,
    /// The pending statements show instead of the grid.
    pub review: bool,
    /// The first statement shown in review.
    pub top: usize,
    /// How many changes the last apply committed. The grid keeps the rows as
    /// loaded with the applied values on top, until Refresh.
    pub applied: Option<usize>,
    /// The change that rolled the last apply back.
    pub conflict: Option<Conflict>,
    /// Why the last apply failed. Nothing was applied.
    pub failed: Option<String>,
    pub applying: bool,
}

impl Editing {
    /// Changes wait to be applied.
    pub fn unsent(&self) -> bool {
        self.applied.is_none() && !self.pending.is_empty()
    }
}

/// Changes ready to apply, waiting for the Production confirmation. Apply
/// sends exactly these, never the grid's state at the time of the click.
pub struct Applying {
    pub id: u64,
    pub tab: usize,
    pub source: EditSource,
    pub changes: Vec<EditChange>,
    pub script: String,
}

impl Document {
    /// The editing of the result set on screen.
    pub fn editing(&self) -> Option<&Editing> {
        self.edit
            .as_deref()
            .filter(|e| e.set == self.set && matches!(self.output, Output::Table))
    }

    fn editing_mut(&mut self) -> Option<&mut Editing> {
        let set = self.set;
        let table = matches!(self.output, Output::Table);
        self.edit.as_deref_mut().filter(|e| e.set == set && table)
    }

    /// The table behind the set on screen, when the grid may edit it.
    pub fn editable(&self) -> Option<&EditSource> {
        let grid = self.grid()?;
        if self.result.partial || self.result.error.is_some() {
            return None;
        }
        self.result
            .editable
            .get(self.set)?
            .as_ref()
            .filter(|s| s.fits(grid))
    }

    /// Rows while editing: the visible loaded rows, then the new ones.
    pub fn edit_rows(&self) -> usize {
        self.visible() + self.editing().map_or(0, |e| e.pending.added())
    }

    /// The row at a grid position while editing.
    pub fn edit_row(&self, pos: usize) -> Option<Row> {
        let visible = self.visible();
        if pos < visible {
            return self.row_at(pos).map(Row::Loaded);
        }
        let added = self.editing()?.pending.added();
        (pos - visible < added).then_some(Row::New(pos - visible))
    }

    /// The selected cell as an editing row and column.
    fn edit_target(&self) -> Option<(Row, usize)> {
        let (pos, col) = self.selected?;
        Some((self.edit_row(pos)?, col))
    }
}

/// Why a cell stays read-only, for the status bar.
fn read_only(
    source: &EditSource,
    grid: &Grid,
    pending: &Pending,
    row: Row,
    col: usize,
    t: Translate,
) -> &'static str {
    match (source.column(col), row) {
        (None, _) => t(
            "This column is an expression, not a column of the table, so it's read-only.",
            "Esta columna es una expresión, no una columna de la tabla, así que es de solo lectura.",
        ),
        (Some(c), _) if !c.comparable => t(
            "SQL Studio can't edit values of this column's type.",
            "SQL Studio no puede editar valores del tipo de esta columna.",
        ),
        (Some(c), _) if !c.writable => t(
            "SQL Server fills this column: identity, computed, rowversion or generated.",
            "SQL Server llena esta columna: identidad, calculada, rowversion o generada.",
        ),
        (Some(c), Row::Loaded(_)) if c.key => t(
            "Key columns of existing rows are read-only. They identify the row.",
            "Las columnas clave de las filas existentes son de solo lectura. Identifican la fila.",
        ),
        (_, Row::Loaded(i)) if pending.deleted(i) => t(
            "This row is marked for deletion. Revert the row to edit it.",
            "Esta fila está marcada para eliminarse. Revierte la fila para editarla.",
        ),
        (_, Row::Loaded(i)) if edits::shortened(grid, i, col) => t(
            "This value was shortened when it loaded, so it can't be edited here.",
            "Este valor se acortó al cargarse, así que no se puede editar aquí.",
        ),
        _ => t("This cell is read-only.", "Esta celda es de solo lectura."),
    }
}

impl Studio {
    fn say_edit(&mut self, text: impl Into<String>, error: bool) {
        self.notice = Some((text.into(), error));
    }

    /// Unsent grid changes would refer to rows that a new result replaces.
    /// Says so and returns true when the tab keeps them.
    pub(super) fn keeps_edits(&mut self) -> bool {
        if !self.doc().edit.as_deref().is_some_and(Editing::unsent) {
            return false;
        }
        let t = self.t();
        self.say_edit(
            t(
                "Apply or revert the grid changes first. A new result would replace the rows they change.",
                "Aplica o revierte primero los cambios de la cuadrícula. Un resultado nuevo reemplazaría las filas que cambian.",
            ),
            true,
        );
        true
    }

    /// A click on this target leaves an open cell editor alone: the target
    /// is the cell itself or acts on it.
    pub fn keeps_cell(&self, cmd: Cmd) -> bool {
        let Some(cell) = self.doc().editing().and_then(|e| e.cell.as_ref()) else {
            return true;
        };
        match cmd {
            Cmd::SetNull | Cmd::RevertCell | Cmd::RevertRow | Cmd::ApplyEdits => true,
            Cmd::Cell(pos, col) => self.doc().edit_row(pos) == Some(cell.row) && col == cell.col,
            _ => false,
        }
    }

    /// Statements in the review of pending changes, when it is open.
    pub fn review_count(&self) -> Option<usize> {
        let e = self.doc().editing()?;
        e.review.then(|| e.pending.count())
    }

    /// A cell editor is open on the current tab.
    pub fn cell_editing(&self) -> bool {
        self.grid_focus && self.doc().editing().is_some_and(|e| e.cell.is_some())
    }

    /// Typing goes to the grid: into an open cell editor, or it opens one.
    pub fn typing_in_grid(&self) -> bool {
        self.grid_focus
            && self.form.is_none()
            && self.desk.prompt.is_none()
            && !self.desk.composing
            && !self.doc().filtering
            && self.doc().editing().is_some_and(|e| e.applied.is_none())
    }

    /// The Edit button: starts editing the set on screen, or ends it when
    /// nothing waits to be applied.
    pub fn edit_mode(&mut self) {
        let t = self.t();
        if let Some(e) = self.doc().editing() {
            if e.unsent() {
                return self.say_edit(
                    t(
                        "Apply or revert the changes before you stop editing.",
                        "Aplica o revierte los cambios antes de dejar de editar.",
                    ),
                    true,
                );
            }
            self.doc_mut().edit = None;
            return;
        }
        if self.conn().demo() {
            return self.say_edit(
                t(
                    "Editing rows in the grid needs SQL Server.",
                    "Editar filas en la cuadrícula requiere SQL Server.",
                ),
                true,
            );
        }
        let Some(source) = self.doc().editable().cloned() else {
            return self.say_edit(
                t(
                    "This result can't be edited: it must come from one table with a primary or unique key, with every key column in it.",
                    "Este resultado no se puede editar: debe venir de una tabla con clave primaria o única, con todas sus columnas clave.",
                ),
                true,
            );
        };
        let d = self.doc_mut();
        let set = d.set;
        d.edit = Some(Box::new(Editing {
            set,
            source,
            pending: Pending::default(),
            cell: None,
            review: false,
            top: 0,
            applied: None,
            conflict: None,
            failed: None,
            applying: false,
        }));
        d.filtering = false;
        if d.selected.is_none() && d.visible() > 0 {
            d.selected = Some((0, 0));
        }
        self.grid_focus = true;
        let note = format!(
            "{} {}",
            t("Editing", "Editando"),
            self.doc()
                .editing()
                .map_or(String::new(), |e| e.source.target())
        );
        self.say_edit(note, false);
    }

    /// F2, Enter or a double-click: edits the selected cell, starting edit mode if needed.
    pub fn edit_cell(&mut self) {
        if self.doc().editing().is_none() {
            self.edit_mode();
        }
        if let Some((row, col)) = self.doc().edit_target() {
            self.begin_cell(row, col, None);
        }
    }

    /// Opens the cell editor with the cell's text, or with `typed` in its place.
    fn begin_cell(&mut self, row: Row, col: usize, typed: Option<&str>) {
        let t = self.t();
        let d = self.doc();
        let (Some(e), Some(grid)) = (d.editing(), d.grid()) else {
            return;
        };
        if e.applied.is_some() || e.applying {
            return;
        }
        let deleted = matches!(row, Row::Loaded(i) if e.pending.deleted(i));
        if deleted || !e.source.editable(grid, row, col) {
            let reason = read_only(&e.source, grid, &e.pending, row, col, t);
            return self.say_edit(reason, true);
        }
        let current = match e.pending.value(row, col) {
            Some(value) => value.map(str::to_owned),
            None => match row {
                Row::Loaded(i) => grid.rows[i][col].clone(),
                Row::New(_) => None,
            },
        };
        let mut editor = Editor::new(typed.unwrap_or(current.as_deref().unwrap_or_default()));
        editor.key("end", false, false, false);
        editor.reveal(1, crate::ui::cell_cols(self, col));
        if typed.is_none() {
            editor.key("a", true, false, false);
        }
        let hint = e.source.column(col).map(|c| {
            let size = match c.kind.as_str() {
                "nvarchar" | "nchar" if c.max_length > 0 => format!("({})", c.max_length / 2),
                "varchar" | "char" | "varbinary" | "binary" if c.max_length > 0 => {
                    format!("({})", c.max_length)
                }
                "varchar" | "nvarchar" | "varbinary" => "(max)".into(),
                "decimal" | "numeric" => format!("({}, {})", c.precision, c.scale),
                _ => String::new(),
            };
            format!(
                "{} · {}{size}{} · {}",
                c.name,
                c.kind,
                if c.nullable { "" } else { " NOT NULL" },
                t(
                    "Enter saves, Esc cancels, NULL sets NULL",
                    "Intro guarda, Esc cancela, NULL pone NULL"
                )
            )
        });
        if let Some(e) = self.doc_mut().editing_mut() {
            e.cell = Some(CellEdit { row, col, editor });
        }
        if let Some(hint) = hint {
            self.say_edit(hint, false);
        }
    }

    /// Commits the open cell editor. Keeps it open on a value its column can't hold.
    pub fn commit_cell(&mut self) -> bool {
        let t = self.t();
        let d = self.doc_mut();
        let Some(e) = d.edit.as_deref_mut().filter(|e| e.cell.is_some()) else {
            return true;
        };
        let Some(grid) = d.result.sets.get(e.set) else {
            return false;
        };
        let cell = e.cell.as_ref().unwrap();
        let (row, col) = (cell.row, cell.col);
        let Some(column) = e.source.column(col) else {
            e.cell = None;
            return true;
        };
        match normalize(column, &cell.editor.text, t) {
            Ok(value) => {
                e.pending.set(&e.source, grid, row, col, Some(value));
                e.cell = None;
                e.conflict = None;
                e.failed = None;
                true
            }
            Err(message) => {
                self.say_edit(message, true);
                false
            }
        }
    }

    pub fn cancel_cell(&mut self) {
        if let Some(e) = self.doc_mut().editing_mut() {
            e.cell = None;
        }
    }

    /// Before a click elsewhere: keep a valid value, drop one its column can't hold.
    pub fn close_cell(&mut self) {
        if self.doc().editing().is_some_and(|e| e.cell.is_some()) && !self.commit_cell() {
            self.cancel_cell();
        }
    }

    /// NULL for the selected cell, or the one being edited.
    pub fn set_null(&mut self) {
        let t = self.t();
        // Only while the set on screen is the one being edited.
        let Some(e) = self.doc().editing() else {
            return;
        };
        let target = e
            .cell
            .as_ref()
            .map(|c| (c.row, c.col))
            .or_else(|| self.doc().edit_target());
        let Some((row, col)) = target else {
            return;
        };
        let d = self.doc_mut();
        let Some(e) = d.edit.as_deref_mut() else {
            return;
        };
        let Some(grid) = d.result.sets.get(e.set) else {
            return;
        };
        if e.source.column(col).is_some_and(|c| !c.nullable) {
            return self.say_edit(
                t(
                    "This column doesn't allow NULL.",
                    "Esta columna no admite NULL.",
                ),
                true,
            );
        }
        if e.pending.set(&e.source, grid, row, col, None) {
            e.cell = None;
        } else {
            let reason = read_only(&e.source, grid, &e.pending, row, col, t);
            self.say_edit(reason, true);
        }
    }

    /// Insert or Ctrl+Insert: a new row after the loaded ones.
    pub fn insert_row(&mut self) {
        self.close_cell();
        let m = self.metrics();
        let d = self.doc_mut();
        let Some(e) = d.editing_mut() else {
            return;
        };
        if e.applied.is_some() {
            return;
        }
        let new = e.pending.insert();
        let col = (0..e.source.columns.len())
            .find(|&c| e.source.column(c).is_some_and(|c| c.writable))
            .unwrap_or(0);
        let pos = d.visible() + new;
        d.selected = Some((pos, col));
        d.anchor = None;
        d.row = d.row.min(pos).max((pos + 1).saturating_sub(m.rows));
    }

    /// Delete: marks the selected row for deletion, or clears the mark. A new
    /// row goes away.
    pub fn delete_row(&mut self) {
        self.close_cell();
        let Some((row, _)) = self.doc().edit_target() else {
            return;
        };
        let d = self.doc_mut();
        let Some(e) = d.editing_mut() else {
            return;
        };
        if e.applied.is_some() {
            return;
        }
        match row {
            Row::Loaded(i) => e.pending.toggle_delete(i),
            Row::New(_) => {
                e.pending.revert_row(row);
                let last = d.edit_rows().saturating_sub(1);
                if let Some((pos, col)) = d.selected {
                    d.selected = Some((pos.min(last), col));
                }
            }
        }
    }

    pub fn revert(&mut self, what: Cmd) {
        let target = self
            .doc()
            .editing()
            .and_then(|e| e.cell.as_ref().map(|c| (c.row, c.col)))
            .or_else(|| self.doc().edit_target());
        let d = self.doc_mut();
        let Some(e) = d.editing_mut() else {
            return;
        };
        if e.applied.is_some() {
            return;
        }
        e.cell = None;
        e.conflict = None;
        e.failed = None;
        match (what, target) {
            (Cmd::RevertCell, Some((row, col))) => e.pending.revert_cell(row, col),
            (Cmd::RevertRow, Some((row, _))) => e.pending.revert_row(row),
            (Cmd::RevertAll, _) => e.pending.revert_all(),
            _ => {}
        }
        let last = d.edit_rows().saturating_sub(1);
        if let Some((pos, col)) = d.selected {
            d.selected = Some((pos.min(last), col));
        }
    }

    pub fn review_changes(&mut self) {
        self.close_cell();
        if let Some(e) = self.doc_mut().editing_mut() {
            e.review = !e.review;
            e.top = 0;
        }
    }

    /// Arrow and page keys while editing, over loaded and new rows.
    fn move_edit(&mut self, key: &str) {
        let m = self.metrics();
        let cols = ((m.right - m.x - 53.) / 320.).max(1.) as usize;
        let d = self.doc_mut();
        let (rows, columns) = (d.edit_rows(), d.grid().map_or(0, |g| g.columns.len()));
        if rows == 0 || columns == 0 {
            return;
        }
        let (mut i, mut j) = d.selected.unwrap_or((0, 0));
        match key {
            "up" => i = i.saturating_sub(1),
            "down" => i += 1,
            "left" => j = j.saturating_sub(1),
            "right" => j += 1,
            "pageup" => i = i.saturating_sub(m.rows),
            "pagedown" => i += m.rows,
            _ => {}
        }
        let (i, j) = (i.min(rows - 1), j.min(columns - 1));
        d.selected = Some((i, j));
        d.anchor = None;
        d.row = d.row.min(i).max((i + 1).saturating_sub(m.rows));
        if j < d.col || j >= d.col + cols {
            d.col = j;
        }
    }

    /// Keys for the grid while editing. Returns true when it used the key.
    pub(crate) fn edit_key(&mut self, key: &str, ctrl: bool, shift: bool) -> bool {
        if !self.grid_focus || self.doc().filtering || self.doc().editing().is_none() {
            return false;
        }
        if self.cell_editing() {
            match key {
                "enter" if !ctrl => {
                    self.commit_cell();
                }
                "tab" => {
                    if self.commit_cell() {
                        self.move_edit(if shift { "left" } else { "right" });
                    }
                }
                "up" | "down" | "pageup" | "pagedown" if !ctrl => {
                    if self.commit_cell() {
                        self.move_edit(key);
                    }
                }
                _ if !ctrl
                    || matches!(
                        key,
                        "a" | "left" | "right" | "backspace" | "delete" | "home" | "end"
                    ) =>
                {
                    let col = self
                        .doc()
                        .editing()
                        .and_then(|e| e.cell.as_ref())
                        .map_or(0, |c| c.col);
                    let cols = crate::ui::cell_cols(self, col);
                    if let Some(cell) = self.doc_mut().editing_mut().and_then(|e| e.cell.as_mut()) {
                        cell.editor.key(key, ctrl, shift, false);
                        cell.editor.reveal(1, cols);
                    }
                }
                _ => return false,
            }
            return true;
        }
        match key {
            "insert" => self.insert_row(),
            "delete" if !ctrl => self.delete_row(),
            "enter" | "f2" if !ctrl => self.edit_cell(),
            "up" | "down" | "left" | "right" | "pageup" | "pagedown" if !ctrl => {
                self.move_edit(key)
            }
            _ => return false,
        }
        true
    }

    /// Typed text in the grid while editing. Returns true when it used it.
    pub(crate) fn edit_text(&mut self, text: &str) -> bool {
        if !self.typing_in_grid() {
            return false;
        }
        let line = text.lines().next().unwrap_or_default();
        let col = self
            .doc()
            .editing()
            .and_then(|e| e.cell.as_ref())
            .map(|c| c.col);
        if let Some(col) = col {
            let cols = crate::ui::cell_cols(self, col);
            if let Some(cell) = self.doc_mut().editing_mut().and_then(|e| e.cell.as_mut())
                && cell.editor.text.len() - cell.editor.selection().len() + line.len()
                    <= 1024 * 1024
            {
                cell.editor.replace(line, false);
                cell.editor.reveal(1, cols);
            }
            return true;
        }
        if let Some((row, col)) = self.doc().edit_target() {
            self.begin_cell(row, col, Some(line));
        }
        true
    }

    /// Copy, cut and paste inside an open cell editor.
    pub(crate) fn edit_clipboard(&mut self, cmd: Cmd, ctx: &mut Ctx<'_>) -> bool {
        if !self.cell_editing() {
            return false;
        }
        if cmd == Cmd::Paste {
            let text = ctx.clipboard().read().plain_text;
            self.edit_text(&text);
            return true;
        }
        let selected = self
            .doc()
            .editing()
            .and_then(|e| e.cell.as_ref())
            .map(|c| c.editor.selected().to_owned())
            .unwrap_or_default();
        if !selected.is_empty() {
            ctx.clipboard()
                .write(warpui::clipboard::ClipboardContent::plain_text(selected));
            if cmd == Cmd::Cut {
                self.edit_text("");
            }
        }
        true
    }

    /// Ctrl+Shift+Enter or Apply. On Production the changes wait for a confirmation.
    pub fn apply_edits(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        if !self.commit_cell() {
            return;
        }
        let Some(e) = self.doc().editing() else {
            return self.say_edit(
                t(
                    "There are no grid changes to apply.",
                    "No hay cambios de la cuadrícula que aplicar.",
                ),
                false,
            );
        };
        if e.applying {
            return;
        }
        if !e.unsent() {
            return self.say_edit(
                t(
                    "There are no pending changes.",
                    "No hay cambios pendientes.",
                ),
                false,
            );
        }
        let c = self.conn();
        if c.driver.is_none() {
            return self.say_edit(
                t(
                    "Connect to a server to continue.",
                    "Abre una conexión para continuar.",
                ),
                true,
            );
        }
        if c.transactions > 0 {
            return self.say_edit(
                t(
                    "Commit or roll back the open transaction first. Grid changes apply in a transaction of their own.",
                    "Confirma o revierte primero la transacción abierta. Los cambios de la cuadrícula se aplican en su propia transacción.",
                ),
                true,
            );
        }
        if c.busy {
            return self.say_edit(
                t(
                    "Wait for the running query to finish.",
                    "Espera a que termine la consulta en curso.",
                ),
                true,
            );
        }
        let Some(grid) = self.doc().grid() else {
            return;
        };
        let changes = e.pending.changes(&e.source, grid);
        let statements = edits::statements(&e.source, &changes);
        let production = c.production();
        self.applying = Some(Applying {
            id: c.id,
            tab: c.active,
            source: e.source.clone(),
            changes,
            script: edits::script(&e.source, &statements, t),
        });
        // Grid changes always write, so Production always asks.
        if production {
            self.menu = None;
            self.confirm = Some(Cmd::ApplyProduction);
            return;
        }
        self.send_edits(ctx);
    }

    pub fn drop_apply(&mut self) {
        self.applying = None;
    }

    /// Sends exactly the prepared changes, if the session is still free.
    pub fn send_edits(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        let Some(a) = self.applying.take() else {
            return;
        };
        let Some(i) = self.index_of(a.id) else {
            return;
        };
        let (save, language) = (self.preferences.save_history, self.preferences.language);
        let c = &mut self.connections[i];
        if c.busy || c.transactions > 0 {
            return self.say_edit(
                t(
                    "The session is busy or has an open transaction. Nothing was applied.",
                    "La sesión está ocupada o tiene una transacción abierta. No se aplicó nada.",
                ),
                true,
            );
        }
        let Some(driver) = &c.driver else {
            return;
        };
        let count = a.changes.len();
        let task = driver.send_localized(
            Request::Edit {
                database: a.source.database.clone(),
                schema: a.source.schema.clone(),
                name: a.source.table.clone(),
                changes: a.changes,
            },
            language,
        );
        // One operation per connection: Run, previews and lookups wait.
        c.busy = true;
        let entry =
            crate::queries::editor_run(c, &a.script, save, chrono::Utc::now().timestamp_millis());
        if let Some(e) = c.tabs.get_mut(a.tab).and_then(|d| d.edit.as_deref_mut()) {
            e.applying = true;
            e.conflict = None;
            e.failed = None;
            e.cell = None;
        }
        let (id, tab) = (c.id, a.tab);
        ctx.spawn(task, move |s, reply, ctx| {
            let Some(i) = s.index_of(id) else {
                return;
            };
            let t = s.t();
            let c = &mut s.connections[i];
            c.busy = false;
            c.cancelling = false;
            let reply = reply.unwrap_or_else(|e| Reply {
                error: Some(e.to_string()),
                ..Default::default()
            });
            if !reply.connected {
                c.driver = None;
            }
            c.track(&reply);
            if let Some(e) = c.tabs.get_mut(tab).and_then(|d| d.edit.as_deref_mut()) {
                e.applying = false;
                if reply.error.is_none() {
                    e.applied = Some(count);
                    e.review = false;
                } else {
                    e.conflict = reply.conflict;
                    e.failed = reply.error.clone();
                }
            }
            s.notice = Some(match &reply.error {
                Some(error) => (error.clone(), true),
                None => (
                    reply
                        .messages
                        .last()
                        .cloned()
                        .unwrap_or_else(|| t("Changes applied.", "Cambios aplicados.").into()),
                    false,
                ),
            });
            if let Some(mut entry) = entry {
                entry.finish(&reply);
                s.record_query(entry, ctx);
            }
            ctx.notify();
        });
    }

    /// Reruns the batches that loaded the grid, through every check of a run.
    /// Only when the user asks.
    pub fn refresh_grid(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        if self.keeps_edits() {
            return;
        }
        let d = self.doc();
        let Some(ran) = d.ran.as_deref().map(copy) else {
            return self.say_edit(
                t(
                    "Nothing to rerun on this tab.",
                    "No hay nada que volver a ejecutar en esta pestaña.",
                ),
                false,
            );
        };
        let origin = d.origin;
        let sql = ran
            .iter()
            .map(|b: &Batch| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\nGO\n");
        let entry = crate::queries::editor_run(
            self.conn(),
            &sql,
            self.preferences.save_history,
            chrono::Utc::now().timestamp_millis(),
        );
        self.start_run(origin, ran, entry, ctx);
    }
}
