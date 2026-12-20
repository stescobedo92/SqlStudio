mod files;
use crate::queries::Act as Runs;
use crate::suggest::Trigger;
use crate::workbench::{Dialog, Panel, Tool as Work};
use crate::{studio::*, ui};
use sql_studio::db::Request;
use std::fmt;
use warpui::{
    TypedActionView, clipboard::ClipboardContent, keymap::Keystroke, platform::TerminationMode,
};

pub enum Input {
    Hover(Cmd),
    Press(Cmd, f32, f32, bool, u32),
    Context(Cmd, f32, f32),
    Drag(f32, f32),
    Release,
    Scroll(f32, f32, f32, f32, bool),
    Key(Keystroke),
    Text(String),
}

// Las acciones se pueden registrar en trazas de WarpUI. No incluir texto escrito.
impl fmt::Debug for Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StudioInput")
    }
}

impl TypedActionView for Studio {
    type Action = Input;
    fn handle_action(&mut self, input: &Input, ctx: &mut Ctx<'_>) {
        if self.updating_vault {
            return;
        }
        let edits = matches!(input, Input::Key(_) | Input::Text(_) | Input::Press(..));
        if edits {
            self.notice = None;
        }
        // A delayed preview must not take focus once the user resumes editing.
        if matches!(
            input,
            Input::Text(_)
                | Input::Key(_)
                | Input::Press(Cmd::Editor | Cmd::Tab(_) | Cmd::Session(_), ..)
        ) {
            self.conn_mut().clear_pending_preview();
        }
        match input {
            Input::Hover(cmd) => self.hover = *cmd,
            Input::Release => {
                if self.drag == Cmd::Nothing {
                    return;
                }
                self.drag = Cmd::Nothing;
            }
            Input::Context(cmd, x, y) => {
                self.completion = None;
                self.drag = Cmd::Nothing;
                self.last_session_click = None;
                self.conn_mut().clear_pending_preview();
                self.desk.composing = false;
                self.desk.object = None;
                self.context_database = match *cmd {
                    Cmd::Databases => None,
                    Cmd::Object(i) | Cmd::Inspect(i) | Cmd::Expand(i)
                        if i < self.conn().objects.len() =>
                    {
                        self.desk.object = Some(self.conn().objects[i].clone());
                        None
                    }
                    Cmd::Session(i) if i < self.connections.len() => {
                        self.current = i;
                        None
                    }
                    Cmd::Database(i) if i < self.conn().databases.len() => {
                        Some(self.conn().databases[i].clone())
                    }
                    _ => {
                        self.menu = None;
                        ctx.notify();
                        return;
                    }
                };
                self.grid_focus = false;
                self.menu = Some(if self.desk.object.is_some() {
                    Menu::Object
                } else {
                    Menu::Explorer
                });
                self.menu_top = 0;
                self.context_at = (*x, *y);
            }
            Input::Press(cmd, x, y, shift, count) => {
                self.drag = Cmd::Nothing;
                // A click elsewhere keeps a valid cell value, as Enter would.
                if !self.keeps_cell(*cmd) {
                    self.close_cell();
                }
                if !find_bar(*cmd)
                    && let Some(find) = &mut self.find
                {
                    find.focused = false;
                }
                if *cmd != Cmd::GridFilter {
                    self.doc_mut().filtering = false;
                }
                if !matches!(cmd, Cmd::Complete(_)) {
                    self.completion = None;
                }
                // Selecting a server can collapse the previous tree and move the clicked row.
                let previous = self.last_session_click.take();
                let target = if *count == 2
                    && self.menu.is_none()
                    && self.form.is_none()
                    && !self.about
                    && self.confirm.is_none()
                    && let Some((id, px, py)) = previous
                    && (px - x).abs() < 6.
                    && (py - y).abs() < 6.
                    && let Some(index) = self.index_of(id)
                {
                    Cmd::Session(index)
                } else {
                    *cmd
                };
                self.desk.composing = false;
                match target {
                    Cmd::Tool(Work::Compose | Work::Field(_)) => {
                        self.command(target, ctx);
                        self.drag = target;
                        self.point(*x, *y, *shift, *count);
                    }
                    Cmd::Session(i) if i < self.connections.len() => {
                        if *count == 2 {
                            self.current = i;
                            self.grid_focus = false;
                            self.reconnect(i, true, ctx);
                        } else {
                            self.last_session_click = Some((self.connections[i].id, *x, *y));
                            self.command(target, ctx);
                        }
                    }
                    Cmd::Editor
                    | Cmd::Field(_)
                    | Cmd::FindField(_)
                    | Cmd::SplitX
                    | Cmd::SplitY
                    | Cmd::PanelSplit => {
                        self.drag = *cmd;
                        self.point(*x, *y, *shift, *count);
                    }
                    Cmd::Cell(i, j) => {
                        self.doc_mut().press_cell(i, j, *shift);
                        self.grid_focus = true;
                        // A double-click edits a cell of a result the grid can edit.
                        if *count == 2
                            && (self.doc().editing().is_some() || self.doc().editable().is_some())
                        {
                            self.edit_cell();
                        }
                    }
                    Cmd::Queries(Runs::Select(i)) if *count == 2 => {
                        self.queries_action(Runs::Select(i), ctx);
                        self.queries_action(Runs::Open, ctx);
                    }
                    _ => self.command(*cmd, ctx),
                }
            }
            Input::Drag(x, y) => self.point(*x, *y, true, 1),
            Input::Scroll(x, y, dx, dy, shift) => {
                self.completion = None;
                self.scroll(*x, *y, *dx, *dy, *shift)
            }
            Input::Key(k) => {
                self.key(k, ctx);
                self.after_key(ctx);
            }
            Input::Text(text) => {
                // Ask AI and the parameters dialog take typed text while open.
                if !self.ask_text(text)
                    && !self.parameters_text(text)
                    && self.confirm.is_none()
                    && !self.about
                    && self.menu.is_none()
                    && (!self.grid_focus || self.doc().filtering || self.typing_in_grid())
                    && !self.form.as_ref().is_some_and(|f| f.details)
                {
                    let chars: String = text.chars().filter(|c| !c.is_control()).collect();
                    if !chars.is_empty() {
                        self.insert(&chars);
                        let mut typed = chars.chars();
                        let trigger = match (typed.next(), typed.next()) {
                            (Some(c), None) => Trigger::Typed(c),
                            _ => Trigger::Refresh,
                        };
                        self.complete(trigger, ctx);
                    }
                }
            }
        }
        if edits && self.find.is_some() {
            self.refresh_find();
        }
        self.follow_snippet();
        // T-SQL analysis follows the editor once typing pauses.
        if edits {
            self.analyze_soon(ctx);
        }
        ctx.notify();
    }
}

/// Clicks inside the find bar keep its focus.
fn find_bar(cmd: Cmd) -> bool {
    matches!(
        cmd,
        Cmd::Find(_)
            | Cmd::FindField(_)
            | Cmd::FindNext(_)
            | Cmd::FindCase
            | Cmd::FindWord
            | Cmd::ReplaceOne
            | Cmd::ReplaceAll
    )
}

fn shifted(index: usize, delta: f32, max: usize) -> usize {
    let step = if delta > 0. {
        -3
    } else if delta < 0. {
        3
    } else {
        0
    };
    index.saturating_add_signed(step).min(max)
}

impl Studio {
    fn point(&mut self, x: f32, y: f32, shift: bool, count: u32) {
        let m = self.metrics();
        let step = self.fonts.advance;
        match self.drag {
            Cmd::PanelSplit => self.desk.width = (m.w - x).clamp(308., (m.w - 445.).max(308.)),
            Cmd::Tool(Work::Compose | Work::Field(_)) => {
                let left = if self.desk.prompt.is_some() {
                    m.form_x + 32.
                } else {
                    m.right + 24.
                };
                let cols = self.extra_cols();
                if let Some(field) = self.extra_editor() {
                    let col = field.left + ((x - left) / step).round() as usize;
                    field.click(0, col, shift);
                    if count == 2 {
                        field.word();
                    }
                    field.reveal(1, cols);
                }
            }
            Cmd::SplitX => self.tree_width = x.clamp(190., (m.w - 460.).max(190.)),
            Cmd::SplitY => {
                self.split = ((y - ui::EDIT_Y) / (m.end - ui::EDIT_Y).max(1.)).clamp(0.1, 0.9)
            }
            Cmd::FindField(i) => {
                let bar = ui::find_bar(&m, self.find.as_ref().is_some_and(|f| f.replacing));
                if let Some(find) = &mut self.find {
                    find.focus = i;
                    find.focused = true;
                    let field = &mut find.fields[i];
                    let col =
                        field.left + ((x - bar.field_x - 10.) / step).round().max(0.) as usize;
                    field.click(0, col, shift);
                    if count == 2 {
                        field.word();
                    }
                    field.reveal(1, bar.field_cols(step));
                }
            }
            Cmd::Editor => {
                if let Some(find) = &mut self.find {
                    find.focused = false;
                }
                self.grid_focus = false;
                let ed = &mut self.doc_mut().editor;
                let top = ed
                    .top
                    .min((ed.text.matches('\n').count() + 1).saturating_sub(m.lines));
                let row = top + ((y - ui::EDIT_Y) / ui::LINE) as usize;
                let col = ed.left + ((x - m.text_x) / step).round() as usize;
                ed.click(row, col, shift);
                if count == 2 {
                    ed.word();
                }
                ed.reveal(m.lines, m.cols);
            }
            Cmd::Field(idx) => {
                if let Some(f) = &mut self.form {
                    f.focus = idx;
                    let field = &mut f.fields[idx];
                    let padding = if m.form_h < 443. { 165. } else { 33. };
                    let col = field.left + ((x - m.form_x - padding) / step).round() as usize;
                    field.click(0, col, shift);
                    if count == 2 {
                        field.word();
                    }
                }
            }
            _ => {}
        }
    }

    fn scroll(&mut self, x: f32, y: f32, dx: f32, dy: f32, shift: bool) {
        if self.ask_scroll(dy) || self.parameters_scroll(dy) {
            return;
        }
        let m = self.metrics();
        if let Some(f) = &mut self.form
            && f.details
        {
            let max = f
                .error_lines(m.error_cols)
                .len()
                .saturating_sub(m.error_rows);
            f.error_row = shifted(f.error_row, dy, max);
            return;
        }
        if let Some(Cmd::Tool(Work::RunBlock(id))) = self.confirm {
            let max = ui::approval_scroll(self, id);
            let top = shifted(self.desk.approval.top, dy, max);
            self.desk.approval.show(top, max);
            return;
        }
        if self.queries.open && self.confirm.is_none() {
            self.queries_scroll(dy);
            return;
        }
        if self.compare.is_some() && self.menu.is_none() {
            let (rows, lines, split) = ui::compare_layout(&m);
            self.compare_scroll(x, dy, rows, lines, split);
            return;
        }
        if self.palette.is_some() && !self.palette_covered() {
            self.palette_scroll(dy);
            return;
        }
        if self.desk.prompt.is_some() || self.form.is_some() || self.about || self.confirm.is_some()
        {
            return;
        }
        if let Some(menu) = self.menu {
            let count = ui::items(self, menu).len();
            let y = match menu {
                Menu::Databases => 76.,
                Menu::Tabs => ui::TOP + 34.,
                Menu::Model | Menu::Agent => ui::TOP + 86.,
                _ => 36.,
            };
            let page = ((m.h - y - 14.) / 30.).max(1.) as usize;
            self.menu_top = shifted(self.menu_top, dy, count.saturating_sub(page));
        } else if x >= m.right && self.desk.panel.is_some() {
            if self.desk.panel == Some(Panel::Git) {
                let max = self
                    .desk
                    .repo
                    .as_ref()
                    .map_or(0, |r| r.files.len().saturating_sub(m.git_rows()));
                self.desk.git_top = shifted(self.desk.git_top, dy, max);
            } else if self.desk.history.open {
                let max = self.sessions().count().saturating_sub(m.history_rows());
                self.desk.history.top = shifted(self.desk.history.top.min(max), dy, max);
            } else {
                let max = ui::chat_lines(self).len().saturating_sub(m.chat_rows());
                let chat = &mut self.doc_mut().chat;
                chat.scroll = shifted(chat.scroll.min(max), -dy, max);
            }
        } else if x >= m.x && self.doc().monitor.is_some() {
            let page = ((m.end - ui::TOP - 160.) / ui::ROW).max(1.) as usize;
            self.monitor_scroll(dy, page);
        } else if x < m.x {
            self.tree_top = shifted(
                self.tree_top,
                dy,
                ui::tree_len(self).saturating_sub(m.tree_rows),
            );
        } else if y >= m.split {
            let t = self.t();
            let step = self.fonts.advance;
            if matches!(self.doc().output, Output::Problems) {
                let max = self.problems().len().saturating_sub(m.rows);
                let d = self.doc_mut();
                d.row = shifted(d.row, dy, max);
                return;
            }
            if let Some(count) = self.review_count() {
                let max = count.saturating_sub((m.rows / 2).max(1));
                if let Some(e) = self.doc_mut().edit.as_deref_mut() {
                    e.top = shifted(e.top, dy, max);
                }
                return;
            }
            let d = self.doc_mut();
            if let Some(view) = d.plan_view() {
                d.row = shifted(d.row, dy, view.len().saturating_sub(m.plan_rows()));
            } else if let Some(json) = d.json() {
                if shift || dx.abs() > dy.abs() {
                    let cols = ((m.right - m.x - 40.) / step).max(1.) as usize;
                    d.col = shifted(
                        d.col,
                        if shift { dy } else { dx },
                        json.width.saturating_sub(cols),
                    );
                } else {
                    d.row = shifted(d.row, dy, json.len().saturating_sub(m.json_rows()));
                }
            } else if matches!(d.output, Output::Messages) {
                let chars = ((m.right - m.x - 34.) / self.fonts.advance).max(1.) as usize;
                let d = self.doc_mut();
                let lines: usize = d
                    .result_messages(t)
                    .lines()
                    .map(|s| s.chars().count().div_ceil(chars).max(1))
                    .sum();
                d.row = shifted(d.row, dy, lines.saturating_sub(m.rows));
            } else if let Some(g) = d.grid() {
                if shift || dx.abs() > dy.abs() {
                    d.col = shifted(
                        d.col,
                        if shift { dy } else { dx },
                        g.columns.len().saturating_sub(1),
                    );
                } else {
                    // While editing, new rows follow the loaded ones.
                    let visible = d.edit_rows();
                    d.row = shifted(d.row, dy, visible.saturating_sub(m.rows));
                }
            }
        } else {
            let ed = &mut self.doc_mut().editor;
            if shift || dx.abs() > dy.abs() {
                let max = ed
                    .text
                    .lines()
                    .map(|l| l.chars().count())
                    .max()
                    .unwrap_or(0)
                    .saturating_sub(m.cols);
                ed.left = shifted(ed.left, if shift { dy } else { dx }, max);
            } else {
                let total = ed.text.matches('\n').count() + 1;
                ed.top = shifted(ed.top, dy, total.saturating_sub(m.lines));
            }
        }
    }

    pub(crate) fn insert(&mut self, text: &str) {
        let t = self.t();
        let m = self.metrics();
        if self.palette.is_some() && !self.palette_covered() {
            self.palette_text(text);
            return;
        }
        if self.queries.open {
            self.queries_text(text);
            return;
        }
        if self.compare.is_some() {
            self.compare_text(text);
            return;
        }
        if self.edit_text(text) {
            return;
        }
        if self.grid_focus && self.doc().filtering && self.form.is_none() {
            let line = text.lines().next().unwrap_or_default();
            if self.doc().filter_text().len() + line.len() <= 4096 {
                self.doc_mut().edit_filter(|e| e.replace(line, false));
            }
            return;
        }
        if self.desk.prompt.is_some() || self.desk.composing {
            let cols = self.extra_cols();
            if let Some(e) = self.extra_editor()
                && !text.contains(['\n', '\r', '\0'])
                && e.text.len() - e.selection().len() + text.len() <= 8192
            {
                e.replace(text, false);
                e.reveal(1, cols);
            }
            return;
        }
        if self.form.is_none() && self.find_focused() {
            return self.find_insert(text);
        }
        if let Some(f) = &mut self.form {
            if self.pending.is_some() {
                return;
            }
            let e = &mut f.fields[f.focus];
            if text.contains(['\n', '\r', '\0'])
                || text.len() + e.text.len() - e.selection().len() > 4096
            {
                f.error = t(
                    "Use a single line up to 4096 bytes.",
                    "El campo debe caber en una línea de hasta 4096 bytes.",
                )
                .into();
                return;
            }
            e.replace(text, false);
            e.reveal(1, m.field_chars);
        } else if self.doc().monitor.is_some() {
            // Typing on the Activity Monitor's tab edits nothing.
        } else {
            let doc = self.doc_mut();
            let clean = text.replace("\r\n", "\n").replace('\r', "\n");
            if doc.editor.text.len() - doc.editor.selection().len() + clean.len() > 4 * 1024 * 1024
            {
                self.error(t(
                    "Files are limited to 4 MiB.",
                    "El editor admite hasta 4 MiB por archivo.",
                ));
                return;
            }
            doc.editor.replace(&clean, true);
            doc.editor.reveal(m.lines, m.cols);
            doc.set_dirty(true);
            self.grid_focus = false;
        }
    }

    fn clipboard(&mut self, cmd: Cmd, ctx: &mut Ctx<'_>) {
        if self.desk.prompt.is_some() || self.desk.composing {
            if cmd == Cmd::Paste {
                self.insert(&ctx.clipboard().read().plain_text);
            } else if !self.desk.prompt.as_ref().is_some_and(|p| p.focus == 1)
                && let Some(e) = self.extra_editor()
                && !e.selected().is_empty()
            {
                ctx.clipboard()
                    .write(ClipboardContent::plain_text(e.selected().into()));
                if cmd == Cmd::Cut {
                    self.insert("");
                }
            }
            return;
        }
        if self.edit_clipboard(cmd, ctx) {
            return;
        }
        if self.form.is_none()
            && let Some(find) = self.find.as_ref().filter(|f| f.focused)
        {
            let field = &find.fields[find.focus];
            if cmd == Cmd::Paste {
                self.find_insert(&ctx.clipboard().read().plain_text);
            } else if !field.selected().is_empty() {
                ctx.clipboard()
                    .write(ClipboardContent::plain_text(field.selected().into()));
                if cmd == Cmd::Cut {
                    self.find_insert("");
                }
            }
            return;
        }
        if self.grid_focus && self.form.is_none() && self.doc().filtering {
            if cmd == Cmd::Paste {
                self.insert(&ctx.clipboard().read().plain_text);
            } else if let Some(filter) = self.doc().view().map(|v| v.filter.selected())
                && !filter.is_empty()
            {
                ctx.clipboard()
                    .write(ClipboardContent::plain_text(filter.into()));
                if cmd == Cmd::Cut {
                    self.insert("");
                }
            }
            return;
        }
        if self.grid_focus && self.form.is_none() && self.doc().json().is_some() {
            if cmd == Cmd::Copy {
                self.files(Cmd::CopyGrid, ctx);
            }
            return;
        }
        // Ctrl+C on the Chart tab copies the chart's points, like Copy chart data.
        if self.grid_focus && self.form.is_none() && matches!(self.doc().output, Output::Chart) {
            if cmd == Cmd::Copy {
                self.files(Cmd::CopyGrid, ctx);
            }
            return;
        }
        if self.grid_focus && self.form.is_none() && self.doc().plan_view().is_some() {
            if cmd == Cmd::Copy {
                self.copy_plan(ctx);
            }
            return;
        }
        if self.form.is_none() && self.doc().monitor.is_some() {
            if cmd == Cmd::Copy {
                self.monitor_action(crate::studio::monitor::Mon::Copy, ctx);
            }
            return;
        }
        if cmd == Cmd::Paste {
            let text = ctx.clipboard().read().plain_text;
            if !text.is_empty() {
                self.insert(&text);
            }
            return;
        }
        if self.grid_focus && self.form.is_none() {
            if let Some(text) = self.doc().copy_cells() {
                ctx.clipboard().write(ClipboardContent::plain_text(text));
            }
            return;
        }
        let editor = if let Some(f) = &self.form {
            if f.focus == 3 {
                return;
            }
            &f.fields[f.focus]
        } else {
            &self.doc().editor
        };
        if !editor.selected().is_empty() {
            ctx.clipboard()
                .write(ClipboardContent::plain_text(editor.selected().into()));
            if cmd == Cmd::Cut {
                self.insert("");
            }
        }
    }

    fn key(&mut self, k: &Keystroke, ctx: &mut Ctx<'_>) {
        let key = k.key.to_ascii_lowercase();
        let key = key.as_str();
        let ctrl = k.ctrl || k.cmd;
        // The suggestion popup sees keys first, Esc included. Closed, it takes none.
        if self.completion.is_some() && self.completion_key(key, ctrl, k.shift) {
            return;
        }
        // Ask AI and the parameters dialog take every key while open.
        if self.ask_key(k, ctx) || self.parameters_key(k, ctx) {
            return;
        }
        // Compare schemas keeps the keyboard while it is open.
        if self.compare.is_some() && self.compare_key(k, ctx) {
            return;
        }
        // The command palette takes every key, unless a dialog it opened covers it.
        if self.palette.is_some() && !self.palette_covered() {
            self.palette_key(k, ctx);
            return;
        }
        if key == "escape" {
            if self.menu.is_some()
                || self.desk.prompt.is_some()
                || self.form.is_some()
                || self.about
                || self.confirm.is_some()
                || self.queries.open
            {
                self.command(Cmd::Dismiss, ctx);
            } else if self.desk.composing {
                self.desk.composing = false;
            } else if self.find_focused() {
                self.close_find();
            } else if !self.grid_focus && self.snippet_key(key, false, false) {
                // Esc ends the snippet's placeholders and keeps the caret.
            } else if self.cell_editing() {
                // Esc leaves the cell as it was before the editor opened.
                self.cancel_cell();
            } else if self.grid_focus && self.doc_mut().clear_filter() {
                // Esc empties the result filter before it stops a query.
            } else if self.find.is_some() && !self.conn().busy {
                self.close_find();
            } else if self.conn().busy {
                self.command(Cmd::Stop, ctx);
            } else {
                self.grid_focus = false;
            }
            return;
        }
        if self.confirm.is_some() || self.about {
            return;
        }
        if self.queries.open {
            self.queries_key(k, ctx);
            return;
        }
        if self.form.as_ref().is_some_and(|f| f.details) {
            match key {
                "c" if ctrl => self.command(Cmd::CopyError, ctx),
                "enter" => self.command(Cmd::Dismiss, ctx),
                "up" | "pageup" => self.scroll(0., 0., 0., 1., false),
                "down" | "pagedown" => self.scroll(0., 0., 0., -1., false),
                _ => {}
            }
            return;
        }
        if self.menu.is_some() {
            self.menu = None;
        }
        if ctrl && matches!(key, "c" | "v" | "x") {
            self.clipboard(
                match key {
                    "c" => Cmd::Copy,
                    "x" => Cmd::Cut,
                    _ => Cmd::Paste,
                },
                ctx,
            );
            return;
        }
        if self.desk.prompt.is_some() || self.desk.composing {
            if key == "enter" {
                self.tool(
                    if self.desk.prompt.is_some() {
                        Work::Accept
                    } else {
                        Work::Send
                    },
                    ctx,
                );
            } else if key == "tab"
                && let Some(p) = &mut self.desk.prompt
            {
                p.focus = (p.focus + 1)
                    % p.count(self.connections[self.current].doc().chat.agent)
                        .max(1);
            } else {
                let cols = self.extra_cols();
                if let Some(e) = self.extra_editor() {
                    e.key(key, ctrl, k.shift, false);
                    e.reveal(1, cols);
                }
            }
            return;
        }
        let m = self.metrics();
        if let Some(f) = &mut self.form {
            if self.pending.is_some() {
                return;
            }
            match key {
                "tab" => {
                    let n = f.fields_count();
                    f.focus = (f.focus + if k.shift { n - 1 } else { 1 }) % n;
                }
                "enter" => self.connect(ctx),
                _ => {
                    let e = &mut f.fields[f.focus];
                    e.key(key, ctrl, k.shift, false);
                    e.reveal(1, m.field_chars);
                }
            }
            return;
        }
        if self.grid_focus && self.doc().json().is_some() && !ctrl {
            let cols = ((m.right - m.x - 40.) / self.fonts.advance).max(1.) as usize;
            let doc = self.doc_mut();
            let view = doc.json().unwrap();
            let page = m.json_rows();
            let max = view.len().saturating_sub(page);
            match key {
                "up" => doc.row = doc.row.saturating_sub(1),
                "down" => doc.row = (doc.row + 1).min(max),
                "pageup" => doc.row = doc.row.saturating_sub(page),
                "pagedown" => doc.row = (doc.row + page).min(max),
                "left" => doc.col = doc.col.saturating_sub(4),
                "right" => doc.col = (doc.col + 4).min(view.width.saturating_sub(cols)),
                "home" => doc.row = 0,
                "end" => doc.row = max,
                _ => {}
            }
            return;
        }
        // The Plan view scrolls with the keys. F5, F8 and F3 keep their meaning.
        if self.grid_focus
            && !ctrl
            && !matches!(key, "f5" | "f8" | "f3")
            && let Some(view) = self.doc().plan_view()
        {
            let page = m.plan_rows();
            let max = view.len().saturating_sub(page);
            let doc = self.doc_mut();
            match key {
                "up" => doc.row = doc.row.saturating_sub(1),
                "down" => doc.row = (doc.row + 1).min(max),
                "pageup" => doc.row = doc.row.saturating_sub(page),
                "pagedown" => doc.row = (doc.row + page).min(max),
                "home" => doc.row = 0,
                "end" => doc.row = max,
                _ => {}
            }
            return;
        }
        // The Chart tab moves the point it describes with the arrow keys.
        if self.grid_focus
            && !ctrl
            && !matches!(key, "f5" | "f8" | "f3")
            && matches!(self.doc().output, Output::Chart)
        {
            let t = self.t();
            let points = self.doc().chart_data(t).map_or(0, |d| d.labels.len());
            if self.doc_mut().chart_key(key, points) {
                return;
            }
        }
        // Grid editing: the cell editor, Insert, Delete and moves over new rows.
        if self.edit_key(key, ctrl, k.shift) {
            return;
        }
        // Ctrl+K edits the SQL, never a cell: in the cell editor it does nothing.
        if ctrl && key == "k" && self.cell_editing() {
            return;
        }
        let cmd = match (ctrl, key) {
            (true, "n") => Cmd::New,
            (true, "o") => Cmd::Open,
            (true, "s") => Cmd::Save,
            (true, "w") => Cmd::Close(self.conn().active),
            (true, "r") => Cmd::ToggleOutput,
            (true, "enter") if k.shift => Cmd::ApplyEdits,
            (true, "insert") => Cmd::InsertRow,
            (_, "f2") => Cmd::EditCell,
            (true, "enter") | (_, "f5") => Cmd::Run,
            (true, "h") if k.shift => Cmd::Queries(Runs::Toggle),
            (true, "p") if k.shift => Cmd::Palette,
            (true, "j") => Cmd::Snippets,
            (true, "k") => Cmd::Ask(crate::studio::ask::Act::Open),
            (true, " ") => Cmd::Suggest,
            (_, "f8") => Cmd::ToggleTree,
            (true, "tab") => Cmd::Tab((self.conn().active + 1) % self.conn().tabs.len()),
            (true, "f") if k.shift => Cmd::FormatSql,
            (true, "e") if k.shift => Cmd::ExportAll,
            (true, "a") if k.shift => Cmd::Monitor(crate::studio::monitor::Mon::Open),
            (true, "f") => Cmd::Find(false),
            (true, "h") if !k.shift => Cmd::Find(true),
            (true, "g") => Cmd::Tool(Work::Prompt(Dialog::GoToLine)),
            (true, "l") => Cmd::EstimatePlan,
            (true, "m") if k.shift => Cmd::Problems,
            (true, "m") => Cmd::ActualPlan,
            (_, "f3") => Cmd::FindNext(!k.shift),
            _ => Cmd::Nothing,
        };
        if cmd != Cmd::Nothing {
            self.command(cmd, ctx);
            return;
        }
        // The Activity Monitor's tab has no editor: keys move through its list.
        if self.doc().monitor.is_some() {
            let page = ((m.end - ui::TOP - 160.) / ui::ROW).max(1.) as usize;
            self.monitor_key(key, page);
            return;
        }
        if self.find_focused() {
            self.find_key(key, ctrl, k.shift);
            return;
        }
        if self.grid_focus && self.doc().filtering {
            let d = self.doc_mut();
            if matches!(key, "enter" | "tab" | "down") {
                d.filtering = false;
            } else {
                d.edit_filter(|e| e.key(key, ctrl, k.shift, false));
            }
            return;
        }
        if self.grid_focus
            && matches!(
                key,
                "up" | "down" | "left" | "right" | "pageup" | "pagedown"
            )
        {
            let cols = ((m.right - m.x - 53.) / 320.).max(1.) as usize;
            self.doc_mut().move_cell(key, k.shift, m.rows, cols);
            return;
        }
        self.grid_focus = false;
        // Tab and Shift+Tab visit a snippet's placeholders while it is active.
        if self.snippet_key(key, ctrl, k.shift) {
            return;
        }
        let d = self.doc_mut();
        if matches!(key, "pageup" | "pagedown") {
            let (line, col) = d.editor.location();
            d.editor.click(
                if key == "pageup" {
                    line.saturating_sub(m.lines)
                } else {
                    line + m.lines
                },
                col,
                k.shift,
            );
        } else {
            d.editor.key(key, ctrl, k.shift, true);
            if matches!(key, "backspace" | "delete" | "enter" | "tab")
                || ctrl && matches!(key, "z" | "y" | "/")
            {
                d.set_dirty(true);
            }
        }
        d.editor.reveal(m.lines, m.cols);
    }

    fn command(&mut self, cmd: Cmd, ctx: &mut Ctx<'_>) {
        use Cmd::*;
        let menu = self.menu.take();
        let t = self.t();
        // The Activity Monitor's tab has no editor, so editor commands do nothing there.
        if self.doc().monitor.is_some()
            && matches!(
                cmd,
                Find(_)
                    | FindNext(_)
                    | Snippets
                    | SaveSnippet
                    | Suggest
                    | FormatSql
                    | ToggleComment
                    | EstimatePlan
                    | ActualPlan
                    | Statistics
                    | ExportAll
                    | Save
                    | Tool(Work::Prompt(Dialog::GoToLine))
            )
        {
            return;
        }
        match cmd {
            Tool(tool) => self.tool(tool, ctx),
            Report(report) => self.report(report, ctx),
            Inspect(i) => self.inspect(i, ctx),
            Expand(i) => {
                if self
                    .conn()
                    .members
                    .as_ref()
                    .is_some_and(|(index, _)| *index == i)
                {
                    self.conn_mut().members = None;
                } else if let Some(obj) = self.conn().objects.get(i) {
                    self.request(
                        Request::Members {
                            schema: obj.schema.clone(),
                            name: obj.name.clone(),
                        },
                        ctx,
                    );
                }
            }
            Script(action) => {
                self.desk.action = action;
                self.menu = Some(Menu::Destination);
                self.menu_top = 0;
            }
            Destination(dest) => self.get_script(dest, ctx),
            Dismiss => {
                if self.desk.prompt.take().is_some() {
                    return;
                }
                let closed = self.confirm.take();
                if closed == Some(Cmd::RunProduction) {
                    self.drop_pending_exports();
                    self.forget_values(self.guarded().map(|c| c.id));
                    self.drop_guarded();
                }
                if closed == Some(Cmd::RunUnfiltered) {
                    self.drop_pending_exports();
                    self.forget_values(self.gated().map(|(_, c)| c.id));
                    self.drop_gate();
                }
                if closed == Some(Cmd::ApplyProduction) {
                    self.drop_apply();
                }
                if closed == Some(Cmd::Tool(Work::TrustRepo)) {
                    self.desk.review = None;
                    self.desk.notice =
                        t("Repository left untouched.", "No se tocó el repositorio.").into();
                }
                if closed.is_none() {
                    if let Some(f) = &mut self.form
                        && f.details
                    {
                        f.details = false;
                        return;
                    }
                    if self.form.take().is_some() {
                        self.pending = None;
                    }
                    self.about = false;
                    self.queries.open = false;
                    self.palette = None;
                }
            }
            Confirm => {
                if let Some(Cmd::Tool(Work::RunBlock(id))) = self.confirm
                    && !self.desk.approval.reviewed(ui::approval_scroll(self, id))
                {
                    return;
                }
                if let Some(c) = self.confirm.take() {
                    self.confirmed(c, ctx);
                }
            }
            Exit | Disconnect | Remove | Close(_) => {
                let ask = match cmd {
                    Exit => self.needs_confirmation(),
                    Disconnect => self.conn().driver.is_some() || self.conn().opening.is_some(),
                    Remove => !self.conn().scratch(),
                    Close(i) => self.conn().tabs.get(i).is_some_and(|d| d.dirty),
                    _ => false,
                };
                if ask {
                    self.confirm = Some(cmd);
                } else {
                    self.confirmed(cmd, ctx);
                }
            }
            #[cfg(not(target_os = "macos"))]
            Minimize => ctx.minimize_window(),
            #[cfg(not(target_os = "macos"))]
            Maximize => ctx.toggle_maximized_window(),
            OpenMenu(kind) => {
                if menu != Some(kind) {
                    self.menu = Some(kind);
                    self.menu_top = 0;
                }
            }
            About => self.about = true,
            Sample => self.sample(ctx),
            Reconnect => self.reconnect(self.current, true, ctx),
            NewHere => self.new_here(ctx),
            RememberPassword if self.pending.is_none() => {
                if let Some(f) = &mut self.form {
                    f.forget_password = !f.forget_password;
                }
            }
            Connect if self.pending.is_none() => {
                self.grid_focus = false;
                self.form = Some(Form::default());
            }
            AnotherDatabase if self.pending.is_none() => {
                let mut f = Form::for_profile(&self.conn().profile);
                f.fields[1] = Default::default();
                f.focus = 1;
                self.grid_focus = false;
                self.form = Some(f);
            }
            ShowError => {
                if let Some(f) = &mut self.form {
                    f.details = true;
                    f.error_row = 0;
                }
            }
            CopyError => {
                if let Some(f) = &mut self.form {
                    ctx.clipboard()
                        .write(ClipboardContent::plain_text(f.error.clone()));
                    f.copied = true;
                }
            }
            Submit => self.connect(ctx),
            Auth(a) if self.pending.is_none() => {
                if let Some(f) = &mut self.form {
                    f.auth = a;
                    f.focus = 0;
                    f.error.clear();
                    f.trust = false;
                    f.fields[3] = Default::default();
                }
            }
            Trust if self.pending.is_none() => {
                if let Some(f) = &mut self.form {
                    f.trust = !f.trust;
                }
            }
            New => self.new_tab(self.current),
            Tab(i) if i < self.conn().tabs.len() => {
                self.conn_mut().active = i;
                self.grid_focus = false;
                if self.desk.panel == Some(Panel::Chat) {
                    self.check_account("status", ctx);
                }
            }
            Session(i) if i < self.connections.len() => {
                self.connections[i].expanded = i != self.current || !self.connections[i].expanded;
                self.current = i;
                self.grid_focus = false;
                if self.desk.panel == Some(Panel::Chat) {
                    self.check_account("status", ctx);
                }
            }
            Refresh => self.request(
                Request::Catalog {
                    database: String::new(),
                },
                ctx,
            ),
            Databases => self.conn_mut().databases_open = !self.conn().databases_open,
            Database(i) => {
                if let Some(name) = self.conn().databases.get(i).cloned() {
                    self.request(Request::Catalog { database: name }, ctx);
                }
            }
            Folder(i) => self.conn_mut().folders[i] = !self.conn().folders[i],
            Object(i)
                if self
                    .conn()
                    .objects
                    .get(i)
                    .is_some_and(|o| !matches!(o.kind.as_str(), "table" | "view" | "proc")) =>
            {
                self.inspect(i, ctx)
            }
            Object(i) => self.open_object(i, ctx),
            // F5 on the Activity Monitor refreshes it. It has no SQL of its own.
            Run if self.doc().monitor.is_some() => {
                self.monitor_action(crate::studio::monitor::Mon::Refresh, ctx)
            }
            Run => self.run(ctx),
            Suggest => self.complete(Trigger::Manual, ctx),
            Complete(i) => self.accept_completion(i),
            Stop if self.conn().lookup.is_some() => self.cancel_lookup(),
            Stop if self.conn().busy => {
                let session = self.conn_mut();
                session.clear_pending_preview();
                if session.cancelling {
                    session.driver = None;
                } else if let Some(driver) = &session.driver {
                    match driver.cancel(t) {
                        Ok(()) => {
                            session.cancelling = true;
                            session.doc_mut().status = Status::Cancelling;
                        }
                        Err(e) => self.error(e.to_string()),
                    }
                }
            }
            Queries(act) => self.queries_action(act, ctx),
            SetLanguage(_) | SetTheme(_) | PreviewRows(_) | ToggleLimit | SaveHistory => {
                match cmd {
                    SetLanguage(lang) => self.preferences.language = lang,
                    SetTheme(theme) => self.preferences.theme = theme,
                    PreviewRows(rows) => self.preferences.preview_rows = rows,
                    ToggleLimit => self.preferences.limit_simple = !self.preferences.limit_simple,
                    SaveHistory => self.preferences.save_history = !self.preferences.save_history,
                    _ => unreachable!(),
                }
                if matches!(cmd, SetLanguage(_)) {
                    self.refresh_plan_views();
                }
                if !self.checking_ui
                    && let Err(err) = self.preferences.save()
                {
                    self.error(format!(
                        "{} {err}",
                        self.t()(
                            "Could not save settings.",
                            "No se pudieron guardar los ajustes."
                        )
                    ));
                }
            }
            ToggleTree => self.show_tree = !self.show_tree,
            ToggleOutput => self.show_output = !self.show_output,
            JsonBody => self.grid_focus = true,
            // Another result set keeps the Chart tab, with that set's chart.
            Set(i)
                if matches!(self.doc().output, Output::Chart)
                    && i < self.doc().result.sets.len() =>
            {
                let doc = self.doc_mut();
                doc.set = i;
                doc.reset_scroll();
                doc.chart.selected = None;
            }
            Messages | Results | Json | Set(_) => {
                self.show_output = true;
                let doc = self.doc_mut();
                if let Set(i) = cmd
                    && i < doc.result.sets.len()
                {
                    doc.set = i;
                }
                let json = cmd == Json || matches!(cmd, Set(_)) && doc.json().is_some();
                doc.output = if json && let Some(grid) = doc.grid() {
                    let Some(view) = crate::json_view::JsonView::from_grid(grid) else {
                        return self.error(t(
                            "This JSON exceeds 32 MiB. Select fewer rows.",
                            "El JSON supera 32 MiB. Selecciona menos filas.",
                        ));
                    };
                    Output::Json(view)
                } else if cmd == Messages {
                    Output::Messages
                } else {
                    Output::Table
                };
                doc.reset_scroll();
                self.grid_focus = doc.json().is_some();
            }
            Cell(i, j) => {
                self.doc_mut().press_cell(i, j, false);
                self.grid_focus = true;
            }
            Sort(col) if self.doc().grid().is_some_and(|g| col < g.columns.len()) => {
                self.doc_mut().sort_column(col);
                self.grid_focus = true;
            }
            GridFilter if self.doc().grid().is_some() => {
                self.doc_mut().filtering = true;
                self.grid_focus = true;
            }
            NextCols => {
                if self
                    .doc()
                    .grid()
                    .is_some_and(|g| self.doc().col + 1 < g.columns.len())
                {
                    self.doc_mut().col += 1;
                }
            }
            PrevCols => self.doc_mut().col = self.doc().col.saturating_sub(1),
            Paste | Cut | Copy => self.clipboard(cmd, ctx),
            Undo | Redo | SelectAll => {
                self.key(
                    &Keystroke {
                        key: match cmd {
                            Undo => "z",
                            Redo => "y",
                            _ => "a",
                        }
                        .into(),
                        ctrl: true,
                        ..Default::default()
                    },
                    ctx,
                );
            }
            CopyGrid | Export | Open | Save => self.files(cmd, ctx),
            Environment(environment) => match &mut self.form {
                Some(f) if self.pending.is_none() => f.environment = environment,
                Some(_) => {}
                None => self.set_environment(environment),
            },
            Transaction(commit) => {
                let then = self.confirm.take();
                let i = self.current;
                self.end_transaction(i, commit, then, ctx);
            }
            Transactions if self.conn().transactions > 0 => self.confirm = Some(Transactions),
            Find(replace) => self.open_find(replace),
            FindField(i) => {
                if let Some(find) = &mut self.find {
                    find.focus = i.min(usize::from(find.replacing));
                    find.focused = true;
                }
            }
            FindNext(forward) if self.find.is_some() => self.find_step(forward),
            FindNext(_) => self.open_find(false),
            FindCase | FindWord => self.find_option(cmd == FindWord),
            ReplaceOne => self.replace_one(),
            ReplaceAll => self.replace_all(),
            CloseFind => self.close_find(),
            GoToError => self.go_to_error(),
            EstimatePlan => self.estimate_plan(ctx),
            ActualPlan => self.toggle_capture(true),
            Statistics => self.toggle_capture(false),
            Plan => {
                let t = self.t();
                self.show_output = true;
                self.doc_mut().show_plan(t);
                self.grid_focus = true;
            }
            PlanBody => self.grid_focus = true,
            PlanRow(row) => self.select_plan_row(row),
            PlanIndex(row) => self.insert_plan_index(row),
            CopyPlan => self.copy_plan(ctx),
            PlanPin => self.pin_plan(),
            PlanCompare => self.compare_plan(),
            PlanClearBaseline => self.clear_baseline(),
            SavePlan => self.save_plan(ctx),
            Palette => self.open_palette(crate::palette::Mode::Everything, ctx),
            PaletteItem(i) => self.palette_accept(i, ctx),
            Snippets => self.open_snippets(ctx),
            SaveSnippet => self.save_selection(),
            EditSnippet(i) => self.edit_snippet(i),
            DeleteSnippet(i) if i < self.snippets.user.len() => self.confirm = Some(cmd),
            Parameters(act) => self.parameters_act(act, ctx),
            Ask(act) => self.ask_act(act, ctx),
            FormatSql => self.format_sql(ctx),
            Problems => self.toggle_problems(ctx),
            Problem(i) => self.go_to_problem(i),
            ToggleRule(i) => self.toggle_rule(i),
            EditMode => self.edit_mode(),
            EditCell if self.grid_focus => self.edit_cell(),
            SetNull => self.set_null(),
            InsertRow => self.insert_row(),
            DeleteRow => self.delete_row(),
            RevertCell | RevertRow | RevertAll => self.revert(cmd),
            ReviewChanges => self.review_changes(),
            ApplyEdits => self.apply_edits(ctx),
            RefreshGrid => self.refresh_grid(ctx),
            Compare(act) => self.compare_action(act, ctx),
            Chart => {
                self.show_output = true;
                let doc = self.doc_mut();
                if doc.grid().is_some() {
                    doc.output = Output::Chart;
                    doc.chart.selected = None;
                    self.grid_focus = true;
                }
            }
            ChartKind(kind) => self.doc_mut().chart_kind(kind),
            ChartX(column) => self.doc_mut().chart_x(column),
            ChartY(column) => {
                self.doc_mut().chart_y(column);
                // The Y menu stays open, to choose several columns.
                self.menu = Some(Menu::ChartY);
            }
            ChartAggregate(aggregate) => self.doc_mut().chart_aggregate(aggregate),
            ChartPoint(point) => {
                self.doc_mut().chart_select(point);
                self.grid_focus = true;
            }
            ExportAll => self.export_all(),
            Monitor(act) => self.monitor_action(act, ctx),
            ExportFormat(format) if self.confirm == Some(ExportAll) => {
                // A click on a format keeps the dialog open.
                self.export_format = format;
            }
            ToggleComment => {
                let m = self.metrics();
                self.grid_focus = false;
                let doc = self.doc_mut();
                let before = doc.editor.text.len();
                doc.editor.toggle_comment();
                doc.editor.reveal(m.lines, m.cols);
                if doc.editor.text.len() != before {
                    doc.set_dirty(true);
                }
            }
            _ => {}
        }
    }

    fn confirmed(&mut self, cmd: Cmd, ctx: &mut Ctx<'_>) {
        match cmd {
            Cmd::Tool(Work::RunBlock(id)) => self.run_approved(id, ctx),
            Cmd::Tool(Work::Task) => self.start_task(ctx),
            Cmd::Tool(Work::Forget(id)) => self.delete_session(id, ctx),
            Cmd::Tool(Work::TrustRepo) => self.trust_repo(ctx),
            Cmd::Exit if self.open_transactions() > 0 => self.exit_after_rollback(ctx),
            Cmd::Queries(Runs::Clear) => self.clear_queries(ctx),
            Cmd::Exit => ctx.terminate_app(TerminationMode::ForceTerminate, None),
            Cmd::RunProduction => self.run_guarded(ctx),
            Cmd::RunUnfiltered => self.run_gated(ctx),
            Cmd::ApplyProduction => self.send_edits(ctx),
            Cmd::Remove => self.remove_connection(ctx),
            Cmd::DeleteSnippet(i) => self.delete_snippet(i),
            Cmd::ExportAll => self.choose_export_file(ctx),
            Cmd::Monitor(crate::studio::monitor::Mon::Kill) => self.kill_confirmed(false, ctx),
            Cmd::Monitor(crate::studio::monitor::Mon::KillProduction) => {
                self.kill_confirmed(true, ctx)
            }
            Cmd::Disconnect => {
                self.conn_mut().disconnect();
                self.restore_next(ctx);
            }
            Cmd::Close(i) if !self.conn().busy && i < self.conn().tabs.len() => {
                let t = self.t();
                let c = self.conn_mut();
                c.tabs.remove(i);
                if c.tabs.is_empty() {
                    c.tabs
                        .push(Document::new(t("Query.sql", "Consulta.sql").into(), ""));
                }
                if i < c.active || c.active == c.tabs.len() {
                    c.active = c.active.saturating_sub(1);
                }
                self.grid_focus = false;
            }
            _ => {}
        }
    }
}
