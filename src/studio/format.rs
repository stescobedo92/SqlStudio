//! Format SQL. The driver only parses and lays out each batch; nothing runs.
use super::*;
use sql_studio::db::Formatted;
use sql_studio::editor::line_start;
use std::ops::Range;

/// What the editor held when formatting started. A reply applies only to it.
struct Target {
    id: u64,
    tab: usize,
    text: String,
    range: Range<usize>,
    selected: bool,
    origin: usize,
    spans: Vec<(Range<usize>, i32)>,
}

/// The formatted target and how many batches stayed as typed.
#[derive(Debug, PartialEq, Eq)]
pub struct Layout {
    pub text: String,
    pub comments: usize,
    pub refused: usize,
}

/// Each batch's byte range in `script` and its repeat count, from `editor::batches`.
/// GO lines stay outside every range, exactly as written.
pub fn spans(script: &str) -> Result<Vec<(Range<usize>, i32)>, usize> {
    let parts = batches(script)?;
    let mut spans = Vec::with_capacity(parts.len());
    for part in parts {
        let start = line_start(script, part.line - 1);
        let range = start..start + part.text.len();
        // `batches` starts each batch on a line of its own. Never guess.
        if script.get(range.clone()) != Some(part.text.as_str()) {
            return Err(part.line);
        }
        spans.push((range, part.count));
    }
    Ok(spans)
}

/// Puts each formatted batch in place of its original text, keeping the
/// whitespace around it and every GO line. A batch that would not stay one
/// batch is left as typed.
pub fn compose(
    script: &str,
    spans: &[(Range<usize>, i32)],
    formatted: &[Formatted],
) -> Option<Layout> {
    if spans.len() != formatted.len() {
        return None;
    }
    let single = |text: &str| {
        batches(text).is_ok_and(
            |parts| matches!(parts.as_slice(), [one] if one.count == 1 && one.text == text),
        )
    };
    let mut layout = Layout {
        text: String::with_capacity(script.len()),
        comments: 0,
        refused: 0,
    };
    let mut at = 0;
    for ((range, _), f) in spans.iter().zip(formatted) {
        let original = &script[range.clone()];
        layout.text.push_str(&script[at..range.start]);
        match f
            .text
            .as_deref()
            .filter(|text| !text.is_empty() && single(text))
        {
            Some(text) => {
                let core = original.trim();
                let lead = original.len() - original.trim_start().len();
                layout.text.push_str(&original[..lead]);
                layout.text.push_str(text);
                layout.text.push_str(&original[lead + core.len()..]);
            }
            None => {
                layout.text.push_str(original);
                if f.skipped.as_deref() == Some("comments") {
                    layout.comments += 1;
                } else {
                    layout.refused += 1;
                }
            }
        }
        at = range.end;
    }
    layout.text.push_str(&script[at..]);
    // The script must still split into the same batches with the same counts.
    let counts = |spans: &[(Range<usize>, i32)]| spans.iter().map(|(_, n)| *n).collect::<Vec<_>>();
    match self::spans(&layout.text) {
        Ok(after) if counts(&after) == counts(spans) => Some(layout),
        _ => None,
    }
}

fn summary(layout: &Layout, changed: bool, t: Translate) -> String {
    let mut parts = vec![if changed {
        t("SQL formatted", "SQL formateado").to_owned()
    } else {
        t("Nothing to change", "No hay nada que cambiar").to_owned()
    }];
    if layout.comments > 0 {
        parts.push(format!(
            "{} {}",
            layout.comments,
            if layout.comments == 1 {
                t(
                    "batch with comments left as typed",
                    "lote con comentarios queda como estaba",
                )
            } else {
                t(
                    "batches with comments left as typed",
                    "lotes con comentarios quedan como estaban",
                )
            }
        ));
    }
    if layout.refused > 0 {
        parts.push(format!(
            "{} {}",
            layout.refused,
            if layout.refused == 1 {
                t(
                    "batch left as typed to keep its exact tokens",
                    "lote queda como estaba para conservar sus tokens",
                )
            } else {
                t(
                    "batches left as typed to keep their exact tokens",
                    "lotes quedan como estaban para conservar sus tokens",
                )
            }
        ));
    }
    parts.join(" · ")
}

impl Studio {
    fn say(&mut self, text: impl Into<String>, error: bool) {
        self.notice = Some((text.into(), error));
    }

    /// Formats the selection, or the whole script when nothing is selected.
    pub fn format_sql(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        if self.conn().demo() {
            return self.say(
                t(
                    "Format SQL reads T-SQL. The SQLite sample uses SQLite syntax, so its script stays as typed.",
                    "Formatear SQL lee T-SQL. El ejemplo usa sintaxis SQLite y su script queda como está.",
                ),
                true,
            );
        }
        if self.parsing {
            return self.say(t("Formatting…", "Formateando…"), false);
        }
        let e = &self.doc().editor;
        let selected = !e.selection().is_empty();
        let range = if selected {
            e.selection()
        } else {
            0..e.text.len()
        };
        let text = e.text.clone();
        let origin = text[..range.start].matches('\n').count();
        let script = &text[range.clone()];
        if script.trim().is_empty() {
            return self.say(t("No SQL to format", "No hay SQL para formatear"), false);
        }
        let spans = match spans(script) {
            Ok(spans) => spans,
            Err(line) => {
                return self.say(
                    format!(
                        "{} {}. {}",
                        t("Invalid GO on line", "GO incorrecto en la línea"),
                        origin + line,
                        t(
                            "Use GO or GO followed by a positive integer.",
                            "Usa GO o GO seguido de un entero positivo."
                        )
                    ),
                    true,
                );
            }
        };
        let request = Request::Format {
            batches: spans
                .iter()
                .map(|(r, count)| sql_studio::editor::Batch {
                    text: script[r.clone()].to_owned(),
                    count: *count,
                    line: script[..r.start].matches('\n').count() + 1,
                })
                .collect(),
        };
        let target = Target {
            id: self.conn().id,
            tab: self.conn().active,
            text: text.clone(),
            range,
            selected,
            origin,
            spans,
        };
        let language = self.preferences.language;
        let Some(parser) = self.parser() else {
            return self.say(
                t(
                    "Could not start the SQL parser.",
                    "No se pudo iniciar el analizador de SQL.",
                ),
                true,
            );
        };
        let task = parser.send_localized(request, language);
        self.parsing = true;
        self.say(t("Formatting…", "Formateando…"), false);
        ctx.spawn(task, move |s, reply, ctx| {
            s.parsing = false;
            match reply {
                Ok(reply) => {
                    s.apply_format(target, reply);
                    s.analyze_soon(ctx);
                }
                Err(e) => {
                    s.parser = None;
                    s.say(e.to_string(), true);
                }
            }
            ctx.notify();
        });
    }

    fn apply_format(&mut self, target: Target, reply: Reply) {
        let t = self.t();
        let Some(i) = self.index_of(target.id) else {
            return;
        };
        let c = &self.connections[i];
        if target.tab >= c.tabs.len() || c.tabs[target.tab].editor.text != target.text {
            return self.say(
                t(
                    "The script changed while formatting. Try again.",
                    "El script cambió mientras se formateaba. Vuelve a intentarlo.",
                ),
                true,
            );
        }
        if let Some(error) = &reply.error {
            let message = error.split_once('\n').map_or(error.as_str(), |(_, m)| m);
            let text = match reply.error_line {
                Some(line) => format!(
                    "{} · {} {}: {message}",
                    t("Syntax error", "Error de sintaxis"),
                    t("line", "línea"),
                    target.origin + line
                ),
                None => error.clone(),
            };
            return self.say(text, true);
        }
        let script = &target.text[target.range.clone()];
        let Some(layout) = compose(script, &target.spans, &reply.formatted) else {
            return self.say(
                t(
                    "Formatting would change the batches. The script stays as typed.",
                    "El formato cambiaría los lotes. El script queda como está.",
                ),
                true,
            );
        };
        let changed = layout.text != script;
        let note = summary(&layout, changed, t);
        if !changed {
            return self.say(note, false);
        }
        if target.text.len() - script.len() + layout.text.len() > 4 * 1024 * 1024 {
            return self.say(
                t(
                    "Files are limited to 4 MiB.",
                    "El editor admite hasta 4 MiB por archivo.",
                ),
                true,
            );
        }
        let m = self.metrics();
        let doc = &mut self.connections[i].tabs[target.tab];
        let (line, _) = doc.editor.location();
        doc.editor.edit(target.range.clone(), &layout.text);
        if target.selected {
            doc.editor
                .select(target.range.start..target.range.start + layout.text.len());
        } else {
            doc.editor.goto_line(line);
        }
        doc.editor.reveal(m.lines, m.cols);
        doc.set_dirty(true);
        self.refresh_find();
        self.say(note, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(text: &str) -> Formatted {
        Formatted {
            text: Some(text.into()),
            skipped: None,
        }
    }

    fn skipped(why: &str) -> Formatted {
        Formatted {
            text: None,
            skipped: Some(why.into()),
        }
    }

    #[test]
    fn go_lines_and_the_space_around_batches_stay_as_written() {
        let script = "select 1\n  go 3 -- again\n\n select 2 -- note\nGO\nselect 3\n";
        let spans = spans(script).unwrap();
        assert_eq!(spans.iter().map(|(_, n)| *n).collect::<Vec<_>>(), [3, 1, 1]);
        let layout = compose(
            script,
            &spans,
            &[done("SELECT 1"), skipped("comments"), done("SELECT 3")],
        )
        .unwrap();
        assert_eq!(
            layout.text,
            "SELECT 1\n  go 3 -- again\n\n select 2 -- note\nGO\nSELECT 3\n"
        );
        assert_eq!((layout.comments, layout.refused), (1, 0));
        let t = sql_studio::preferences::Language::En.translator();
        assert_eq!(
            summary(&layout, true, t),
            "SQL formatted · 1 batch with comments left as typed"
        );
    }

    #[test]
    fn a_batch_that_would_split_or_change_is_left_as_typed() {
        let script = "select a\nfrom t\nGO\nselect 2";
        let spans = spans(script).unwrap();
        // A line that reads as GO would start a new batch.
        let layout = compose(
            script,
            &spans,
            &[done("SELECT a,\n    GO\nFROM t"), skipped("tokens")],
        )
        .unwrap();
        assert_eq!(layout.text, script);
        assert_eq!((layout.comments, layout.refused), (0, 2));
        assert!(compose(script, &spans, &[done("SELECT 1")]).is_none());
        assert_eq!(super::spans("select 1\nGO 0"), Err(2));
    }
}
