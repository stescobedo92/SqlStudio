use super::*;

/// Where the find bar sits over the editor. Input routing uses the same layout.
pub(crate) struct FindBar {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub field_x: f32,
    pub field_w: f32,
}

impl FindBar {
    pub fn field_cols(&self, step: f32) -> usize {
        ((self.field_w - 21.) / step).max(1.) as usize
    }
}

const CONTROLS: f32 = 260.;

pub(crate) fn find_bar(m: &Metrics, replacing: bool) -> FindBar {
    let w = (m.right - m.x - 80.).clamp(330., 500.);
    let x = m.right - w - 16.;
    let _ = replacing;
    FindBar {
        x,
        y: TOP + 40.,
        w,
        field_x: x + 8.,
        field_w: w - CONTROLS - 16.,
    }
}

impl Canvas<'_> {
    /// Marks the matches on one visible editor line. `start` is the line's byte offset.
    pub(super) fn find_marks(&mut self, s: &Studio, line: &str, start: usize, y: f32) {
        let Some(find) = &s.find else {
            return;
        };
        let e = &s.doc().editor;
        let end = start + line.len();
        let selection = e.selection();
        let first = find.matches.partition_point(|m| m.end <= start);
        let (cols, step, x) = (self.m.cols, s.fonts.advance, self.m.text_x);
        let column = |p: usize| {
            line[..p - start]
                .chars()
                .count()
                .saturating_sub(e.left)
                .min(cols)
        };
        for m in find.matches[first..].iter().take_while(|m| m.start < end) {
            // Matches are recomputed after each input. Skip any that no longer fit.
            let (a, b) = (m.start.max(start), m.end.min(end));
            if a > b || !line.is_char_boundary(a - start) || !line.is_char_boundary(b - start) {
                continue;
            }
            let (from, to) = (column(a), column(b));
            if to > from {
                self.rect(
                    r(
                        x + from as f32 * step,
                        y - 1.,
                        (to - from) as f32 * step,
                        LINE,
                    ),
                    if *m == selection {
                        FIND_CURRENT
                    } else {
                        FIND_MATCH
                    },
                );
            }
        }
    }

    pub(super) fn find_bar(&mut self, s: &Studio) {
        let Some(find) = &s.find else {
            return;
        };
        let t = s.t();
        let bar = find_bar(&self.m, find.replacing);
        let h = if find.replacing { 78. } else { 42. };
        if bar.x < self.m.x + 50. {
            return;
        }
        self.panel(r(bar.x, bar.y, bar.w, h));
        for (i, hint) in [t("Find", "Buscar"), t("Replace", "Reemplazar")]
            .into_iter()
            .enumerate()
            .take(1 + usize::from(find.replacing))
        {
            self.input_box(
                r(bar.field_x, bar.y + 5. + 36. * i as f32, bar.field_w, 31.),
                &find.fields[i],
                Cmd::FindField(i),
                find.focused && find.focus == i,
                false,
                hint,
            );
        }
        let mut x = bar.field_x + bar.field_w + 6.;
        let y = bar.y + 7.;
        for (label, cmd, on) in [
            ("Aa", Cmd::FindCase, find.case),
            ("ab", Cmd::FindWord, find.word),
        ] {
            let a = r(x, y, 30., 27.);
            if on || self.hot(cmd) {
                self.round(a, if on { PALE } else { TAB_HOT }, 4.);
            }
            self.text(
                r(x + 6., y + 4., 24., 19.),
                label,
                if on { BLUE } else { DIM },
                13.,
                true,
            );
            if cmd == Cmd::FindWord {
                self.rect(r(x + 7., y + 21., 16., 1.5), if on { BLUE } else { DIM });
            }
            self.hit(a, cmd);
            x += 32.;
        }
        let selection = s.doc().editor.selection();
        let count = if find.query().is_empty() {
            String::new()
        } else if find.matches.is_empty() {
            t("No results", "Sin resultados").into()
        } else if let Some(i) = find.current(&selection) {
            format!("{} {} {}", i + 1, t("of", "de"), find.matches.len())
        } else {
            format!(
                "{} {}",
                find.matches.len(),
                if find.matches.len() == 1 {
                    t("match", "resultado")
                } else {
                    t("matches", "resultados")
                }
            )
        };
        self.text(
            r(x + 4., y + 5., 100., 19.),
            count,
            if find.matches.is_empty() && !find.query().is_empty() {
                RED
            } else {
                DIM
            },
            12.5,
            false,
        );
        x += 108.;
        for (icon, cmd) in [
            ("chevron-left.svg", Cmd::FindNext(false)),
            ("chevron-right.svg", Cmd::FindNext(true)),
            ("x.svg", Cmd::CloseFind),
        ] {
            self.tool(r(x, y, 26., 27.), icon, "", cmd, DIM);
            x += 27.;
        }
        if find.replacing {
            let y = bar.y + 42.;
            let mut x = bar.field_x + bar.field_w + 6.;
            let width = (bar.x + bar.w - 8. - x - 6.) / 2.;
            for (label, cmd) in [
                (t("Replace", "Reemplazar"), Cmd::ReplaceOne),
                (t("Replace all", "Reemplazar todo"), Cmd::ReplaceAll),
            ] {
                let a = r(x, y, width, 28.);
                self.round(a, if self.hot(cmd) { PALE } else { FAINT }, 4.);
                self.text(r(x + 8., y + 5., width - 12., 19.), label, INK, 12.5, true);
                self.hit(a, cmd);
                x += width + 6.;
            }
        }
    }
}
