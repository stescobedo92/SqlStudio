//! Quick charts from the rows a query already loaded. A chart reads the grid
//! in the order of its current view, so it follows the sort and the filter of
//! the Results tab. Nothing here talks to the server: values stay exact
//! decimal strings from the driver, and aggregates reuse the grid's exact
//! summary. Plot positions are `f64` only for drawing.
use crate::db::Grid;
use crate::grid::{self, Decimal};
use crate::preferences::Language;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Bar,
    HorizontalBar,
    Line,
    Area,
    Pie,
    Scatter,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Bar,
        Kind::HorizontalBar,
        Kind::Line,
        Kind::Area,
        Kind::Pie,
        Kind::Scatter,
    ];

    /// How many Y columns the chart draws at most.
    pub fn max_series(self) -> usize {
        match self {
            Kind::Pie => 1,
            Kind::Scatter => MAX_SCATTER_SERIES,
            _ => MAX_SERIES,
        }
    }

    /// Bars and pie slices name categories. The other kinds can place points
    /// by a number or a date.
    pub fn categorical(self) -> bool {
        matches!(self, Kind::Bar | Kind::HorizontalBar | Kind::Pie)
    }
}

/// How rows that share an X value become one point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aggregate {
    /// Every row is its own point.
    #[default]
    None,
    Sum,
    Avg,
    Count,
    Min,
    Max,
}

impl Aggregate {
    pub const ALL: [Aggregate; 6] = [
        Aggregate::None,
        Aggregate::Sum,
        Aggregate::Avg,
        Aggregate::Count,
        Aggregate::Min,
        Aggregate::Max,
    ];
}

/// The colors follow a validated eight-hue categorical palette, so a chart
/// never draws more series than that. Scatter points overlap, and only the
/// first three hues stay apart from every other one.
pub const MAX_SERIES: usize = 8;
pub const MAX_SCATTER_SERIES: usize = 3;
/// Above this many slices a pie reads poorly. The smallest fold into Other.
pub const PIE_SLICES: usize = 8;

/// What the user chose: the chart type, the X column, the Y columns and the
/// aggregation. Columns are indices into the grid.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spec {
    pub kind: Kind,
    pub x: usize,
    pub ys: Vec<usize>,
    pub aggregate: Aggregate,
}

/// What the X values are, which decides how points are placed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    #[default]
    Category,
    Number,
    Date,
}

/// One plotted value: the exact text, and a number to place it with.
#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    pub text: String,
    pub number: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub name: String,
    /// One entry per point. `None` where the point has no value.
    pub values: Vec<Option<Value>>,
}

/// The points of a chart, ready to lay out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub axis: Axis,
    /// The X text of each point.
    pub labels: Vec<String>,
    /// Each point's place on a number or date axis, or its index on a category axis.
    pub positions: Vec<f64>,
    pub series: Vec<Series>,
    /// Rows of the view the chart read.
    pub rows: usize,
    /// Y cells left out because they are NULL or not a number.
    pub skipped: usize,
    /// Rows left out because their X is NULL.
    pub missing_x: usize,
    /// Aggregates too large to add up exactly.
    pub overflow: usize,
    /// Pie values that are zero or negative, which a slice cannot show.
    pub nonpositive: usize,
    /// Pie categories folded into the last slice, Other.
    pub folded: usize,
}

/// The exact text of a cell the driver marked as a number, if it parses.
fn number_at(grid: &Grid, row: usize, col: usize) -> Option<&str> {
    let text = grid.rows.get(row)?.get(col)?.as_deref()?;
    (grid::kind(grid, row, col) == b'n' && Decimal::parse(text).is_some()).then_some(text)
}

fn cell(grid: &Grid, row: usize, col: usize) -> Option<&str> {
    grid.rows.get(row)?.get(col)?.as_deref()
}

fn float(text: &str) -> f64 {
    text.trim().parse::<f64>().unwrap_or(0.)
}

/// Columns that hold at least one number the driver marked as such.
pub fn numeric_columns(grid: &Grid) -> Vec<usize> {
    (0..grid.columns.len())
        .filter(|&col| (0..grid.rows.len()).any(|row| number_at(grid, row, col).is_some()))
        .collect()
}

/// A first chart for a result: the first text column against the first
/// numeric one, summed when X repeats. `None` without a numeric column.
pub fn default_spec(grid: &Grid) -> Option<Spec> {
    let numeric = numeric_columns(grid);
    let x = (0..grid.columns.len())
        .find(|c| !numeric.contains(c))
        .unwrap_or(0);
    // A result with one numeric column charts it against itself.
    let y = numeric
        .iter()
        .copied()
        .find(|&c| c != x)
        .or_else(|| numeric.first().copied())?;
    let rows: Vec<usize> = (0..grid.rows.len()).collect();
    let kind = if x_axis(grid, &rows, x) == Axis::Date {
        Kind::Line
    } else {
        Kind::Bar
    };
    let mut seen = std::collections::HashSet::new();
    let repeats = rows
        .iter()
        .filter_map(|&r| cell(grid, r, x))
        .any(|text| !seen.insert(text));
    Some(Spec {
        kind,
        x,
        ys: vec![y],
        aggregate: if repeats {
            Aggregate::Sum
        } else {
            Aggregate::None
        },
    })
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    }
}

/// Days since 1970-01-01 for `YYYY-MM-DD`, with an optional time of day.
pub fn date_value(text: &str) -> Option<f64> {
    let text = text.trim();
    let digits = |s: &str| -> Option<i64> {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse().ok())
            .flatten()
    };
    let date = text.get(..10)?;
    let b = date.as_bytes();
    if b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (year, month, day) = (
        digits(&date[..4])?,
        digits(&date[5..7])?,
        digits(&date[8..])?,
    );
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }
    let mut value = days_from_civil(year, month, day) as f64;
    let rest = &text[10..];
    if rest.is_empty() {
        return Some(value);
    }
    let time = rest.strip_prefix([' ', 'T'])?;
    // An offset or a zone marker after the time does not move the point.
    let end = time.find(['Z', '+', '-']).unwrap_or(time.len());
    let mut parts = time[..end].trim().split(':');
    let hour = digits(parts.next()?)?;
    let minute = digits(parts.next()?)?;
    let second = match parts.next() {
        Some(s) => {
            let whole = s.split('.').next()?;
            if s.split('.').nth(1).is_some_and(|f| digits(f).is_none()) {
                return None;
            }
            digits(whole)?
        }
        None => 0,
    };
    if parts.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    value += (hour * 3600 + minute * 60 + second) as f64 / 86_400.;
    Some(value)
}

/// How the X values of these rows read: all numbers, all dates or categories.
pub fn x_axis(grid: &Grid, rows: &[usize], x: usize) -> Axis {
    let (mut any, mut numbers, mut dates) = (false, true, true);
    for &row in rows {
        let Some(text) = cell(grid, row, x) else {
            continue;
        };
        any = true;
        numbers &= number_at(grid, row, x).is_some();
        dates &= date_value(text).is_some();
        if !numbers && !dates {
            return Axis::Category;
        }
    }
    match (any, numbers, dates) {
        (true, true, _) => Axis::Number,
        (true, false, true) => Axis::Date,
        _ => Axis::Category,
    }
}

/// One point before its values: its X text and the rows it stands for.
struct Point {
    label: String,
    position: f64,
    rows: Vec<usize>,
}

fn value(text: String) -> Value {
    let number = float(&text);
    Value { text, number }
}

/// The chart's points from `rows`, the loaded rows in the view's order.
/// `other` names the slice that holds the smallest pie categories.
pub fn extract(grid: &Grid, rows: &[usize], spec: &Spec, other: &str) -> Data {
    let mut data = Data::default();
    let columns = grid.columns.len();
    if spec.x >= columns {
        return data;
    }
    let ys: Vec<usize> = spec
        .ys
        .iter()
        .copied()
        .filter(|&c| c < columns)
        .take(spec.kind.max_series())
        .collect();
    let mut used = Vec::new();
    for &row in rows.iter().filter(|&&r| r < grid.rows.len()) {
        if cell(grid, row, spec.x).is_some() {
            used.push(row);
        } else {
            data.missing_x += 1;
        }
    }
    data.rows = used.len();
    data.axis = if spec.kind.categorical() {
        Axis::Category
    } else {
        x_axis(grid, &used, spec.x)
    };
    // Rows that share an X become one point, in the order the view first shows them.
    let mut points: Vec<Point> = Vec::new();
    let mut index = std::collections::HashMap::new();
    for row in used {
        let label = cell(grid, row, spec.x).unwrap_or_default();
        if spec.aggregate != Aggregate::None
            && let Some(&at) = index.get(label)
        {
            let point: &mut Point = &mut points[at];
            point.rows.push(row);
            continue;
        }
        index.insert(label, points.len());
        let position = match data.axis {
            Axis::Category => points.len() as f64,
            Axis::Number => float(label),
            Axis::Date => date_value(label).unwrap_or(0.),
        };
        points.push(Point {
            label: label.to_owned(),
            position,
            rows: vec![row],
        });
    }
    if data.axis != Axis::Category {
        // A line runs from left to right, whatever the order of the rows.
        points.sort_by(|a, b| a.position.total_cmp(&b.position));
    }
    let mut series: Vec<Series> = ys
        .iter()
        .map(|&col| Series {
            name: grid.columns[col].clone(),
            values: Vec::with_capacity(points.len()),
        })
        .collect();
    for point in &points {
        for (s, &col) in series.iter_mut().zip(&ys) {
            let numbers = point
                .rows
                .iter()
                .filter(|&&r| number_at(grid, r, col).is_some())
                .count();
            data.skipped += point.rows.len() - numbers;
            let text = if spec.aggregate == Aggregate::None {
                number_at(grid, point.rows[0], col).map(str::to_owned)
            } else if numbers == 0 {
                None
            } else {
                let summary = grid::summarize(
                    point
                        .rows
                        .iter()
                        .map(|&r| (cell(grid, r, col), grid::kind(grid, r, col))),
                );
                let exact = match spec.aggregate {
                    Aggregate::Sum => summary.sum,
                    Aggregate::Avg => summary.avg,
                    Aggregate::Count => Some(summary.numbers.to_string()),
                    Aggregate::Min => summary.min,
                    Aggregate::Max => summary.max,
                    Aggregate::None => unreachable!(),
                };
                if exact.is_none() {
                    data.overflow += 1;
                }
                exact
            };
            s.values.push(text.map(value));
        }
    }
    data.labels = points.iter().map(|p| p.label.clone()).collect();
    data.positions = points.iter().map(|p| p.position).collect();
    data.series = series;
    if spec.kind == Kind::Pie {
        pie(&mut data, other);
    }
    data
}

/// Keeps the slices a pie can show: positive values, at most `PIE_SLICES`,
/// with the smallest summed exactly into Other.
fn pie(data: &mut Data, other: &str) {
    let Some(series) = data.series.first_mut() else {
        return;
    };
    let mut keep: Vec<usize> = Vec::new();
    for (i, v) in series.values.iter().enumerate() {
        match v {
            Some(v) if v.number > 0. => keep.push(i),
            Some(_) => data.nonpositive += 1,
            None => {}
        }
    }
    let mut folded = Vec::new();
    if keep.len() > PIE_SLICES {
        let mut by_size = keep.clone();
        by_size.sort_by(|&a, &b| {
            let n = |i: usize| series.values[i].as_ref().map_or(0., |v| v.number);
            n(b).total_cmp(&n(a))
        });
        folded = by_size.split_off(PIE_SLICES - 1);
        keep.retain(|i| !folded.contains(i));
    }
    let mut labels: Vec<String> = keep.iter().map(|&i| data.labels[i].clone()).collect();
    let mut values: Vec<Option<Value>> = keep.iter().map(|&i| series.values[i].clone()).collect();
    if !folded.is_empty() {
        let texts: Vec<String> = folded
            .iter()
            .filter_map(|&i| series.values[i].as_ref().map(|v| v.text.clone()))
            .collect();
        let sum = grid::summarize(texts.iter().map(|t| (Some(t.as_str()), b'n'))).sum;
        if sum.is_none() {
            data.overflow += 1;
        }
        labels.push(other.to_owned());
        values.push(sum.map(value));
    }
    data.folded = folded.len();
    data.positions = (0..labels.len()).map(|i| i as f64).collect();
    data.labels = labels;
    series.values = values;
    data.series.truncate(1);
}

/// The chart's data as a small grid for Copy chart data: the X column, then
/// one column per series, with the exact values.
pub fn table(data: &Data, x_name: &str) -> Grid {
    let mut columns = vec![x_name.to_owned()];
    columns.extend(data.series.iter().map(|s| s.name.clone()));
    let kinds = format!("s{}", "n".repeat(data.series.len()));
    Grid {
        columns,
        rows: data
            .labels
            .iter()
            .enumerate()
            .map(|(i, label)| {
                std::iter::once(Some(label.clone()))
                    .chain(
                        data.series
                            .iter()
                            .map(|s| s.values[i].as_ref().map(|v| v.text.clone())),
                    )
                    .collect()
            })
            .collect(),
        kinds: vec![kinds; data.labels.len()],
        truncated: false,
    }
}

/// 1, 2, 5 or 10 times a power of ten, close to `x`.
fn nice(x: f64) -> f64 {
    let exponent = x.log10().floor();
    let base = 10f64.powf(exponent);
    let fraction = x / base;
    let step = if fraction < 1.5 {
        1.
    } else if fraction < 3. {
        2.
    } else if fraction < 7. {
        5.
    } else {
        10.
    };
    step * base
}

/// Decimals that write `step` exactly, up to eight.
fn decimals(step: f64) -> usize {
    let text = format!("{:.8}", step.abs());
    let text = text.trim_end_matches('0');
    text.split_once('.').map_or(0, |(_, frac)| frac.len())
}

fn round_to(value: f64, places: usize) -> f64 {
    let factor = 10f64.powi(places as i32);
    let rounded = (value * factor).round() / factor;
    if rounded == 0. { 0. } else { rounded }
}

/// Round axis values that cover `min..=max` with about `count` ticks.
pub fn ticks(min: f64, max: f64, count: usize) -> Vec<f64> {
    if !min.is_finite() || !max.is_finite() {
        return Vec::new();
    }
    let (mut lo, mut hi) = (min.min(max), min.max(max));
    if hi - lo <= f64::EPSILON * hi.abs().max(1.) {
        if lo == 0. {
            hi = 1.;
        } else {
            let pad = lo.abs() * 0.1;
            lo -= pad;
            hi += pad;
        }
    }
    let step = nice((hi - lo) / (count.max(2) - 1) as f64);
    if !step.is_finite() || step <= 0. {
        return Vec::new();
    }
    let (first, last) = ((lo / step).floor() as i64, (hi / step).ceil() as i64);
    let places = decimals(step);
    (first..=last)
        .map(|k| round_to(k as f64 * step, places))
        .collect()
}

/// Maps `value` from `domain` to `range`, both as (start, end).
pub fn scale(value: f64, domain: (f64, f64), range: (f64, f64)) -> f64 {
    if domain.1 == domain.0 {
        return range.0;
    }
    range.0 + (value - domain.0) / (domain.1 - domain.0) * (range.1 - range.0)
}

/// Groups the integer digits and sets the decimal sign of a plain number:
/// 12,345.6 in English, 12 345,6 in Spanish, which groups from five digits.
fn localize(text: &str, language: Language) -> String {
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text),
    };
    let (int, frac) = rest.split_once('.').unwrap_or((rest, ""));
    let (separator, point, from) = match language {
        Language::En => (',', '.', 4),
        Language::Es => (' ', ',', 5),
    };
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if int.len() >= from && i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(separator);
        }
        grouped.push(c);
    }
    if frac.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}{point}{frac}")
    }
}

/// A tick label in the interface language. `step` sets the decimals, and an
/// axis that reaches 10,000 uses compact values such as 25K.
pub fn tick_label(value: f64, step: f64, top: f64, language: Language) -> String {
    let top = top.abs();
    let (unit, suffix) = match language {
        Language::En if top >= 1e9 => (1e9, "B"),
        Language::En if top >= 1e6 => (1e6, "M"),
        Language::En if top >= 1e4 => (1e3, "K"),
        Language::Es if top >= 1e9 => (1e9, " mil M"),
        Language::Es if top >= 1e6 => (1e6, " M"),
        Language::Es if top >= 1e4 => (1e3, " mil"),
        _ => (1., ""),
    };
    let places = decimals(step / unit);
    let mut text = format!("{:.*}", places, round_to(value / unit, places));
    if text
        .trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.')
    {
        text = text.trim_start_matches('-').to_owned();
    }
    format!("{}{suffix}", localize(&text, language))
}

/// An exact decimal as the interface language writes it, digits unchanged.
pub fn exact_label(text: &str, language: Language) -> String {
    let text = text.trim();
    if text.contains(['e', 'E']) || Decimal::parse(text).is_none() {
        return text.to_owned();
    }
    localize(text.trim_start_matches('+'), language)
}

const MONTHS: [[&str; 12]; 2] = [
    [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ],
    [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
    ],
];

/// A date tick: days since 1970 as `Nov 4` or `4 nov`, or with the year
/// when ticks are a month or more apart.
pub fn date_label(day: f64, months: bool, language: Language) -> String {
    let (year, month, day) = civil_from_days(day.floor() as i64);
    let name = MONTHS[usize::from(language == Language::Es)][(month - 1) as usize];
    match (language, months) {
        (_, true) => format!("{name} {year}"),
        (Language::En, false) => format!("{name} {day}"),
        (Language::Es, false) => format!("{day} {name}"),
    }
}

/// Ticks for a date axis: whole days, weeks or first days of months.
/// Returns the days and whether they are months apart.
pub fn date_ticks(min: f64, max: f64, count: usize) -> (Vec<f64>, bool) {
    if !min.is_finite() || !max.is_finite() || max < min {
        return (Vec::new(), false);
    }
    let wanted = (max - min) / (count.max(2) - 1) as f64;
    if let Some(step) = [1., 2., 7., 14.].into_iter().find(|&s| s >= wanted) {
        let first = min.ceil();
        let days = (0..)
            .map(|k| first + k as f64 * step)
            .take_while(|&d| d <= max)
            .take(400)
            .collect();
        return (days, false);
    }
    let step = [1, 2, 3, 6, 12, 24, 60, 120]
        .into_iter()
        .find(|&s| s as f64 >= wanted / 30.44)
        .unwrap_or(120);
    let (year, month, day) = civil_from_days(min.ceil() as i64);
    // Months counted from year 0, starting at the first whole month in range.
    let mut index = year * 12 + month - 1 + i64::from(day > 1);
    index += (step - index.rem_euclid(step)) % step;
    let mut days = Vec::new();
    loop {
        let date = days_from_civil(index.div_euclid(12), index.rem_euclid(12) + 1, 1) as f64;
        if date > max || days.len() >= 400 {
            break;
        }
        if date >= min {
            days.push(date);
        }
        index += step;
    }
    (days, true)
}

/// The bars of one category: their left edges and their common width, inside a
/// band of `band` pixels. Bars are at most 24 pixels thick with 2-pixel gaps.
pub fn bars(start: f64, band: f64, count: usize) -> (Vec<f64>, f64) {
    let n = count.max(1) as f64;
    let width = ((band * 0.8 - 2. * (n - 1.)) / n).clamp(1., 24.);
    let total = width * n + 2. * (n - 1.);
    let left = start + (band - total) / 2.;
    (
        (0..count.max(1))
            .map(|i| left + i as f64 * (width + 2.))
            .collect(),
        width,
    )
}

/// Every `n`th category label fits when labels of `label` pixels need a gap.
pub fn label_step(count: usize, available: f64, label: f64) -> usize {
    if count == 0 || available <= 0. {
        return 1;
    }
    let band = available / count as f64;
    ((label + 8.) / band).ceil().max(1.) as usize
}

/// Each slice as start and end angles in radians, clockwise from twelve o'clock.
pub fn slices(values: &[f64]) -> Vec<(f64, f64)> {
    let total: f64 = values.iter().filter(|v| **v > 0.).sum();
    if total <= 0. {
        return Vec::new();
    }
    let mut start = 0.;
    values
        .iter()
        .map(|v| {
            let end = start + v.max(0.) / total * std::f64::consts::TAU;
            let slice = (start, end);
            start = end;
            slice
        })
        .collect()
}

/// The horizontal spans of a pie row `dy` pixels below the center, as
/// (left, right, slice) relative to the center.
pub fn pie_spans(dy: f64, radius: f64, slices: &[(f64, f64)]) -> Vec<(f64, f64, usize)> {
    if dy.abs() >= radius || slices.is_empty() {
        return Vec::new();
    }
    let half = (radius * radius - dy * dy).sqrt();
    let mut xs = vec![-half, half];
    for &(angle, _) in slices {
        // The boundary ray points along (sin, -cos) from the center.
        let down = -angle.cos();
        if down.abs() > 1e-12 {
            let t = dy / down;
            let x = t * angle.sin();
            if t >= 0. && x > -half && x < half {
                xs.push(x);
            }
        }
    }
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let mut spans: Vec<(f64, f64, usize)> = Vec::new();
    for pair in xs.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let mid = (a + b) / 2.;
        let angle = mid.atan2(-dy).rem_euclid(std::f64::consts::TAU);
        let slice = slices
            .iter()
            .position(|&(s, e)| angle >= s && angle < e)
            .unwrap_or(slices.len() - 1);
        match spans.last_mut() {
            Some(last) if last.2 == slice => last.1 = b,
            _ => spans.push((a, b, slice)),
        }
    }
    spans
}

/// A line of `thickness` pixels from `a` to `b` as rectangles (x, y, w, h)
/// about two pixels long each, since the renderer only fills rectangles.
pub fn segment(a: (f64, f64), b: (f64, f64), thickness: f64) -> Vec<(f64, f64, f64, f64)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let pieces = (dx.abs().max(dy.abs()) / 1.5).ceil().max(1.) as usize;
    let half = thickness / 2.;
    (0..pieces)
        .map(|i| {
            let (t0, t1) = (i as f64 / pieces as f64, (i + 1) as f64 / pieces as f64);
            let (x0, y0) = (a.0 + dx * t0, a.1 + dy * t0);
            let (x1, y1) = (a.0 + dx * t1, a.1 + dy * t1);
            (
                x0.min(x1) - half,
                y0.min(y1) - half,
                (x1 - x0).abs() + thickness,
                (y1 - y0).abs() + thickness,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(columns: &[&str], rows: &[&[Option<&str>]], kinds: &[&str]) -> Grid {
        Grid {
            columns: columns.iter().map(|c| c.to_string()).collect(),
            rows: rows
                .iter()
                .map(|r| r.iter().map(|v| v.map(str::to_owned)).collect())
                .collect(),
            kinds: kinds.iter().map(|k| k.to_string()).collect(),
            truncated: false,
        }
    }

    fn sales() -> Grid {
        grid(
            &["City", "Total", "Note"],
            &[
                &[Some("Monterrey"), Some("10.10"), Some("a")],
                &[Some("Lima"), Some("0.2"), None],
                &[Some("Monterrey"), Some("1E+2"), Some("b")],
                &[Some("Puebla"), None, Some("c")],
                &[None, Some("5"), Some("d")],
                &[Some("Lima"), Some("n/a"), Some("e")],
                &[Some("Puebla"), Some("-0.05"), Some("f")],
            ],
            &["sns", "sns", "sns", "sss", "sns", "sss", "sns"],
        )
    }

    fn texts(series: &Series) -> Vec<Option<&str>> {
        series
            .values
            .iter()
            .map(|v| v.as_ref().map(|v| v.text.as_str()))
            .collect()
    }

    fn all(grid: &Grid) -> Vec<usize> {
        (0..grid.rows.len()).collect()
    }

    #[test]
    fn sums_are_exact_decimals_and_skipped_cells_are_counted() {
        let g = sales();
        let spec = Spec {
            kind: Kind::Bar,
            x: 0,
            ys: vec![1],
            aggregate: Aggregate::Sum,
        };
        let data = extract(&g, &all(&g), &spec, "Other");
        assert_eq!(data.axis, Axis::Category);
        assert_eq!(data.labels, ["Monterrey", "Lima", "Puebla"]);
        // 10.10 + 1E+2 stays exact: no binary floating point in the text.
        assert_eq!(
            texts(&data.series[0]),
            [Some("110.10"), Some("0.2"), Some("-0.05")]
        );
        assert_eq!(data.series[0].name, "Total");
        assert!((data.series[0].values[0].as_ref().unwrap().number - 110.1).abs() < 1e-9);
        // Puebla's NULL and Lima's text are skipped. The row without a city is left out.
        assert_eq!((data.rows, data.skipped, data.missing_x), (6, 2, 1));
    }

    #[test]
    fn every_aggregate_uses_the_exact_summary() {
        let g = sales();
        let pick = |aggregate| {
            let spec = Spec {
                kind: Kind::Bar,
                x: 0,
                ys: vec![1],
                aggregate,
            };
            let data = extract(&g, &all(&g), &spec, "Other");
            texts(&data.series[0])
                .into_iter()
                .map(|v| v.map(str::to_owned))
                .collect::<Vec<_>>()
        };
        let s = |v: &str| Some(v.to_owned());
        assert_eq!(pick(Aggregate::Avg), [s("55.05"), s("0.2"), s("-0.05")]);
        assert_eq!(pick(Aggregate::Count), [s("2"), s("1"), s("1")]);
        assert_eq!(pick(Aggregate::Min), [s("10.10"), s("0.2"), s("-0.05")]);
        assert_eq!(pick(Aggregate::Max), [s("1E+2"), s("0.2"), s("-0.05")]);
        // Without aggregation every row with an X is a point, in the view's order.
        let none = pick(Aggregate::None);
        assert_eq!(
            none,
            [s("10.10"), s("0.2"), s("1E+2"), None, None, s("-0.05")]
        );
    }

    #[test]
    fn aggregates_that_overflow_are_left_out_and_counted() {
        let big = "99999999999999999999999999999999999999";
        let g = grid(
            &["k", "v"],
            &[
                &[Some("a"), Some(big)],
                &[Some("a"), Some(big)],
                &[Some("b"), Some("1")],
            ],
            &["sn", "sn", "sn"],
        );
        let spec = Spec {
            kind: Kind::Bar,
            x: 0,
            ys: vec![1],
            aggregate: Aggregate::Sum,
        };
        let data = extract(&g, &all(&g), &spec, "Other");
        assert_eq!(texts(&data.series[0]), [None, Some("1")]);
        assert_eq!(data.overflow, 1);
    }

    #[test]
    fn the_chart_follows_the_view_order_and_filter() {
        let g = sales();
        let spec = Spec {
            kind: Kind::Bar,
            x: 0,
            ys: vec![1],
            aggregate: Aggregate::Sum,
        };
        // The view shows rows 6, 2 and 1, in that order: Puebla first.
        let data = extract(&g, &[6, 2, 1], &spec, "Other");
        assert_eq!(data.labels, ["Puebla", "Monterrey", "Lima"]);
        // The exact sum of 1E+2 alone is written out.
        assert_eq!(
            texts(&data.series[0]),
            [Some("-0.05"), Some("100"), Some("0.2")]
        );
        assert_eq!(data.rows, 3);
    }

    #[test]
    fn numbers_and_dates_place_points_by_value_on_lines() {
        let g = grid(
            &["Day", "Revenue"],
            &[
                &[Some("2026-12-03"), Some("3")],
                &[Some("2026-12-01 00:00:00.0000000"), Some("1")],
                &[Some("2026-12-02T12:00:00"), Some("2")],
            ],
            &["sn", "sn", "sn"],
        );
        let rows = all(&g);
        assert_eq!(x_axis(&g, &rows, 0), Axis::Date);
        let line = Spec {
            kind: Kind::Line,
            x: 0,
            ys: vec![1],
            aggregate: Aggregate::None,
        };
        let data = extract(&g, &rows, &line, "Other");
        assert_eq!(data.axis, Axis::Date);
        // A line connects points from left to right.
        assert_eq!(texts(&data.series[0]), [Some("1"), Some("2"), Some("3")]);
        assert!(data.positions.windows(2).all(|p| p[0] < p[1]));
        assert_eq!(data.positions[1] - data.positions[0], 1.5);
        // Bars keep the view's order: dates are categories there.
        let bars = extract(
            &g,
            &rows,
            &Spec {
                kind: Kind::Bar,
                ..line
            },
            "Other",
        );
        assert_eq!(bars.axis, Axis::Category);
        assert_eq!(texts(&bars.series[0]), [Some("3"), Some("1"), Some("2")]);
        assert_eq!(bars.positions, [0., 1., 2.]);
        let numbers = grid(
            &["n", "v"],
            &[&[Some("10"), Some("1")], &[Some("2.5"), Some("2")]],
            &["nn", "nn"],
        );
        assert_eq!(x_axis(&numbers, &[0, 1], 0), Axis::Number);
        let mixed = grid(&["n"], &[&[Some("1")], &[Some("x")]], &["n", "s"]);
        assert_eq!(x_axis(&mixed, &[0, 1], 0), Axis::Category);
    }

    #[test]
    fn dates_count_days_from_1970() {
        assert_eq!(date_value("1970-01-01"), Some(0.));
        assert_eq!(date_value("2000-03-01"), Some(11017.));
        assert_eq!(date_value("2026-12-18 06:00:00"), Some(20805.25));
        for bad in [
            "2026-13-01",
            "2026-02-30",
            "26-01-01",
            "2026/01/01",
            "x",
            "2026-01-01 25:00",
        ] {
            assert_eq!(date_value(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_pie_keeps_eight_slices_and_folds_the_smallest_into_other() {
        let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
        let values = ["5", "9", "1", "8", "7", "6", "0.5", "4", "3", "-2"];
        let rows: Vec<Vec<Option<&str>>> = names
            .iter()
            .zip(values)
            .map(|(n, v)| vec![Some(*n), Some(v)])
            .collect();
        let refs: Vec<&[Option<&str>]> = rows.iter().map(Vec::as_slice).collect();
        let g = grid(&["k", "v"], &refs, &["sn"; 10]);
        let spec = Spec {
            kind: Kind::Pie,
            x: 0,
            ys: vec![1],
            aggregate: Aggregate::None,
        };
        let data = extract(&g, &all(&g), &spec, "Other");
        // -2 cannot be a slice. Of the nine left, the seven largest stay in view order.
        assert_eq!(data.nonpositive, 1);
        assert_eq!(data.labels, ["a", "b", "d", "e", "f", "h", "i", "Other"]);
        assert_eq!(data.folded, 2);
        assert_eq!(texts(&data.series[0]).last(), Some(&Some("1.5")));
        assert_eq!(data.labels.len(), PIE_SLICES);
        // Eight slices or fewer stay as they are.
        let few = extract(&g, &[0, 1, 2], &spec, "Other");
        assert_eq!((few.labels.len(), few.folded), (3, 0));
    }

    #[test]
    fn series_are_capped_and_only_numeric_columns_qualify() {
        let g = sales();
        assert_eq!(numeric_columns(&g), [1]);
        assert_eq!(Kind::Bar.max_series(), MAX_SERIES);
        assert_eq!(Kind::Scatter.max_series(), MAX_SCATTER_SERIES);
        assert_eq!(Kind::Pie.max_series(), 1);
        let spec = default_spec(&g).unwrap();
        assert_eq!((spec.x, spec.ys.clone()), (0, vec![1]));
        // City repeats, so the first chart sums it.
        assert_eq!((spec.kind, spec.aggregate), (Kind::Bar, Aggregate::Sum));
        let text = grid(&["a"], &[&[Some("x")]], &["s"]);
        assert_eq!(default_spec(&text), None);
        let days = grid(
            &["Day", "n"],
            &[
                &[Some("2026-01-01"), Some("1")],
                &[Some("2026-01-02"), Some("2")],
            ],
            &["sn", "sn"],
        );
        let first = default_spec(&days).unwrap();
        assert_eq!((first.kind, first.aggregate), (Kind::Line, Aggregate::None));
        // Pie draws one series: extra Y columns are ignored.
        let wide = grid(
            &["k", "a", "b"],
            &[&[Some("x"), Some("1"), Some("2")]],
            &["snn"],
        );
        let pie = Spec {
            kind: Kind::Pie,
            x: 0,
            ys: vec![1, 2],
            aggregate: Aggregate::None,
        };
        assert_eq!(extract(&wide, &[0], &pie, "Other").series.len(), 1);
    }

    #[test]
    fn copy_chart_data_is_a_table_of_exact_values() {
        let g = sales();
        let spec = Spec {
            kind: Kind::Bar,
            x: 0,
            ys: vec![1],
            aggregate: Aggregate::Sum,
        };
        let data = extract(&g, &all(&g), &spec, "Other");
        let table = table(&data, "City");
        assert_eq!(table.columns, ["City", "Total"]);
        assert_eq!(
            table.rows[0],
            [Some("Monterrey".to_owned()), Some("110.10".to_owned())]
        );
        assert_eq!(table.kinds[0], "sn");
        assert_eq!(table.rows.len(), 3);
    }

    #[test]
    fn ticks_are_round_and_cover_the_range() {
        assert_eq!(ticks(0., 97., 5), [0., 20., 40., 60., 80., 100.]);
        assert_eq!(ticks(-3.2, 7.8, 6), [-4., -2., 0., 2., 4., 6., 8.]);
        assert_eq!(ticks(0., 0.07, 4), [0., 0.02, 0.04, 0.06, 0.08]);
        assert_eq!(
            ticks(1200., 98500., 5),
            [0., 20000., 40000., 60000., 80000., 100000.]
        );
        // A single value still gets an axis around it.
        let one = ticks(5., 5., 5);
        assert!(one.len() >= 2 && one[0] <= 5. && *one.last().unwrap() >= 5.);
        let zero = ticks(0., 0., 5);
        assert_eq!((zero[0], *zero.last().unwrap()), (0., 1.));
        assert!(ticks(f64::NAN, 1., 5).is_empty());
    }

    #[test]
    fn labels_follow_the_interface_language() {
        let (en, es) = (Language::En, Language::Es);
        assert_eq!(tick_label(1500., 500., 2000., en), "1,500");
        assert_eq!(tick_label(1500., 500., 2000., es), "1500");
        assert_eq!(tick_label(0.25, 0.05, 1., en), "0.25");
        assert_eq!(tick_label(0.25, 0.05, 1., es), "0,25");
        assert_eq!(tick_label(25000., 5000., 30000., en), "25K");
        assert_eq!(tick_label(22500., 2500., 30000., en), "22.5K");
        assert_eq!(tick_label(25000., 5000., 30000., es), "25 mil");
        assert_eq!(tick_label(1500000., 500000., 2e6, es), "1,5 M");
        assert_eq!(tick_label(-4., 2., 8., en), "-4");
        assert_eq!(exact_label("1234567.8900", en), "1,234,567.8900");
        assert_eq!(exact_label("1234567.8900", es), "1 234 567,8900");
        assert_eq!(exact_label("-1234", es), "-1234");
        assert_eq!(exact_label("1E+2", en), "1E+2");
        let day = date_value("2026-11-04").unwrap();
        assert_eq!(date_label(day, false, en), "Nov 4");
        assert_eq!(date_label(day, false, es), "4 nov");
        assert_eq!(date_label(day, true, en), "Nov 2026");
        assert_eq!(date_label(day, true, es), "nov 2026");
    }

    #[test]
    fn date_ticks_use_days_weeks_or_months() {
        let start = date_value("2026-10-20").unwrap();
        let (days, months) = date_ticks(start, start + 6., 7);
        assert!(!months && days.len() == 7 && days[0] == start);
        let (weeks, months) = date_ticks(start, start + 59., 6);
        assert!(!months);
        assert!(weeks.windows(2).all(|w| w[1] - w[0] == 14.));
        let (firsts, months) = date_ticks(start, start + 400., 6);
        assert!(months);
        for day in firsts {
            assert!(
                date_label(day, false, Language::En).ends_with(" 1"),
                "{day}"
            );
        }
    }

    #[test]
    fn layout_math_places_bars_scales_and_labels() {
        assert_eq!(scale(5., (0., 10.), (100., 0.)), 50.);
        assert_eq!(scale(0., (0., 0.), (0., 10.)), 0.);
        // One series: a single bar no thicker than 24 pixels, centered in its band.
        let (lefts, width) = bars(0., 100., 1);
        assert_eq!((lefts, width), (vec![38.], 24.));
        // Three series share a narrow band with 2-pixel gaps.
        let (lefts, width) = bars(10., 30., 3);
        assert!(width < 24. && width > 0.);
        assert!((lefts[1] - lefts[0] - width - 2.).abs() < 1e-9);
        assert!(lefts[0] >= 10. && lefts[2] + width <= 40.);
        assert_eq!(label_step(10, 1000., 60.), 1);
        assert_eq!(label_step(60, 600., 60.), 7);
        assert_eq!(label_step(0, 600., 60.), 1);
    }

    #[test]
    fn pie_rows_split_into_the_slices_they_cross() {
        let parts = slices(&[1., 1., 2.]);
        let quarter = std::f64::consts::FRAC_PI_2;
        assert_eq!(parts.len(), 3);
        assert!((parts[0].1 - quarter).abs() < 1e-9 && (parts[2].1 - 4. * quarter).abs() < 1e-9);
        // Above the center the first quarter is on the right, the second quarter is below.
        let top = pie_spans(-50., 100., &parts);
        let right: Vec<_> = top.iter().filter(|s| s.0 >= 0.).map(|s| s.2).collect();
        let left: Vec<_> = top.iter().filter(|s| s.1 <= 0.).map(|s| s.2).collect();
        assert_eq!((right, left), (vec![0], vec![2]));
        let below = pie_spans(50., 100., &parts);
        assert!(below.iter().any(|s| s.2 == 1 && s.0 >= 0.));
        // Spans cover the chord exactly, without gaps.
        let width: f64 = top.iter().map(|s| s.1 - s.0).sum();
        assert!((width - 2. * (100f64.powi(2) - 50f64.powi(2)).sqrt()).abs() < 1e-6);
        assert!(pie_spans(120., 100., &parts).is_empty());
    }

    #[test]
    fn segments_become_short_rectangles_along_the_line() {
        let flat = segment((0., 10.), (20., 10.), 2.);
        assert!(!flat.is_empty());
        assert!(flat.iter().all(|r| r.1 == 9. && r.3 == 2.));
        let covered: f64 = flat.iter().map(|r| r.2).sum();
        assert!(covered >= 20.);
        let steep = segment((0., 0.), (2., 40.), 2.);
        assert!(steep.len() >= 10);
        assert!(
            steep.first().unwrap().1 <= 0.
                && steep.last().unwrap().1 + steep.last().unwrap().3 >= 40.
        );
    }
}
