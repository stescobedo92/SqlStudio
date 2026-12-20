//! The Chart tab: a quick chart of the loaded rows, as the Results view shows
//! them. Marks follow the dataviz guidance within the app palette: bars at
//! most 24 pixels thick with a rounded data end, 2-pixel lines, 8-pixel
//! markers with a surface ring, recessive gridlines, a legend for two or more
//! series and a readout of every series on hover or click. Nothing here runs
//! SQL: the chart only reads rows the grid already holds.
use super::*;
use sql_studio::chart::{self, Aggregate, Axis, Data, Kind, Spec};

pub(super) fn kind_label(kind: Kind, t: Translate) -> &'static str {
    match kind {
        Kind::Bar => t("Bar", "Barras"),
        Kind::HorizontalBar => t("Horizontal bar", "Barras horizontales"),
        Kind::Line => t("Line", "Líneas"),
        Kind::Area => t("Area", "Área"),
        Kind::Pie => t("Pie", "Circular"),
        Kind::Scatter => t("Scatter", "Dispersión"),
    }
}

pub(super) fn aggregate_label(aggregate: Aggregate, t: Translate) -> &'static str {
    match aggregate {
        Aggregate::None => t("No aggregation", "Sin agregación"),
        Aggregate::Sum => t("Sum", "Suma"),
        Aggregate::Avg => t("Average", "Promedio"),
        Aggregate::Count => t("Count", "Recuento"),
        Aggregate::Min => t("Minimum", "Mínimo"),
        Aggregate::Max => t("Maximum", "Máximo"),
    }
}

/// What a series plots, such as `Sum of Revenue`.
fn series_title(name: &str, aggregate: Aggregate, t: Translate) -> String {
    let of = match aggregate {
        Aggregate::None => return name.to_owned(),
        Aggregate::Sum => t("Sum of", "Suma de"),
        Aggregate::Avg => t("Average of", "Promedio de"),
        Aggregate::Count => t("Count of", "Recuento de"),
        Aggregate::Min => t("Minimum of", "Mínimo de"),
        Aggregate::Max => t("Maximum of", "Máximo de"),
    };
    format!("{of} {name}")
}

/// The items of the four chart menus.
pub(super) fn menu_items(s: &Studio, menu: Menu) -> Vec<(String, &'static str, Cmd)> {
    let t = s.t();
    let doc = s.doc();
    let (Some(grid), Some(spec)) = (doc.grid(), doc.chart_spec()) else {
        return Vec::new();
    };
    let mark = |on: bool| if on { "✓" } else { "" };
    match menu {
        Menu::ChartKind => Kind::ALL
            .into_iter()
            .map(|k| {
                (
                    kind_label(k, t).into(),
                    mark(spec.kind == k),
                    Cmd::ChartKind(k),
                )
            })
            .collect(),
        Menu::ChartX => grid
            .columns
            .iter()
            .enumerate()
            .map(|(i, name)| (name.clone(), mark(spec.x == i), Cmd::ChartX(i)))
            .collect(),
        Menu::ChartY => {
            let max = spec.kind.max_series();
            let full = max > 1 && spec.ys.len() >= max;
            chart::numeric_columns(grid)
                .into_iter()
                .map(|i| {
                    let on = spec.ys.contains(&i);
                    let cmd = if !on && full {
                        Cmd::Nothing
                    } else {
                        Cmd::ChartY(i)
                    };
                    (grid.columns[i].clone(), mark(on), cmd)
                })
                .collect()
        }
        Menu::ChartAggregate => Aggregate::ALL
            .into_iter()
            .map(|a| {
                (
                    aggregate_label(a, t).into(),
                    mark(spec.aggregate == a),
                    Cmd::ChartAggregate(a),
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The inside of a chart: where its marks go.
#[derive(Clone, Copy)]
struct Plot {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// The value axis of a chart: its ticks, labels and domain.
struct Values {
    ticks: Vec<f64>,
    labels: Vec<String>,
    domain: (f64, f64),
}

impl Values {
    fn new(data: &Data, zero: bool, count: usize, language: Language) -> Option<Self> {
        let numbers = data
            .series
            .iter()
            .flat_map(|s| s.values.iter().flatten())
            .map(|v| v.number)
            .filter(|n| n.is_finite());
        let (mut lo, mut hi) = numbers.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), n| {
            (lo.min(n), hi.max(n))
        });
        if lo > hi {
            return None;
        }
        if zero {
            (lo, hi) = (lo.min(0.), hi.max(0.));
        }
        let ticks = chart::ticks(lo, hi, count);
        let (first, last) = (*ticks.first()?, *ticks.last()?);
        let step = ticks.get(1).map_or(1., |second| second - first);
        let top = first.abs().max(last.abs());
        let labels = ticks
            .iter()
            .map(|&v| chart::tick_label(v, step, top, language))
            .collect();
        Some(Self {
            ticks,
            labels,
            domain: (first, last),
        })
    }
}

fn series_tone(i: usize) -> Tone {
    SERIES[i.min(SERIES.len() - 1)]
}

impl Canvas<'_> {
    fn fill(&mut self, a: Area, color: ColorU) {
        self.part(a, Rect::new().with_background_color(color).finish());
    }

    /// The four choices above the chart, as (area, menu, label).
    fn chart_controls(&self, s: &Studio) -> Vec<(Area, Menu, String)> {
        let m = self.m;
        let t = s.t();
        let doc = s.doc();
        let (Some(grid), Some(spec)) = (doc.grid(), doc.chart_spec()) else {
            return Vec::new();
        };
        let ys: Vec<&str> = spec.ys.iter().map(|&i| grid.columns[i].as_str()).collect();
        let items = [
            (Menu::ChartKind, kind_label(spec.kind, t).to_owned()),
            (Menu::ChartX, format!("X: {}", grid.columns[spec.x])),
            (Menu::ChartY, format!("Y: {}", ys.join(", "))),
            (
                Menu::ChartAggregate,
                aggregate_label(spec.aggregate, t).to_owned(),
            ),
        ];
        let mut x = m.x + 8.;
        let y = m.split + 36. + 3.;
        items
            .into_iter()
            .map(|(menu, label)| {
                let w = (self.text_width(&label, 13.) + 42.).clamp(76., 230.);
                let area = r(x, y, w, 28.);
                x += w + 6.;
                (area, menu, label)
            })
            .collect()
    }

    /// Where a chart menu opens: under its button.
    pub(super) fn chart_menu_at(&self, s: &Studio, menu: Menu) -> (f32, f32) {
        self.chart_controls(s)
            .into_iter()
            .find(|(_, item, _)| *item == menu)
            .map_or((self.m.x + 8., self.m.split + 72.), |(a, _, _)| {
                (a.x, a.y + a.h + 4.)
            })
    }

    /// The Chart output tab. `tabs_end` is where the tab titles end.
    pub(super) fn chart(&mut self, s: &Studio, tabs_end: f32) {
        let m = self.m;
        let t = s.t();
        let doc = s.doc();
        let (x, y) = (m.x, m.split);
        let copy = t("Copy chart data", "Copiar datos del gráfico");
        let wide = self.text_width(copy, 14.) + 44.;
        let w = if m.w - tabs_end > wide + 24. {
            wide
        } else {
            32.
        };
        self.tool(
            r(m.w - w - 6., y + 4., w, 28.),
            "copy.svg",
            if w > 32. { copy } else { "" },
            Cmd::CopyGrid,
            DIM,
        );
        let bar = y + 36.;
        self.rect(r(x, bar + VIEW_BAR - 1., m.w - x, 1.), EDGE);
        let (Some(grid), Some(spec)) = (doc.grid(), doc.chart_spec()) else {
            self.label(
                x + 20.,
                bar + 12.,
                m.w - x - 40.,
                t(
                    "This result has no numeric column to chart.",
                    "Este resultado no tiene columnas numéricas para graficar.",
                ),
                DIM,
            );
            return;
        };
        let data = chart::extract(grid, &doc.view_rows(), &spec, t("Other", "Otros"));
        let mut end = x + 8.;
        for (area, menu, label) in self.chart_controls(s) {
            let open = s.menu == Some(menu);
            let cmd = Cmd::OpenMenu(menu);
            self.round(area, if open { BLUE } else { INPUT_BORDER }, 5.);
            self.round(
                r(area.x + 1., area.y + 1., area.w - 2., area.h - 2.),
                if self.hot(cmd) || open { PALE } else { SURFACE },
                4.,
            );
            self.text(
                r(area.x + 10., area.y + 5., area.w - 34., 19.),
                label,
                INK,
                13.,
                false,
            );
            self.icon(
                area.x + area.w - 23.,
                area.y + 6.,
                "chevron-down.svg",
                DIM,
                16.,
            );
            self.hit(area, cmd);
            end = area.x + area.w;
        }
        let note = t(
            "Follows the Results sort and filter · loaded rows only, never queried again",
            "Sigue el orden y el filtro de Resultados · solo filas cargadas, sin volver a consultar",
        );
        if m.w - end - 24. > 120. {
            self.text(
                r(end + 14., bar + 9., m.w - end - 24., 19.),
                note,
                DIM,
                12.5,
                false,
            );
        }
        let mut top = bar + VIEW_BAR + 6.;
        top = self.chart_notes(s, &data, grid.truncated, top);
        if data.series.len() > 1 && spec.kind != Kind::Pie {
            top = self.legend(&data, spec.kind, x + 16., top, m.w - x - 32.);
        }
        let area = r(x + 12., top, m.w - x - 24., m.end - top - 8.);
        let empty = data
            .series
            .iter()
            .all(|s| s.values.iter().all(Option::is_none));
        if empty || area.h < 60. || area.w < 120. {
            self.label(
                x + 20.,
                top + 6.,
                m.w - x - 40.,
                if empty {
                    t(
                        "No numbers to chart in the rows the view shows.",
                        "No hay números que graficar en las filas que muestra la vista.",
                    )
                } else {
                    t(
                        "Make the results pane larger to see the chart.",
                        "Agranda el panel de resultados para ver el gráfico.",
                    )
                },
                DIM,
            );
            return;
        }
        let focus = match s.hover {
            Cmd::ChartPoint(i) => Some(i),
            _ => doc.chart.selected,
        }
        .filter(|&i| i < data.labels.len());
        let language = s.preferences.language;
        let anchor = match spec.kind {
            Kind::Bar => self.columns(s, &data, &spec, area, focus, language),
            Kind::HorizontalBar => self.rows(s, &data, &spec, area, focus, language),
            Kind::Pie => self.pie(s, &data, area, focus, language),
            Kind::Line | Kind::Area | Kind::Scatter => {
                self.points(s, &data, &spec, area, focus, language)
            }
        };
        if let (Some(i), Some((ax, ay))) = (focus, anchor) {
            self.readout(s, &data, &spec, i, (ax, ay), area);
        }
    }

    /// Rows skipped, rows left out and the pie's limit, above the chart.
    fn chart_notes(&mut self, s: &Studio, data: &Data, truncated: bool, top: f32) -> f32 {
        let t = s.t();
        let m = self.m;
        let count = |n: usize, one: &str, many: &str| {
            if n == 1 {
                format!("1 {one}")
            } else {
                format!("{n} {many}")
            }
        };
        let mut notes = vec![count(
            data.rows,
            t("row charted", "fila graficada"),
            t("rows charted", "filas graficadas"),
        )];
        if data.skipped > 0 {
            notes.push(count(
                data.skipped,
                t(
                    "value skipped: NULL or not a number",
                    "valor omitido: NULL o no numérico",
                ),
                t(
                    "values skipped: NULL or not a number",
                    "valores omitidos: NULL o no numéricos",
                ),
            ));
        }
        if data.missing_x > 0 {
            notes.push(count(
                data.missing_x,
                t("row without X left out", "fila sin X omitida"),
                t("rows without X left out", "filas sin X omitidas"),
            ));
        }
        if data.overflow > 0 {
            notes.push(count(
                data.overflow,
                t(
                    "total too large to add exactly",
                    "total demasiado grande para sumarlo con exactitud",
                ),
                t(
                    "totals too large to add exactly",
                    "totales demasiado grandes para sumarlos con exactitud",
                ),
            ));
        }
        if data.nonpositive > 0 {
            notes.push(count(
                data.nonpositive,
                t(
                    "value of zero or less left out of the pie",
                    "valor de cero o menos fuera del gráfico circular",
                ),
                t(
                    "values of zero or less left out of the pie",
                    "valores de cero o menos fuera del gráfico circular",
                ),
            ));
        }
        if truncated {
            notes.push(
                t(
                    "only the first 1,000 rows were loaded",
                    "solo se cargaron las primeras 1000 filas",
                )
                .into(),
            );
        }
        let (x, w) = (m.x + 16., m.w - m.x - 32.);
        self.text(r(x, top, w, 18.), notes.join("  ·  "), DIM, 12.5, false);
        let mut top = top + 20.;
        if data.folded > 0 {
            self.icon(x, top + 1., "triangle-alert.svg", GOLD, 15.);
            let warning = format!(
                "{} {} {}",
                t(
                    "A pie reads poorly beyond 8 slices:",
                    "Un gráfico circular se lee mal con más de 8 porciones:",
                ),
                data.folded,
                t(
                    "smallest are grouped as Other. A bar chart shows them all.",
                    "más pequeñas se agrupan en Otros. Las barras las muestran todas.",
                ),
            );
            self.text(r(x + 22., top, w - 22., 18.), warning, INK, 12.5, false);
            top += 20.;
        }
        top
    }

    /// One row of series names, each beside a key that mirrors its mark.
    fn legend(&mut self, data: &Data, kind: Kind, x: f32, y: f32, w: f32) -> f32 {
        let mut lx = x;
        for (i, series) in data.series.iter().enumerate() {
            let label_w = self.text_width(&series.name, 12.5).min(200.);
            if lx + label_w + 26. > x + w {
                break;
            }
            let tone = series_tone(i);
            if matches!(kind, Kind::Line) {
                self.round(r(lx, y + 8., 14., 2.5), tone, 1.);
            } else if kind == Kind::Scatter {
                self.round(r(lx + 3., y + 5., 8., 8.), tone, 4.);
            } else {
                self.round(r(lx + 2., y + 4., 10., 10.), tone, 2.);
            }
            self.text(
                r(lx + 20., y, label_w + 4., 18.),
                &series.name,
                INK,
                12.5,
                false,
            );
            lx += label_w + 38.;
        }
        y + 22.
    }

    /// Horizontal gridlines with their labels on the left. Returns the plot.
    fn value_grid(&mut self, values: &Values, area: Area, title: &str, below: f32) -> Plot {
        let gutter = values
            .labels
            .iter()
            .map(|l| self.text_width(l, 12.))
            .fold(0., f32::max)
            + 14.;
        // The title sits above the top tick label, clear of it.
        let plot = Plot {
            x: area.x + gutter,
            y: area.y + 30.,
            w: (area.w - gutter - 10.).max(10.),
            h: (area.h - 30. - below).max(10.),
        };
        if !title.is_empty() {
            self.text(r(area.x, area.y, area.w * 0.6, 18.), title, DIM, 12.5, true);
        }
        for (v, label) in values.ticks.iter().zip(&values.labels) {
            let y = chart::scale(
                *v,
                values.domain,
                (f64::from(plot.y + plot.h), f64::from(plot.y)),
            ) as f32;
            self.rect(
                r(plot.x, y.round(), plot.w, 1.),
                if *v == 0. { BASELINE } else { GRIDLINE },
            );
            let lw = self.text_width(label, 12.);
            self.text(
                r(plot.x - 8. - lw, y - 9., lw + 4., 18.),
                label,
                DIM,
                12.,
                false,
            );
        }
        plot
    }

    /// The X column's name, centered under the chart.
    fn x_title(&mut self, s: &Studio, spec: &Spec, plot: Plot, y: f32) {
        let Some(name) = s.doc().grid().and_then(|g| g.columns.get(spec.x)) else {
            return;
        };
        let w = self.text_width(name, 12.5).min(plot.w);
        self.text(
            r(plot.x + (plot.w - w) / 2., y, w + 4., 18.),
            name,
            DIM,
            12.5,
            true,
        );
    }

    /// Category labels under bands, every `step`th one so they never collide.
    fn band_labels(&mut self, labels: &[String], plot: Plot, band: f32, shown: usize) {
        let widest = labels
            .iter()
            .take(shown)
            .map(|l| self.text_width(l, 12.).min(140.))
            .fold(0., f32::max);
        let step = chart::label_step(shown, f64::from(plot.w), f64::from(widest));
        for i in (0..shown).step_by(step) {
            let room = band * step as f32 - 6.;
            let w = self.text_width(&labels[i], 12.).min(room);
            let cx = plot.x + band * (i as f32 + 0.5);
            self.text(
                r(cx - w / 2., plot.y + plot.h + 4., w + 2., 18.),
                &labels[i],
                DIM,
                12.,
                false,
            );
        }
    }

    /// A bar from the baseline, with a rounded data end and a square base.
    fn bar(&mut self, a: Area, tone: Tone, up: bool, horizontal: bool) {
        if a.w < 7. || a.h < 7. {
            self.rect(a, tone);
            return;
        }
        self.round(a, tone, 4.);
        let base = match (horizontal, up) {
            (false, true) => r(a.x, a.y + a.h - 4., a.w, 4.),
            (false, false) => r(a.x, a.y, a.w, 4.),
            (true, true) => r(a.x, a.y, 4., a.h),
            (true, false) => r(a.x + a.w - 4., a.y, 4., a.h),
        };
        self.rect(base, tone);
    }

    /// Vertical bars, grouped by category. Returns where the readout points.
    fn columns(
        &mut self,
        s: &Studio,
        data: &Data,
        spec: &Spec,
        area: Area,
        focus: Option<usize>,
        language: Language,
    ) -> Option<(f32, f32)> {
        let count = ((area.h - 60.) / 42.).clamp(2., 8.) as usize;
        let values = Values::new(data, true, count, language)?;
        let title = if data.series.len() == 1 {
            series_title(&data.series[0].name, spec.aggregate, s.t())
        } else {
            String::new()
        };
        let plot = self.value_grid(&values, area, &title, 42.);
        let total = data.labels.len();
        let shown = total.min((plot.w / 3.) as usize).max(1);
        let band = plot.w / shown as f32;
        let y_of = |v: f64| {
            chart::scale(
                v,
                values.domain,
                (f64::from(plot.y + plot.h), f64::from(plot.y)),
            ) as f32
        };
        let zero = y_of(0.);
        for i in 0..shown {
            let bx = plot.x + band * i as f32;
            let cmd = Cmd::ChartPoint(i);
            if focus == Some(i) {
                self.rect(r(bx, plot.y, band, plot.h), TAB_HOT);
            }
            self.hit(r(bx, plot.y, band, plot.h + 20.), cmd);
            let (lefts, width) = chart::bars(f64::from(bx), f64::from(band), data.series.len());
            for (j, series) in data.series.iter().enumerate() {
                let Some(v) = &series.values[i] else {
                    continue;
                };
                let end = y_of(v.number);
                let (top, h) = (end.min(zero), (end - zero).abs().max(1.));
                self.bar(
                    r(lefts[j] as f32, top, width as f32, h),
                    series_tone(j),
                    v.number >= 0.,
                    false,
                );
            }
        }
        self.rect(r(plot.x, zero.round(), plot.w, 1.), BASELINE);
        self.band_labels(&data.labels, plot, band, shown);
        self.x_title(s, spec, plot, plot.y + plot.h + 22.);
        if shown < total {
            self.more(s.t(), shown, total, plot);
        }
        focus.map(|i| (plot.x + band * (i as f32 + 0.5), plot.y + 8.))
    }

    /// How many categories fit, when not all of them do.
    fn more(&mut self, t: Translate, shown: usize, total: usize, plot: Plot) {
        let text = format!(
            "{} {shown} {} {total}",
            t("First", "Primeras"),
            t("of", "de")
        );
        let w = self.text_width(&text, 12.) + 8.;
        self.text(
            r(plot.x + plot.w - w, plot.y - 20., w, 18.),
            text,
            DIM,
            12.,
            false,
        );
    }

    /// Horizontal bars: categories down the left, values along the bottom.
    fn rows(
        &mut self,
        s: &Studio,
        data: &Data,
        spec: &Spec,
        area: Area,
        focus: Option<usize>,
        language: Language,
    ) -> Option<(f32, f32)> {
        let count = ((area.w - 200.) / 90.).clamp(2., 8.) as usize;
        let values = Values::new(data, true, count, language)?;
        let widest = data
            .labels
            .iter()
            .map(|l| self.text_width(l, 12.))
            .fold(0., f32::max);
        let gutter = widest.min(area.w * 0.3) + 14.;
        let title_h = if data.series.len() == 1 { 26. } else { 0. };
        let plot = Plot {
            x: area.x + gutter,
            y: area.y + title_h,
            w: (area.w - gutter - 16.).max(10.),
            h: (area.h - title_h - 40.).max(10.),
        };
        if data.series.len() == 1 {
            let title = series_title(&data.series[0].name, spec.aggregate, s.t());
            self.text(r(plot.x, area.y, plot.w, 18.), title, DIM, 12.5, true);
        }
        let x_of = |v: f64| {
            chart::scale(
                v,
                values.domain,
                (f64::from(plot.x), f64::from(plot.x + plot.w)),
            ) as f32
        };
        for (v, label) in values.ticks.iter().zip(&values.labels) {
            let x = x_of(*v).round();
            self.rect(
                r(x, plot.y, 1., plot.h),
                if *v == 0. { BASELINE } else { GRIDLINE },
            );
            let lw = self.text_width(label, 12.);
            self.text(
                r(x - lw / 2., plot.y + plot.h + 4., lw + 4., 18.),
                label,
                DIM,
                12.,
                false,
            );
        }
        let total = data.labels.len();
        let shown = total.min((plot.h / 3.) as usize).max(1);
        let band = plot.h / shown as f32;
        let step = ((18. / band).ceil() as usize).max(1);
        let zero = x_of(0.);
        for i in 0..shown {
            let by = plot.y + band * i as f32;
            if focus == Some(i) {
                self.rect(r(area.x, by, area.w, band), TAB_HOT);
            }
            self.hit(r(area.x, by, area.w, band), Cmd::ChartPoint(i));
            if i % step == 0 {
                let label_w = (gutter - 14.).max(10.);
                self.text(
                    r(area.x, by + band / 2. - 9., label_w, 18.),
                    &data.labels[i],
                    DIM,
                    12.,
                    false,
                );
            }
            let (tops, height) = chart::bars(f64::from(by), f64::from(band), data.series.len());
            for (j, series) in data.series.iter().enumerate() {
                let Some(v) = &series.values[i] else {
                    continue;
                };
                let end = x_of(v.number);
                let (left, w) = (end.min(zero), (end - zero).abs().max(1.));
                self.bar(
                    r(left, tops[j] as f32, w, height as f32),
                    series_tone(j),
                    v.number >= 0.,
                    true,
                );
            }
        }
        self.rect(r(zero.round(), plot.y, 1., plot.h), BASELINE);
        if shown < total {
            self.more(s.t(), shown, total, plot);
        }
        focus.map(|i| (plot.x + plot.w * 0.6, plot.y + band * i as f32))
    }

    /// Lines, areas and scatter plots. On a number or date axis points sit
    /// at their value. On a category axis they keep the view's order.
    fn points(
        &mut self,
        s: &Studio,
        data: &Data,
        spec: &Spec,
        area: Area,
        focus: Option<usize>,
        language: Language,
    ) -> Option<(f32, f32)> {
        let count = ((area.h - 60.) / 42.).clamp(2., 8.) as usize;
        let values = Values::new(data, spec.kind == Kind::Area, count, language)?;
        let title = if data.series.len() == 1 {
            series_title(&data.series[0].name, spec.aggregate, s.t())
        } else {
            String::new()
        };
        let plot = self.value_grid(&values, area, &title, 42.);
        let n = data.labels.len();
        let (inner_l, inner_r) = (plot.x + 8., plot.x + plot.w - 8.);
        // Where each point sits across, and the X axis labels.
        let mut ticks: Vec<(f32, String)> = Vec::new();
        let xs: Vec<f32> = match data.axis {
            Axis::Category => {
                let band = plot.w / n.max(1) as f32;
                (0..n).map(|i| plot.x + band * (i as f32 + 0.5)).collect()
            }
            Axis::Number | Axis::Date => {
                let lo = data.positions.iter().copied().fold(f64::INFINITY, f64::min);
                let hi = data
                    .positions
                    .iter()
                    .copied()
                    .fold(f64::NEG_INFINITY, f64::max);
                let wanted = ((plot.w / 110.) as usize).clamp(2, 10);
                let domain = if data.axis == Axis::Number {
                    let marks = chart::ticks(lo, hi, wanted);
                    let domain = (
                        marks.first().copied().unwrap_or(lo),
                        marks.last().copied().unwrap_or(hi),
                    );
                    let step = marks.get(1).map_or(1., |b| b - domain.0);
                    let top = domain.0.abs().max(domain.1.abs());
                    for v in marks {
                        let x = chart::scale(v, domain, (f64::from(inner_l), f64::from(inner_r)));
                        ticks.push((x as f32, chart::tick_label(v, step, top, language)));
                    }
                    domain
                } else {
                    let domain = if hi > lo {
                        (lo, hi)
                    } else {
                        (lo - 1., hi + 1.)
                    };
                    let (days, months) = chart::date_ticks(domain.0, domain.1, wanted);
                    for day in days {
                        let x = chart::scale(day, domain, (f64::from(inner_l), f64::from(inner_r)));
                        ticks.push((x as f32, chart::date_label(day, months, language)));
                    }
                    domain
                };
                data.positions
                    .iter()
                    .map(|&p| {
                        chart::scale(p, domain, (f64::from(inner_l), f64::from(inner_r))) as f32
                    })
                    .collect()
            }
        };
        let y_of = |v: f64| {
            chart::scale(
                v,
                values.domain,
                (f64::from(plot.y + plot.h), f64::from(plot.y)),
            ) as f32
        };
        // Hit bands reach halfway to the neighbors, so the pointer finds the nearest X.
        for i in 0..n {
            let left = if i == 0 {
                plot.x
            } else {
                (xs[i - 1] + xs[i]) / 2.
            };
            let right = if i + 1 == n {
                plot.x + plot.w
            } else {
                (xs[i] + xs[i + 1]) / 2.
            };
            self.hit(
                r(left, plot.y, (right - left).max(1.), plot.h + 20.),
                Cmd::ChartPoint(i),
            );
        }
        if let Some(i) = focus
            && spec.kind != Kind::Scatter
        {
            self.rect(r(xs[i].round(), plot.y, 1., plot.h), DIM);
        }
        let theme = s.preferences.theme;
        let base = y_of(values.domain.0.max(0.).min(values.domain.1));
        for (j, series) in data.series.iter().enumerate() {
            let tone = series_tone(j);
            let points: Vec<Option<(f32, f32)>> = series
                .values
                .iter()
                .enumerate()
                .map(|(i, v)| v.as_ref().map(|v| (xs[i], y_of(v.number))))
                .collect();
            if spec.kind == Kind::Area {
                let wash = tone.over(SURFACE, 0.12, theme);
                for pair in points.windows(2) {
                    let (Some(a), Some(b)) = (pair[0], pair[1]) else {
                        continue;
                    };
                    let mut x = a.0;
                    while x < b.0 {
                        let step = (b.0 - x).min(2.);
                        let at = a.1 + (b.1 - a.1) * ((x + step / 2. - a.0) / (b.0 - a.0));
                        self.fill(r(x, at.min(base), step + 0.5, (base - at).abs()), wash);
                        x += step;
                    }
                }
            }
            if spec.kind != Kind::Scatter {
                for pair in points.windows(2) {
                    let (Some(a), Some(b)) = (pair[0], pair[1]) else {
                        continue;
                    };
                    for (x, y, w, h) in chart::segment(
                        (f64::from(a.0), f64::from(a.1)),
                        (f64::from(b.0), f64::from(b.1)),
                        2.,
                    ) {
                        self.rect(r(x as f32, y as f32, w as f32, h as f32), tone);
                    }
                }
            }
            // Past 30 points markers crowd the line: only the shown point keeps one.
            let dense = n > 30 && spec.kind != Kind::Scatter;
            for (i, point) in points.iter().enumerate() {
                let Some((px, py)) = *point else {
                    continue;
                };
                let lone =
                    (i == 0 || points[i - 1].is_none()) && (i + 1 == n || points[i + 1].is_none());
                if dense && focus != Some(i) && !lone {
                    continue;
                }
                let size = if focus == Some(i) { 10. } else { 8. };
                self.round(
                    r(
                        px - size / 2. - 2.,
                        py - size / 2. - 2.,
                        size + 4.,
                        size + 4.,
                    ),
                    SURFACE,
                    size / 2. + 2.,
                );
                self.round(
                    r(px - size / 2., py - size / 2., size, size),
                    tone,
                    size / 2.,
                );
            }
        }
        if data.axis == Axis::Category {
            let band = plot.w / n.max(1) as f32;
            self.band_labels(&data.labels, plot, band, n);
        } else {
            let mut last_end = f32::NEG_INFINITY;
            for (x, label) in ticks {
                let w = self.text_width(&label, 12.);
                let left = x - w / 2.;
                if left > last_end + 6. && left + w <= plot.x + plot.w + 20. {
                    self.rect(r(x.round(), plot.y + plot.h, 1., 4.), BASELINE);
                    self.text(
                        r(left, plot.y + plot.h + 4., w + 4., 18.),
                        label,
                        DIM,
                        12.,
                        false,
                    );
                    last_end = left + w;
                }
            }
        }
        self.x_title(s, spec, plot, plot.y + plot.h + 22.);
        focus.map(|i| (xs[i], plot.y + 8.))
    }

    /// A pie with its legend on the right. Slices sit apart by 2-pixel gaps.
    fn pie(
        &mut self,
        s: &Studio,
        data: &Data,
        area: Area,
        focus: Option<usize>,
        language: Language,
    ) -> Option<(f32, f32)> {
        let series = data.series.first()?;
        let numbers: Vec<f64> = series
            .values
            .iter()
            .map(|v| v.as_ref().map_or(0., |v| v.number))
            .collect();
        let parts = chart::slices(&numbers);
        if parts.is_empty() {
            return None;
        }
        let total: f64 = numbers.iter().sum();
        let legend_w = (area.w * 0.45).min(360.);
        let radius = ((area.w - legend_w - 40.) / 2.)
            .min((area.h - 12.) / 2.)
            .max(20.);
        let (cx, cy) = (area.x + 16. + radius, area.y + area.h / 2.);
        let other = data.folded > 0;
        let tone = |i: usize| {
            if other && i + 1 == parts.len() {
                GRAY
            } else {
                series_tone(i)
            }
        };
        let mut row = -radius.floor();
        while row < radius {
            for (left, right, slice) in
                chart::pie_spans(f64::from(row + 0.5), f64::from(radius), &parts)
            {
                let a = r(cx + left as f32, cy + row, (right - left) as f32, 1.);
                self.rect(a, tone(slice));
                self.hit(a, Cmd::ChartPoint(slice));
            }
            row += 1.;
        }
        for &(angle, _) in &parts {
            let edge = (
                f64::from(cx) + angle.sin() * f64::from(radius + 1.),
                f64::from(cy) - angle.cos() * f64::from(radius + 1.),
            );
            for (x, y, w, h) in chart::segment((f64::from(cx), f64::from(cy)), edge, 2.) {
                self.rect(r(x as f32, y as f32, w as f32, h as f32), SURFACE);
            }
        }
        // The legend names every slice with its exact value and share.
        let lx = cx + radius + 32.;
        let lw = area.x + area.w - lx;
        let row_h = 22.;
        let top = (cy - parts.len() as f32 * row_h / 2.).max(area.y);
        for (i, label) in data.labels.iter().enumerate() {
            let y = top + i as f32 * row_h;
            if y + row_h > area.y + area.h {
                break;
            }
            let cmd = Cmd::ChartPoint(i);
            if focus == Some(i) {
                self.round(r(lx - 6., y, lw, row_h), TAB_HOT, 4.);
            }
            self.hit(r(lx - 6., y, lw, row_h), cmd);
            self.round(r(lx, y + 6., 10., 10.), tone(i), 2.);
            let value = series.values[i]
                .as_ref()
                .map(|v| chart::exact_label(&v.text, language))
                .unwrap_or_default();
            let share = format!(
                "{}%",
                chart::tick_label(numbers[i] / total * 100., 0.1, 0., language)
            );
            let text = format!("{value} · {share}");
            let tw = self.text_width(&text, 12.5);
            let name_w = (lw - tw - 40.).max(20.);
            self.text(r(lx + 18., y + 2., name_w, 18.), label, INK, 12.5, false);
            self.text(
                r(lx + lw - tw - 14., y + 2., tw + 6., 18.),
                text,
                DIM,
                12.5,
                false,
            );
        }
        let _ = (s, focus);
        // The highlighted legend row is the readout: it names the slice, its
        // exact value and its share.
        None
    }

    /// The values of one point for every series, beside the point.
    fn readout(
        &mut self,
        s: &Studio,
        data: &Data,
        spec: &Spec,
        i: usize,
        (ax, ay): (f32, f32),
        area: Area,
    ) {
        let language = s.preferences.language;
        let t = s.t();
        let title = &data.labels[i];
        let rows: Vec<(usize, String, String)> = data
            .series
            .iter()
            .enumerate()
            .map(|(j, series)| {
                let value = series.values[i]
                    .as_ref()
                    .map_or_else(|| "—".to_owned(), |v| chart::exact_label(&v.text, language));
                (j, value, series_title(&series.name, spec.aggregate, t))
            })
            .collect();
        let widest = rows
            .iter()
            .map(|(_, v, n)| self.text_width(v, 13.) * 1.05 + self.text_width(n, 12.5) + 12.)
            .fold(self.text_width(title, 13.) * 1.05, f32::max);
        let w = (widest + 46.).min(area.w - 8.);
        let h = 30. + rows.len() as f32 * 20.;
        let mut x = ax + 14.;
        if x + w > area.x + area.w {
            x = (ax - 14. - w).max(area.x);
        }
        let y = ay.clamp(area.y, (area.y + area.h - h).max(area.y));
        self.round(r(x - 1., y - 1., w + 2., h + 2.), BORDER, 6.);
        self.round(r(x, y, w, h), SURFACE, 5.);
        self.text(r(x + 12., y + 6., w - 20., 19.), title, INK, 13., true);
        for (row, (j, value, name)) in rows.iter().enumerate() {
            let ry = y + 28. + row as f32 * 20.;
            self.round(r(x + 12., ry + 7., 12., 3.), series_tone(*j), 1.5);
            let vw = self.text_width(value, 13.) * 1.05;
            self.text(r(x + 32., ry, vw + 4., 19.), value, INK, 13., true);
            self.text(
                r(x + 40. + vw, ry + 1., (w - vw - 50.).max(10.), 18.),
                name,
                DIM,
                12.5,
                false,
            );
        }
    }
}
