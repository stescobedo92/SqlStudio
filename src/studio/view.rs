//! How the user looks at each loaded result set. The rows stay exactly as the
//! server sent them: a view only keeps a sort, a filter and the row order they
//! produce. The grid, Copy, CSV, Ctrl+C and the selection summary follow the
//! view. JSON, the chat previews and the status bar row count read the
//! original result. Nothing here re-queries the server.
use super::Document;
use sql_studio::{
    db::Grid,
    editor::Editor,
    grid::{self, Direction, Summary},
};
use std::{borrow::Cow, ops::RangeInclusive};

#[derive(Default)]
pub struct GridView {
    pub sort: Option<(usize, Direction)>,
    pub filter: Editor,
    /// Visible rows in display order. `None` shows every loaded row as sent.
    order: Option<Vec<usize>>,
}

fn project(grid: &Grid, rows: &[usize], cols: RangeInclusive<usize>) -> Grid {
    let pick = |row: &[Option<String>]| cols.clone().map(|c| row[c].clone()).collect();
    Grid {
        columns: cols.clone().map(|c| grid.columns[c].clone()).collect(),
        rows: rows.iter().map(|&r| pick(&grid.rows[r])).collect(),
        kinds: rows
            .iter()
            .filter_map(|&r| grid.kinds.get(r))
            .map(|kinds| {
                cols.clone()
                    .map(|c| kinds.as_bytes().get(c).map_or('s', |k| *k as char))
                    .collect()
            })
            .collect(),
        truncated: grid.truncated,
    }
}

impl Document {
    pub fn view(&self) -> Option<&GridView> {
        self.views.get(self.set)
    }

    fn view_mut(&mut self) -> &mut GridView {
        if self.views.len() <= self.set {
            self.views.resize_with(self.set + 1, GridView::default);
        }
        &mut self.views[self.set]
    }

    fn order(&self) -> Option<&[usize]> {
        self.view()?.order.as_deref()
    }

    /// Rows the current view shows.
    pub fn visible(&self) -> usize {
        match self.order() {
            Some(order) => order.len(),
            None => self.grid().map_or(0, |g| g.rows.len()),
        }
    }

    /// The loaded row shown at a view position.
    pub fn row_at(&self, pos: usize) -> Option<usize> {
        match self.order() {
            Some(order) => order.get(pos).copied(),
            None => self.grid().filter(|g| pos < g.rows.len()).map(|_| pos),
        }
    }

    pub fn sorted(&self, col: usize) -> Option<Direction> {
        self.view()?
            .sort
            .filter(|(c, _)| *c == col)
            .map(|(_, direction)| direction)
    }

    /// Ascending, then descending, then the loaded order.
    pub fn sort_column(&mut self, col: usize) {
        let view = self.view_mut();
        view.sort = match view.sort {
            Some((c, Direction::Ascending)) if c == col => Some((col, Direction::Descending)),
            Some((c, Direction::Descending)) if c == col => None,
            _ => Some((col, Direction::Ascending)),
        };
        self.refresh_view();
    }

    pub fn filter_text(&self) -> &str {
        self.view().map_or("", |v| v.filter.text.as_str())
    }

    pub fn edit_filter(&mut self, edit: impl FnOnce(&mut Editor)) {
        let before = self.filter_text().to_owned();
        edit(&mut self.view_mut().filter);
        if self.filter_text() != before {
            self.refresh_view();
        }
    }

    /// Esc empties the filter. Returns whether it had anything to clear.
    pub fn clear_filter(&mut self) -> bool {
        let focused = std::mem::take(&mut self.filtering);
        if self.filter_text().is_empty() {
            return focused;
        }
        self.view_mut().filter = Editor::default();
        self.refresh_view();
        true
    }

    // Positions move when the order changes, so the selection starts over.
    fn refresh_view(&mut self) {
        let Some(grid) = self.grid() else {
            return;
        };
        let view = self.view().map(|v| (v.sort, v.filter.text.as_str()));
        let order = match view {
            Some((sort, filter)) if sort.is_some() || !filter.is_empty() => {
                Some(grid::order(grid, sort, filter))
            }
            _ => None,
        };
        self.view_mut().order = order;
        self.row = 0;
        self.selected = None;
        self.anchor = None;
    }

    fn select(&mut self, pos: usize, col: usize, extend: bool) {
        if !extend {
            self.anchor = None;
        } else if self.anchor.is_none() {
            self.anchor = Some(self.selected.unwrap_or((pos, col)));
        }
        self.selected = Some((pos, col));
    }

    pub fn press_cell(&mut self, pos: usize, col: usize, extend: bool) {
        self.filtering = false;
        self.select(pos, col, extend);
    }

    /// Arrow and page keys over visible rows. `page` rows and `cols` columns fit.
    pub fn move_cell(&mut self, key: &str, extend: bool, page: usize, cols: usize) {
        let (rows, columns) = (self.visible(), self.grid().map_or(0, |g| g.columns.len()));
        if rows == 0 || columns == 0 {
            return;
        }
        let (mut i, mut j) = self.selected.unwrap_or((0, 0));
        match key {
            "up" => i = i.saturating_sub(1),
            "down" => i += 1,
            "left" => j = j.saturating_sub(1),
            "right" => j += 1,
            "pageup" => i = i.saturating_sub(page),
            "pagedown" => i += page,
            _ => {}
        }
        let (i, j) = (i.min(rows - 1), j.min(columns - 1));
        self.select(i, j, extend);
        self.row = self.row.min(i).max((i + 1).saturating_sub(page));
        if j < self.col || j >= self.col + cols.max(1) {
            self.col = j;
        }
    }

    /// The selected rectangle as view positions and columns.
    pub fn range(&self) -> Option<(RangeInclusive<usize>, RangeInclusive<usize>)> {
        let (i, j) = self.selected?;
        let (a, b) = self.anchor.unwrap_or((i, j));
        let (rows, cols) = (self.visible(), self.grid()?.columns.len());
        let (top, left) = (a.min(i), b.min(j));
        if top >= rows || left >= cols {
            return None;
        }
        Some((top..=a.max(i).min(rows - 1), left..=b.max(j).min(cols - 1)))
    }

    fn range_rows(&self) -> Option<(Vec<usize>, RangeInclusive<usize>)> {
        let (rows, cols) = self.range()?;
        Some((rows.filter_map(|pos| self.row_at(pos)).collect(), cols))
    }

    pub fn summary(&self) -> Option<Summary> {
        let grid = self.grid()?;
        let (rows, cols) = self.range_rows()?;
        Some(grid::summarize(rows.iter().flat_map(|&r| {
            cols.clone()
                .map(move |c| (grid.rows[r][c].as_deref(), grid::kind(grid, r, c)))
        })))
    }

    /// The current set as the view shows it, for Copy and CSV.
    pub fn view_grid(&self) -> Option<Cow<'_, Grid>> {
        let grid = self.grid()?;
        Some(match self.order() {
            Some(order) if !grid.columns.is_empty() => {
                Cow::Owned(project(grid, order, 0..=grid.columns.len() - 1))
            }
            _ => Cow::Borrowed(grid),
        })
    }

    /// The selected rectangle as its own small grid, for Ctrl+C.
    pub fn range_grid(&self) -> Option<Grid> {
        let (rows, cols) = self.range_rows()?;
        Some(project(self.grid()?, &rows, cols))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sample() -> Document {
        let mut doc = Document::new("test.sql".into(), "");
        let rows = [
            ("b", Some("10.5"), Some("True")),
            ("a", None, Some("False")),
            ("C", Some("-2"), None),
            ("a", Some("0.25"), Some("True")),
        ];
        doc.result.sets.push(Grid {
            columns: vec!["name".into(), "amount".into(), "flag".into()],
            rows: rows
                .iter()
                .map(|(n, a, f)| {
                    vec![
                        Some(n.to_string()),
                        a.map(str::to_owned),
                        f.map(str::to_owned),
                    ]
                })
                .collect(),
            kinds: vec!["snb".into(), "ssb".into(), "sns".into(), "snb".into()],
            truncated: true,
        });
        doc.result.sets.push(Grid {
            columns: vec!["n".into()],
            rows: vec![vec![Some("2".into())], vec![Some("1".into())]],
            kinds: vec!["n".into(), "n".into()],
            truncated: false,
        });
        doc
    }

    fn shown(doc: &Document, col: usize) -> Vec<Option<String>> {
        (0..doc.visible())
            .map(|pos| doc.grid().unwrap().rows[doc.row_at(pos).unwrap()][col].clone())
            .collect()
    }

    #[test]
    fn header_clicks_cycle_the_sort_and_never_touch_loaded_rows() {
        let mut doc = sample();
        let loaded = doc.result.sets[0].rows.clone();
        doc.sort_column(1);
        assert_eq!(doc.sorted(1), Some(Direction::Ascending));
        assert_eq!(
            shown(&doc, 1),
            [
                Some("-2".into()),
                Some("0.25".into()),
                Some("10.5".into()),
                None
            ]
        );
        doc.sort_column(1);
        assert_eq!(doc.sorted(1), Some(Direction::Descending));
        assert_eq!(shown(&doc, 1)[0].as_deref(), Some("10.5"));
        doc.sort_column(1);
        assert_eq!(doc.sorted(1), None);
        assert_eq!(
            shown(&doc, 0),
            loaded.iter().map(|r| r[0].clone()).collect::<Vec<_>>()
        );
        doc.sort_column(0);
        assert_eq!(doc.row_at(0), Some(1));
        assert_eq!(doc.result.sets[0].rows, loaded);
        // Each result set keeps its own view.
        doc.set = 1;
        assert_eq!((doc.sorted(0), doc.row_at(0)), (None, Some(0)));
        doc.sort_column(0);
        assert_eq!(doc.row_at(0), Some(1));
        doc.set = 0;
        assert_eq!(doc.sorted(0), Some(Direction::Ascending));
        // A new result starts from the loaded order.
        doc.reset_grid();
        assert_eq!((doc.sorted(0), doc.row_at(0)), (None, Some(0)));
    }

    #[test]
    fn filter_counts_visible_rows_and_escape_clears_it() {
        let mut doc = sample();
        doc.sort_column(0);
        doc.edit_filter(|e| e.replace("A", false));
        assert_eq!(doc.visible(), 2);
        assert_eq!(doc.filter_text(), "A");
        assert_eq!(shown(&doc, 0), [Some("a".into()), Some("a".into())]);
        doc.edit_filter(|e| e.replace("zzz", false));
        assert_eq!(doc.visible(), 0);
        assert!(doc.clear_filter());
        assert_eq!((doc.visible(), doc.filter_text()), (4, ""));
        assert!(!doc.clear_filter());
        assert_eq!(doc.sorted(0), Some(Direction::Ascending));
    }

    #[test]
    fn shift_extends_a_rectangle_that_follows_the_view() {
        let mut doc = sample();
        doc.sort_column(1);
        doc.press_cell(0, 1, false);
        doc.move_cell("down", true, 10, 3);
        doc.move_cell("down", true, 10, 3);
        doc.move_cell("right", true, 10, 3);
        assert_eq!(doc.range(), Some((0..=2, 1..=2)));
        let s = doc.summary().unwrap();
        // -2, 0.25, 10.5 and the flags True, True (one NULL flag).
        assert_eq!((s.count, s.numbers), (5, 3));
        assert_eq!(s.sum.as_deref(), Some("8.75"));
        assert_eq!(
            (s.min.as_deref(), s.max.as_deref()),
            (Some("-2"), Some("10.5"))
        );
        let part = doc.range_grid().unwrap();
        assert_eq!(part.columns, ["amount", "flag"]);
        assert_eq!(part.rows[0], [Some("-2".into()), None]);
        doc.press_cell(3, 0, true);
        assert_eq!(doc.range(), Some((0..=3, 0..=1)));
        doc.move_cell("up", false, 10, 3);
        assert_eq!(
            (doc.selected, doc.range()),
            (Some((2, 0)), Some((2..=2, 0..=0)))
        );
        doc.move_cell("pagedown", false, 10, 3);
        assert_eq!(doc.selected, Some((3, 0)));
    }

    #[test]
    fn copy_view_keeps_columns_and_only_visible_rows_in_order() {
        let mut doc = sample();
        assert!(matches!(doc.view_grid(), Some(Cow::Borrowed(_))));
        doc.sort_column(1);
        doc.sort_column(1);
        doc.edit_filter(|e| e.replace("a", false));
        let view = doc.view_grid().unwrap();
        assert_eq!(view.columns.len(), 3);
        assert_eq!(view.rows.len(), 2);
        assert_eq!(view.rows[0][1].as_deref(), Some("0.25"));
        assert_eq!(view.rows[1][1], None);
        assert_eq!(view.kinds, ["snb", "ssb"]);
        assert!(view.truncated);
    }
}
