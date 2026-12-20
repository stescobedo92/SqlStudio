use crate::studio::{Cmd, Ctx, Document, Output, Status, Studio};
use sql_studio::db::Grid;
use std::path::Path;
use std::{fs, io::Read};
use warpui::clipboard::ClipboardContent;
use warpui::platform::{FilePickerConfiguration, SaveFilePickerConfiguration};

fn table(grid: &Grid, csv: bool) -> String {
    let mut output = String::new();
    let mut write_cell = |index: usize, text: &str| {
        if index > 0 {
            output.push(if csv { ',' } else { '\t' });
        }
        // A spreadsheet evaluates a pasted cell the same way as an imported one,
        // after it strips the quotes that may enclose the field.
        let formula = text
            .trim_start_matches(|c: char| c.is_whitespace() || c == '"')
            .starts_with(['=', '+', '-', '@'])
            && text.parse::<f64>().is_err();
        if csv {
            output.push('"');
            if formula {
                output.push('\'');
            }
            output.push_str(&text.replace('"', "\"\""));
            output.push('"');
        } else {
            if formula {
                output.push('\'');
            }
            output.push_str(&text.replace(['\t', '\r', '\n'], " "));
        }
        if index + 1 == grid.columns.len() {
            output.push_str("\r\n");
        }
    };
    for (i, name) in grid.columns.iter().enumerate() {
        write_cell(i, name);
    }
    for row in &grid.rows {
        for (i, cell) in row.iter().enumerate() {
            write_cell(i, cell.as_deref().unwrap_or("NULL"));
        }
    }
    output
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

impl Document {
    fn output_text(&self, csv: bool, t: sql_studio::preferences::Translate) -> Option<String> {
        match &self.output {
            Output::Json(view) if !csv => Some(view.text.clone()),
            Output::Messages if !csv => Some(self.result_messages(t)),
            // The chart's points, as plotted, through the same table writer.
            Output::Chart => self.chart_table(t).map(|grid| table(&grid, csv)),
            // Copy and CSV write the rows the view shows, in its order.
            _ => self.view_grid().map(|grid| table(&grid, csv)),
        }
    }

    /// Ctrl+C in the grid. A single cell keeps its exact value. A range goes
    /// through `table`, with its column names, like Copy.
    pub(crate) fn copy_cells(&self) -> Option<String> {
        let (rows, cols) = self.range()?;
        if rows.start() == rows.end() && cols.start() == cols.end() {
            let row = self.row_at(*rows.start())?;
            let cell = self.grid()?.rows.get(row)?.get(*cols.start())?;
            return Some(cell.as_deref().unwrap_or("NULL").into());
        }
        Some(table(&self.range_grid()?, false))
    }
}

impl Studio {
    pub(crate) fn files(&mut self, cmd: Cmd, ctx: &mut Ctx<'_>) {
        let t = self.t();
        let connection = self.conn().id;
        let tab = self.conn().active;
        if cmd == Cmd::Open {
            ctx.open_file_picker(
                move |paths, ctx| {
                    let Some(handle) = ctx.handle().upgrade(ctx) else {
                        return;
                    };
                    handle.update(ctx, |s, ctx| {
                        let file = match paths {
                            Ok(paths) => paths.into_iter().next(),
                            Err(e) => {
                                s.error(e.to_string());
                                ctx.notify();
                                return;
                            }
                        };
                        if let Some(path) = file {
                            let mut text = String::new();
                            let read = fs::File::open(&path).and_then(|f| {
                                f.take(4 * 1024 * 1024 + 1).read_to_string(&mut text)
                            });
                            match read {
                                Ok(bytes) if bytes <= 4 * 1024 * 1024 => {
                                    let mut d = Document::new(
                                        file_name(&path),
                                        text.trim_start_matches('\u{feff}'),
                                    );
                                    d.path = Some(path.into());
                                    let Some(index) = s.index_of(connection) else {
                                        return;
                                    };
                                    s.current = index;
                                    s.conn_mut().add_tab(d);
                                    s.grid_focus = false;
                                }
                                Ok(_) => s.error(t(
                                    "The file exceeds 4 MiB.",
                                    "El archivo supera los 4 MiB.",
                                )),
                                Err(e) => s.error(format!(
                                    "{} {e}",
                                    t(
                                        "Could not read the UTF-8 file.",
                                        "No se pudo leer el archivo UTF-8."
                                    )
                                )),
                            }
                            ctx.notify();
                        }
                    });
                },
                FilePickerConfiguration::new(),
            );
            return;
        }
        let doc = self.doc();
        let contents = if cmd == Cmd::Save {
            doc.editor.text.clone()
        } else if let Some(text) = doc.output_text(cmd == Cmd::Export, t) {
            text
        } else {
            return;
        };
        if cmd == Cmd::CopyGrid {
            ctx.clipboard()
                .write(ClipboardContent::plain_text(contents));
            self.doc_mut().status = Status::Copied;
            return;
        }
        let filename = if cmd == Cmd::Save && !doc.name.contains(['\\', '/', ':']) {
            doc.name.clone()
        } else if cmd == Cmd::Save {
            t("Query.sql", "Consulta.sql").into()
        } else {
            t("Results.csv", "Resultados.csv").into()
        };
        let mut options = SaveFilePickerConfiguration::new().with_default_filename(filename);
        if cmd == Cmd::Save
            && let Some(repo) = &self.desk.repo
        {
            options = options.with_default_directory(repo.root.clone());
        }
        ctx.open_save_file_picker(
            move |path, s, ctx| {
                let Some(path) = path else {
                    return;
                };
                match fs::write(&path, &contents) {
                    Ok(()) => {
                        let Some(d) = s
                            .index_of(connection)
                            .and_then(|i| s.connections[i].tabs.get_mut(tab))
                        else {
                            return;
                        };
                        if cmd == Cmd::Save && d.editor.text == contents {
                            d.name = file_name(&path);
                            d.path = Some((&path).into());
                            d.set_dirty(false);
                        }
                        d.status = Status::Saved;
                    }
                    Err(e) => s.error(format!(
                        "{} {e}",
                        t("Could not save.", "No se pudo guardar.")
                    )),
                }
                ctx.notify();
            },
            options,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copying_json_uses_current_set_and_csv_remains_tabular() {
        let t = sql_studio::preferences::Language::En.translator();
        let mut doc = Document::new("test.sql".into(), "");
        for value in ["001", "002"] {
            doc.result.sets.push(Grid {
                columns: vec!["id".into()],
                rows: vec![vec![Some(value.into())]],
                kinds: vec!["s".into()],
                truncated: false,
            });
        }
        doc.set = 1;
        let view = crate::json_view::JsonView::from_grid(doc.grid().unwrap()).unwrap();
        let preview = view.text.clone();
        doc.output = Output::Json(view);
        let copied = doc.output_text(false, t).unwrap();
        assert_eq!(preview, copied);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&copied).unwrap()[0]["id"],
            "002"
        );
        assert_eq!(doc.output_text(true, t).unwrap(), "\"id\"\r\n\"002\"\r\n");
    }

    #[test]
    fn copied_tables_neutralize_formulas_like_csv() {
        let g = Grid {
            columns: vec!["A".into(), "B".into()],
            kinds: Vec::new(),
            rows: vec![
                vec![
                    Some("a\tb".into()),
                    Some("=HYPERLINK(\"https://example.com\")".into()),
                ],
                vec![Some(" @SUM(A1)".into()), Some("-32".into())],
            ],
            truncated: false,
        };
        assert_eq!(
            table(&g, false),
            "A\tB\r\na b\t'=HYPERLINK(\"https://example.com\")\r\n' @SUM(A1)\t-32\r\n"
        );
    }

    #[test]
    fn a_quoted_formula_is_still_neutralized() {
        let g = Grid {
            columns: vec!["A".into()],
            kinds: Vec::new(),
            rows: vec![
                vec![Some("\"=1+1\"".into())],
                vec![Some(" \"@SUM(A1)".into())],
                vec![Some("\"plain\"".into())],
            ],
            truncated: false,
        };
        // A spreadsheet strips the quotes around a pasted field, then evaluates it.
        assert_eq!(
            table(&g, false),
            "A\r\n'\"=1+1\"\r\n' \"@SUM(A1)\r\n\"plain\"\r\n"
        );
        assert_eq!(
            table(&g, true),
            "\"A\"\r\n\"'\"\"=1+1\"\"\"\r\n\"' \"\"@SUM(A1)\"\r\n\"\"\"plain\"\"\"\r\n"
        );
    }

    #[test]
    fn copies_follow_the_sorted_filtered_view_and_still_neutralize_formulas() {
        let t = sql_studio::preferences::Language::En.translator();
        let mut doc = Document::new("test.sql".into(), "");
        doc.result.sets.push(Grid {
            columns: vec!["A".into(), "B".into()],
            kinds: vec!["sn".into(), "sn".into(), "sn".into()],
            rows: vec![
                vec![Some("=1+1".into()), Some("2".into())],
                vec![Some("plain".into()), Some("1".into())],
                vec![Some("@SUM(A1)".into()), Some("3".into())],
            ],
            truncated: false,
        });
        doc.sort_column(1);
        doc.sort_column(1);
        doc.edit_filter(|e| e.replace("1", false));
        assert_eq!(
            doc.output_text(false, t).unwrap(),
            "A\tB\r\n'@SUM(A1)\t3\r\n'=1+1\t2\r\nplain\t1\r\n"
        );
        doc.edit_filter(|e| e.replace("+", false));
        assert_eq!(
            doc.output_text(true, t).unwrap(),
            "\"A\",\"B\"\r\n\"'=1+1\",\"2\"\r\n"
        );
        assert_eq!(doc.result.sets[0].rows[0][0].as_deref(), Some("=1+1"));
        doc.press_cell(0, 0, false);
        assert_eq!(doc.copy_cells().as_deref(), Some("=1+1"));
        doc.press_cell(0, 1, true);
        assert_eq!(doc.copy_cells().as_deref(), Some("A\tB\r\n'=1+1\t2\r\n"));
    }

    /// The cells of driver/export-vector.json as a grid.
    fn vector() -> (Grid, serde_json::Value) {
        let v: serde_json::Value =
            serde_json::from_str(include_str!("../../driver/export-vector.json")).unwrap();
        let strings = |value: &serde_json::Value| -> Vec<Option<String>> {
            value
                .as_array()
                .unwrap()
                .iter()
                .map(|cell| cell.as_str().map(str::to_owned))
                .collect()
        };
        let grid = Grid {
            columns: strings(&v["columns"]).into_iter().flatten().collect(),
            rows: v["rows"].as_array().unwrap().iter().map(strings).collect(),
            kinds: strings(&v["kinds"]).into_iter().flatten().collect(),
            truncated: false,
        };
        (grid, v)
    }

    #[test]
    fn the_shared_export_vector_is_exactly_what_table_writes() {
        // The driver's CSV export writes the same file for the same cells:
        // see db::tests::sample_export_matches_the_shared_vector.
        let (grid, v) = vector();
        assert_eq!(table(&grid, true), v["csv"].as_str().unwrap());
    }

    #[test]
    fn chart_data_copies_through_the_table_writer_and_neutralizes_formulas() {
        let t = sql_studio::preferences::Language::En.translator();
        let mut doc = Document::new("test.sql".into(), "");
        doc.result.sets.push(Grid {
            columns: vec!["City".into(), "Total".into()],
            kinds: vec!["sn".into(); 3],
            rows: vec![
                vec![Some("=HYPERLINK(\"x\")".into()), Some("2.50".into())],
                vec![Some("Lima".into()), Some("1".into())],
                vec![Some("=HYPERLINK(\"x\")".into()), Some("0.25".into())],
            ],
            truncated: false,
        });
        doc.output = Output::Chart;
        // The aggregated series, not the loaded rows: one row per city.
        assert_eq!(
            doc.output_text(false, t).unwrap(),
            "City\tTotal\r\n'=HYPERLINK(\"x\")\t2.75\r\nLima\t1\r\n"
        );
        assert_eq!(
            doc.output_text(true, t).unwrap(),
            "\"City\",\"Total\"\r\n\"'=HYPERLINK(\"\"x\"\")\",\"2.75\"\r\n\"Lima\",\"1\"\r\n"
        );
    }

    #[test]
    fn csv_escapes_quotes_and_formulas() {
        let g = Grid {
            columns: vec!["A".into(), "B".into()],
            kinds: Vec::new(),
            rows: vec![
                vec![Some("a,\"b\"".into()), Some("=1+1".into())],
                vec![None, Some("-32".into())],
            ],
            truncated: false,
        };
        assert_eq!(
            table(&g, true),
            "\"A\",\"B\"\r\n\"a,\"\"b\"\"\",\"'=1+1\"\r\n\"NULL\",\"-32\"\r\n"
        );
    }
}
