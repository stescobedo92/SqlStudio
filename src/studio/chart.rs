//! The Chart tab of a result. It reads the rows the Results view shows, in its
//! order, so sorting or filtering the grid changes the chart too. It only
//! draws loaded rows and never queries the server again.
use super::*;
use sql_studio::chart::{self, Aggregate, Data, Kind, Spec};
use sql_studio::db::Grid;
use sql_studio::preferences::Translate;

/// What the user chose for the chart of one result set. Choices stay while
/// the set keeps the same columns; another result starts from a first chart.
#[derive(Default)]
pub struct ChartState {
    spec: Option<Spec>,
    set: usize,
    columns: Vec<String>,
    /// The point whose values stay shown, chosen with a click or the arrow keys.
    pub selected: Option<usize>,
}

impl Document {
    /// The chart of the current result set: the user's choices while they fit
    /// its columns, otherwise a first chart. `None` without a numeric column.
    pub fn chart_spec(&self) -> Option<Spec> {
        let grid = self.grid()?;
        match &self.chart.spec {
            Some(spec) if self.chart.set == self.set && self.chart.columns == grid.columns => {
                Some(spec.clone())
            }
            _ => chart::default_spec(grid),
        }
    }

    /// Loaded rows in the order the Results view shows them.
    pub fn view_rows(&self) -> Vec<usize> {
        (0..self.visible())
            .filter_map(|pos| self.row_at(pos))
            .collect()
    }

    pub fn chart_data(&self, t: Translate) -> Option<Data> {
        let spec = self.chart_spec()?;
        Some(chart::extract(
            self.grid()?,
            &self.view_rows(),
            &spec,
            t("Other", "Otros"),
        ))
    }

    /// The chart's points as a table, for Copy chart data.
    pub fn chart_table(&self, t: Translate) -> Option<Grid> {
        let spec = self.chart_spec()?;
        let name = &self.grid()?.columns[spec.x];
        Some(chart::table(&self.chart_data(t)?, name))
    }

    fn change_chart(&mut self, change: impl FnOnce(&mut Spec)) {
        let Some(mut spec) = self.chart_spec() else {
            return;
        };
        change(&mut spec);
        spec.ys.truncate(spec.kind.max_series());
        let columns = self.grid().map(|g| g.columns.clone()).unwrap_or_default();
        self.chart = ChartState {
            spec: Some(spec),
            set: self.set,
            columns,
            selected: None,
        };
    }

    pub fn chart_kind(&mut self, kind: Kind) {
        self.change_chart(|spec| spec.kind = kind);
    }

    pub fn chart_x(&mut self, column: usize) {
        if self.grid().is_some_and(|g| column < g.columns.len()) {
            self.change_chart(|spec| spec.x = column);
        }
    }

    /// Adds or removes a Y column. The last one stays, and a chart never
    /// draws more series than its type allows.
    pub fn chart_y(&mut self, column: usize) {
        if !self
            .grid()
            .is_some_and(|g| chart::numeric_columns(g).contains(&column))
        {
            return;
        }
        self.change_chart(|spec| {
            let max = spec.kind.max_series();
            if let Some(at) = spec.ys.iter().position(|&c| c == column) {
                if spec.ys.len() > 1 {
                    spec.ys.remove(at);
                }
            } else if max == 1 {
                spec.ys = vec![column];
            } else if spec.ys.len() < max {
                spec.ys.push(column);
            }
        });
    }

    pub fn chart_aggregate(&mut self, aggregate: Aggregate) {
        self.change_chart(|spec| spec.aggregate = aggregate);
    }

    /// A click on a point keeps its values shown. Another click hides them.
    pub fn chart_select(&mut self, point: usize) {
        self.chart.selected = (self.chart.selected != Some(point)).then_some(point);
    }

    /// Left and right move the shown point, Home and End jump to the ends.
    pub fn chart_key(&mut self, key: &str, points: usize) -> bool {
        let last = points.saturating_sub(1);
        let at = self.chart.selected;
        let next = match key {
            "right" | "down" => at.map_or(0, |i| (i + 1).min(last)),
            "left" | "up" => at.map_or(last, |i| i.saturating_sub(1)),
            "home" => 0,
            "end" => last,
            _ => return false,
        };
        self.chart.selected = (points > 0).then_some(next);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::view::tests::sample;
    use sql_studio::preferences::Language;

    fn t() -> Translate {
        Language::En.translator()
    }

    fn labels(doc: &Document) -> Vec<String> {
        doc.chart_data(t()).unwrap().labels
    }

    #[test]
    fn the_chart_follows_the_sorted_and_filtered_view() {
        let mut doc = sample();
        // name, amount and flag: the first chart sums amount by name.
        let spec = doc.chart_spec().unwrap();
        assert_eq!(
            (spec.x, spec.ys.clone(), spec.aggregate),
            (0, vec![1], Aggregate::Sum)
        );
        assert_eq!(labels(&doc), ["b", "a", "C"]);
        doc.sort_column(1);
        assert_eq!(doc.view_rows(), [2, 3, 0, 1]);
        assert_eq!(labels(&doc), ["C", "a", "b"]);
        doc.edit_filter(|e| e.replace("b", false));
        assert_eq!(labels(&doc), ["b"]);
        let data = doc.chart_data(t()).unwrap();
        assert_eq!(data.series[0].values[0].as_ref().unwrap().text, "10.5");
        // The loaded rows never change.
        assert_eq!(doc.result.sets[0].rows.len(), 4);
    }

    #[test]
    fn choices_stay_with_the_columns_they_were_made_for() {
        let mut doc = sample();
        doc.chart_kind(Kind::Line);
        doc.chart_aggregate(Aggregate::Max);
        assert_eq!(doc.chart_spec().unwrap().kind, Kind::Line);
        // The second result set has other columns: it starts from a first chart.
        doc.set = 1;
        let other = doc.chart_spec().unwrap();
        assert_eq!((other.kind, other.x, other.ys), (Kind::Bar, 0, vec![0]));
        doc.set = 0;
        assert_eq!(doc.chart_spec().unwrap().aggregate, Aggregate::Max);
        // A new result with other columns does too.
        doc.result.sets[0].columns[1] = "renamed".into();
        assert_eq!(doc.chart_spec().unwrap().kind, Kind::Bar);
    }

    #[test]
    fn y_columns_toggle_keep_one_and_respect_the_cap() {
        let mut doc = sample();
        doc.result.sets[0].kinds = vec!["snn".into(); 4];
        doc.result.sets[0].rows[0][2] = Some("1".into());
        doc.chart_y(2);
        assert_eq!(doc.chart_spec().unwrap().ys, [1, 2]);
        doc.chart_y(1);
        assert_eq!(doc.chart_spec().unwrap().ys, [2]);
        // The last Y column stays.
        doc.chart_y(2);
        assert_eq!(doc.chart_spec().unwrap().ys, [2]);
        // A pie draws one series: choosing it keeps only the first Y column.
        doc.chart_y(1);
        doc.chart_kind(Kind::Pie);
        assert_eq!(doc.chart_spec().unwrap().ys, [2]);
        doc.chart_y(1);
        assert_eq!(doc.chart_spec().unwrap().ys, [1]);
        // Out of range columns are ignored.
        doc.chart_y(9);
        doc.chart_x(9);
        assert_eq!(doc.chart_spec().unwrap().x, 0);
    }

    #[test]
    fn points_are_chosen_by_click_or_arrow_keys() {
        let mut doc = sample();
        doc.chart_select(2);
        assert_eq!(doc.chart.selected, Some(2));
        doc.chart_select(2);
        assert_eq!(doc.chart.selected, None);
        assert!(doc.chart_key("right", 3));
        assert_eq!(doc.chart.selected, Some(0));
        assert!(doc.chart_key("end", 3));
        assert_eq!(doc.chart.selected, Some(2));
        assert!(doc.chart_key("right", 3));
        assert_eq!(doc.chart.selected, Some(2));
        assert!(doc.chart_key("left", 3));
        assert_eq!(doc.chart.selected, Some(1));
        assert!(!doc.chart_key("x", 3));
        // Another choice starts over.
        doc.chart_kind(Kind::Area);
        assert_eq!(doc.chart.selected, None);
    }

    #[test]
    fn chart_data_copies_as_a_table_with_exact_values() {
        let doc = sample();
        let table = doc.chart_table(t()).unwrap();
        assert_eq!(table.columns, ["name", "amount"]);
        assert_eq!(
            table.rows,
            [
                [Some("b".into()), Some("10.5".into())],
                [Some("a".into()), Some("0.25".into())],
                [Some("C".into()), Some("-2".into())],
            ]
        );
    }
}
