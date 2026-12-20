use super::*;
use sql_studio::editor::{Kind, Lexer};

impl Canvas<'_> {
    pub(super) fn query(&mut self, s: &Studio) {
        let m = self.m;
        let d = s.doc();
        let e = &d.editor;
        let step = s.fonts.advance;
        let x = m.x;
        self.rect(r(x, TOP, m.w - x, 35.), TABS);
        let count = ((m.w - x - 74.) / 185.).max(1.) as usize;
        let first = (s.conn().active + 1).saturating_sub(count);
        let mut tx = x;
        for (idx, tab) in s.conn().tabs.iter().enumerate().skip(first).take(count) {
            let active = idx == s.conn().active;
            let cmd = Cmd::Tab(idx);
            let area = r(tx, TOP, 184., 35.);
            self.hit(area, cmd);
            if active || self.hot(cmd) {
                self.rect(area, if active { SURFACE } else { FAINT });
            }
            if active {
                self.rect(r(tx, TOP, 184., 3.), BLUE);
            }
            if let Some((tone, _)) = guard::environment_tones(s.conn().environment()) {
                self.rect(r(tx, TOP + 32., 184., 3.), tone);
            }
            let icon = match tab.preview_object().map(|object| object.kind.as_str()) {
                _ if tab.monitor.is_some() => "activity.svg",
                Some("table") => "table-2.svg",
                Some("view") => "panels-top-left.svg",
                _ => "file-code.svg",
            };
            self.icon(tx + 12., TOP + 10., icon, BLUE, 16.);
            self.text(
                r(tx + 35., TOP + 9., 116., 21.),
                tab.tab_label(),
                if active { INK } else { DIM },
                14.,
                active,
            );
            self.tool(
                r(tx + 154., TOP + 6., 24., 24.),
                "x.svg",
                "",
                Cmd::Close(idx),
                DIM,
            );
            tx += 185.;
        }
        self.tool(
            r(tx + 3., TOP + 4., 28., 28.),
            "plus.svg",
            "",
            Cmd::New,
            DIM,
        );
        if s.conn().tabs.len() > count {
            self.tool(
                r(m.w - 33., TOP + 4., 28., 28.),
                "chevron-down.svg",
                "",
                Cmd::OpenMenu(Menu::Tabs),
                DIM,
            );
        }
        if let Some(monitor) = &d.monitor {
            return self.monitor(s, monitor);
        }
        self.hit(r(x, TOP + 35., m.w - x, m.split - TOP - 35.), Cmd::Editor);
        self.rect(r(x, TOP + 35., 48., m.split - TOP - 35.), GUTTER);
        self.rect(r(x + 48., TOP + 35., 1., m.split - TOP - 35.), GUTTER_EDGE);
        let (line, col) = e.location();
        let selected = e.selection();
        let mut offset = 0;
        let mut lexer = Lexer::default();
        let total = e.text.matches('\n').count() + 1;
        let top = e.top.min(total.saturating_sub(m.lines));
        let findings = s.problems();
        for (idx, text) in e.text.split('\n').enumerate().take(top + m.lines) {
            let start = offset;
            offset += text.len() + 1;
            if idx < top {
                lexer.scan(text, |_, _, _| {});
                continue;
            }
            let y = EDIT_Y + (idx - top) as f32 * LINE;
            let active = idx == line && !s.grid_focus && !s.desk.composing;
            if active {
                self.rect(r(x + 49., y - 1., m.w - x - 49., LINE), CURRENT_LINE);
            }
            let num = (idx + 1).to_string();
            self.mono(
                x + 37. - step * num.len() as f32,
                y,
                44.,
                num,
                if active { BLUE } else { GRAY },
            );
            let chars: Vec<char> = text.chars().collect();
            if !selected.is_empty() && selected.start < offset && selected.end > start {
                let position = |p: usize| {
                    text[..p.saturating_sub(start).min(text.len())]
                        .chars()
                        .count()
                        .saturating_sub(e.left)
                        .min(m.cols)
                };
                let from = position(selected.start);
                let to = position(selected.end);
                self.rect(
                    r(
                        m.text_x + from as f32 * step,
                        y - 1.,
                        (to - from) as f32 * step,
                        LINE,
                    ),
                    SELECTION,
                );
            }
            self.find_marks(s, text, start, y);
            self.problem_marks(s, &findings, idx, text, y);
            let mut spans: Vec<(usize, usize, Kind)> = vec![];
            lexer.scan(text, |a, b, kind| {
                let a = a.max(e.left);
                let b = b.min(e.left + m.cols);
                if a >= b {
                    return;
                }
                if let Some(last) = spans.last_mut()
                    && last.2 == kind
                    && last.1 == a
                {
                    last.1 = b;
                } else {
                    spans.push((a, b, kind));
                }
            });
            for (a, b, kind) in spans {
                let tint = match kind {
                    Kind::Text => INK,
                    Kind::Keyword => KEYWORD,
                    Kind::Function => FUNCTION,
                    Kind::Number => NUMBER,
                    Kind::Comment => COMMENT,
                    Kind::String => LITERAL,
                };
                let chunk = chars[a..b]
                    .iter()
                    .map(|c| if *c == '\t' { ' ' } else { *c })
                    .collect::<String>();
                let px = m.text_x + (a - e.left) as f32 * step;
                self.mono(px, y, m.w - px, chunk, tint);
            }
            if active
                && s.form.is_none()
                && !s.find_focused()
                && col >= e.left
                && col - e.left < m.cols
            {
                self.rect(
                    r(m.text_x + (col - e.left) as f32 * step, y + 1., 1.5, 19.),
                    INK,
                );
            }
        }
        self.scroller(
            m.w - 10.,
            EDIT_Y,
            m.split - EDIT_Y - 9.,
            top,
            m.lines,
            total,
        );
        if m.split < m.end {
            self.rect(
                r(x, m.split - 5., m.w - x, 5.),
                if self.hot(Cmd::SplitY) { BLUE } else { EDGE },
            );
            self.hit(r(x, m.split - 6., m.w - x, 7.), Cmd::SplitY);
        }
        self.find_bar(s);
    }
}
