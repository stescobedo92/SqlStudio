//! T-SQL analysis while typing and before a run. The driver parses the
//! batches on a worker without a database connection and reports findings by
//! rule; this module holds the rules, their messages and where each finding
//! sits in the editor. Nothing here runs SQL.
use crate::{db::Reply, editor::Batch, preferences::Translate};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn label(self, t: Translate) -> &'static str {
        match self {
            Self::Error => t("Error", "Error"),
            Self::Warning => t("Warning", "Advertencia"),
            Self::Info => t("Info", "Información"),
        }
    }
}

/// One rule: its id, how serious it is, a short title and why it matters.
pub struct Rule {
    pub id: &'static str,
    pub severity: Severity,
    pub title: (&'static str, &'static str),
    pub why: (&'static str, &'static str),
}

/// The rules users can turn off, in order. SQL000, a syntax error, is always on.
pub const RULES: [Rule; 8] = [
    Rule {
        id: "SQL001",
        severity: Severity::Error,
        title: (
            "UPDATE or DELETE without WHERE",
            "UPDATE o DELETE sin WHERE",
        ),
        why: (
            "It changes every row of the table. Before such a script runs, SQL Studio asks.",
            "Cambia todas las filas de la tabla. Antes de ejecutar un script así, SQL Studio pregunta.",
        ),
    },
    Rule {
        id: "SQL002",
        severity: Severity::Warning,
        title: ("Comparison with NULL", "Comparación con NULL"),
        why: (
            "= NULL and <> NULL are never true. Use IS NULL or IS NOT NULL.",
            "= NULL y <> NULL nunca son verdaderos. Usa IS NULL o IS NOT NULL.",
        ),
    },
    Rule {
        id: "SQL003",
        severity: Severity::Warning,
        title: (
            "Function or arithmetic on a column",
            "Función o aritmética sobre una columna",
        ),
        why: (
            "SQL Server can't seek an index on the column, so it reads every row.",
            "SQL Server no puede buscar en el índice de la columna, así que lee todas las filas.",
        ),
    },
    Rule {
        id: "SQL004",
        severity: Severity::Warning,
        title: ("NOLOCK or READUNCOMMITTED", "NOLOCK o READUNCOMMITTED"),
        why: (
            "Dirty reads can return rows twice, skip rows or show changes that roll back.",
            "Las lecturas sucias pueden devolver filas dos veces, omitir filas o mostrar cambios que se revierten.",
        ),
    },
    Rule {
        id: "SQL005",
        severity: Severity::Info,
        title: ("SELECT * in saved code", "SELECT * en código guardado"),
        why: (
            "The columns change when the table changes. Name the columns you need.",
            "Las columnas cambian cuando cambia la tabla. Nombra las columnas que necesitas.",
        ),
    },
    Rule {
        id: "SQL006",
        severity: Severity::Info,
        title: ("Table without schema", "Tabla sin esquema"),
        why: (
            "The name resolves through each user's default schema and can reach another table.",
            "El nombre se resuelve con el esquema predeterminado de cada usuario y puede llegar a otra tabla.",
        ),
    },
    Rule {
        id: "SQL007",
        severity: Severity::Info,
        title: ("LIKE with a leading %", "LIKE con % al inicio"),
        why: (
            "A pattern that starts with a wildcard can't use an index on the column.",
            "Un patrón que empieza con un comodín no puede usar un índice de la columna.",
        ),
    },
    Rule {
        id: "SQL008",
        severity: Severity::Warning,
        title: ("Deprecated feature", "Función obsoleta"),
        why: (
            "TEXT, NTEXT, IMAGE and SET ROWCOUNT before DML are deprecated. Use the (max) types and TOP.",
            "TEXT, NTEXT, IMAGE y SET ROWCOUNT antes de DML están obsoletos. Usa los tipos (max) y TOP.",
        ),
    },
];

/// The syntax error rule. It has no switch.
pub const SYNTAX: &str = "SQL000";

pub fn rule(id: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.id == id)
}

pub fn severity(id: &str) -> Severity {
    rule(id).map_or(Severity::Error, |r| r.severity)
}

/// A finding as the driver reports it: lines and columns are 1-based within
/// the batch with index `batch`.
#[derive(Clone, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub rule: String,
    pub batch: usize,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub detail: Option<String>,
    pub target: Option<String>,
    /// Inside a procedure, function or trigger body: it runs when the module
    /// runs, not when the script creates it.
    #[serde(default)]
    pub deferred: bool,
}

/// A finding placed in the editor: 0-based lines and character columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: String,
    pub severity: Severity,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub detail: Option<String>,
    pub target: Option<String>,
}

/// Maps findings to the editor. `origin` is the editor line where the
/// analyzed text starts; each batch knows its first line within that text.
/// A finding for an unknown batch is dropped. Findings come sorted by place.
pub fn locate(batches: &[Batch], problems: &[Problem], origin: usize) -> Vec<Finding> {
    let mut found: Vec<Finding> = problems
        .iter()
        .filter_map(|p| {
            let start = origin + batches.get(p.batch)?.line.checked_sub(1)?;
            let line = start + p.line.max(1) - 1;
            Some(Finding {
                rule: p.rule.clone(),
                severity: severity(&p.rule),
                line,
                column: p.column.max(1) - 1,
                end_line: (start + p.end_line.max(1) - 1).max(line),
                end_column: p.end_column.max(1) - 1,
                detail: p.detail.clone(),
                target: p.target.clone(),
            })
        })
        .collect();
    found.sort_by_key(|f| (f.line, f.column));
    found
}

/// The finding's message for the Problems panel, the markers and the run gate.
pub fn message(f: &Finding, t: Translate) -> String {
    let detail = f.detail.as_deref().unwrap_or_default();
    match f.rule.as_str() {
        SYNTAX => match detail {
            "nul" => t(
                "This batch contains a NUL character, so it can't be analyzed.",
                "Este lote contiene un carácter NUL, así que no se puede analizar.",
            )
            .into(),
            "too-large" => t(
                "This batch is larger than 4 MiB, so it isn't analyzed.",
                "Este lote supera 4 MiB, así que no se analiza.",
            )
            .into(),
            "go" => t(
                "Invalid GO line. Use GO or GO followed by a positive integer.",
                "Línea GO incorrecta. Usa GO o GO seguido de un entero positivo.",
            )
            .into(),
            _ => format!("{}: {detail}", t("Syntax error", "Error de sintaxis")),
        },
        "SQL001" => {
            let table = f.target.as_deref().unwrap_or_default();
            format!(
                "{} {detail} {} {table}.",
                t("This", "Este"),
                t(
                    "has no WHERE and changes every row of",
                    "no tiene WHERE y cambia todas las filas de"
                )
            )
        }
        "SQL002" => format!(
            "{} {detail}.",
            t(
                "A comparison with NULL is never true. Use",
                "Una comparación con NULL nunca es verdadera. Usa"
            )
        ),
        "SQL003" => format!(
            "{detail} {}",
            t(
                "prevents an index seek on the column. Compare the bare column instead.",
                "impide buscar en el índice de la columna. Compara la columna sin transformar."
            )
        ),
        "SQL004" => format!(
            "{detail} {}",
            t(
                "reads uncommitted data: rows can repeat, go missing or roll back.",
                "lee datos sin confirmar: las filas pueden repetirse, faltar o revertirse."
            )
        ),
        "SQL005" if detail == "insert" => t(
            "SELECT * in INSERT … SELECT breaks when either table gains a column. List the columns.",
            "SELECT * en INSERT … SELECT falla cuando una de las tablas gana una columna. Enumera las columnas.",
        )
        .into(),
        "SQL005" => t(
            "SELECT * in a view, procedure or function changes with the table. List the columns.",
            "SELECT * en una vista, procedimiento o función cambia con la tabla. Enumera las columnas.",
        )
        .into(),
        "SQL006" => format!(
            "{detail} {}",
            t(
                "has no schema. Write it as schema.name, such as dbo.",
                "no tiene esquema. Escríbelo como esquema.nombre, por ejemplo dbo."
            )
        ),
        "SQL007" => format!(
            "LIKE '{detail}' {}",
            t(
                "starts with a wildcard, so it reads every row.",
                "empieza con un comodín, así que lee todas las filas."
            )
        ),
        "SQL008" if detail == "SET ROWCOUNT" => t(
            "SET ROWCOUNT before INSERT, UPDATE, DELETE or MERGE is deprecated. Use TOP.",
            "SET ROWCOUNT antes de INSERT, UPDATE, DELETE o MERGE está obsoleto. Usa TOP.",
        )
        .into(),
        "SQL008" => format!(
            "{detail} {}",
            t(
                "is deprecated. Use varchar(max), nvarchar(max) or varbinary(max).",
                "está obsoleto. Usa varchar(max), nvarchar(max) o varbinary(max)."
            )
        ),
        other => format!("{other} {detail}"),
    }
}

/// What the run gate decides from the analysis of the batches about to run.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// No UPDATE or DELETE without WHERE: the run continues.
    Pass,
    /// Ask first, naming each statement.
    Unfiltered(Vec<Finding>),
    /// The analysis failed or a batch didn't parse: ask, because nothing is proven.
    Unchecked(Option<String>),
}

/// The run gate ignores the rule switches: turning SQL001 off hides its
/// markers but never lets a script skip the question.
pub fn verdict(batches: &[Batch], reply: Option<&Reply>, origin: usize) -> Verdict {
    let Some(reply) = reply else {
        return Verdict::Unchecked(None);
    };
    if let Some(error) = &reply.error {
        return Verdict::Unchecked(Some(error.clone()));
    }
    if let Some(p) = reply
        .problems
        .iter()
        .find(|p| p.rule == SYNTAX || p.batch >= batches.len())
    {
        return Verdict::Unchecked(p.detail.clone());
    }
    let unfiltered: Vec<Problem> = reply
        .problems
        .iter()
        // Creating a procedure, function or trigger changes no rows.
        .filter(|p| p.rule == "SQL001" && !p.deferred)
        .cloned()
        .collect();
    if unfiltered.is_empty() {
        Verdict::Pass
    } else {
        Verdict::Unfiltered(locate(batches, &unfiltered, origin))
    }
}

/// The rules a user turned off, as a set of bits. Saved as a list of ids.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules(u16);

impl Rules {
    fn bit(id: &str) -> Option<u16> {
        RULES.iter().position(|r| r.id == id).map(|i| 1 << i)
    }

    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    pub fn enabled(&self, id: &str) -> bool {
        Self::bit(id).is_none_or(|bit| self.0 & bit == 0)
    }

    pub fn toggle(&mut self, id: &str) {
        if let Some(bit) = Self::bit(id) {
            self.0 ^= bit;
        }
    }
}

impl Serialize for Rules {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let off: Vec<&str> = RULES
            .iter()
            .filter(|r| !self.enabled(r.id))
            .map(|r| r.id)
            .collect();
        off.serialize(s)
    }
}

impl<'de> Deserialize<'de> for Rules {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let ids = Vec::<String>::deserialize(d)?;
        Ok(Self(
            ids.iter()
                .filter_map(|id| Self::bit(id))
                .fold(0, |a, b| a | b),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::Language;

    fn problem(rule: &str, batch: usize, line: usize, column: usize) -> Problem {
        Problem {
            rule: rule.into(),
            batch,
            line,
            column,
            end_line: line,
            end_column: column + 5,
            detail: None,
            target: None,
            deferred: false,
        }
    }

    #[test]
    fn findings_map_batch_lines_back_to_the_editor() {
        let script = "SELECT 1;\nGO\n\nDELETE FROM dbo.t;\nGO 2\nSELECT a\nFROM t;";
        let batches = crate::editor::batches(script).unwrap();
        assert_eq!(
            batches.iter().map(|b| b.line).collect::<Vec<_>>(),
            [1, 3, 6]
        );
        let found = locate(
            &batches,
            &[
                problem("SQL006", 2, 2, 6),
                problem("SQL001", 1, 2, 1),
                problem("SQL002", 7, 1, 1),
            ],
            0,
        );
        // Line 2 of the batch that starts on line 3 is the editor's line 4, 0-based 3.
        assert_eq!(
            found
                .iter()
                .map(|f| (f.rule.as_str(), f.line, f.column))
                .collect::<Vec<_>>(),
            [("SQL001", 3, 0), ("SQL006", 6, 5)]
        );
        assert_eq!(found[0].severity, Severity::Error);
        assert_eq!(found[1].severity, Severity::Info);
        // A run of a selection starts at its line: the finding moves with it.
        let moved = locate(&batches, &[problem("SQL001", 1, 2, 1)], 10);
        assert_eq!((moved[0].line, moved[0].end_line), (13, 13));
    }

    #[test]
    fn messages_name_the_statement_table_and_fix_in_both_languages() {
        let f = Finding {
            rule: "SQL001".into(),
            severity: Severity::Error,
            line: 0,
            column: 0,
            end_line: 0,
            end_column: 1,
            detail: Some("DELETE".into()),
            target: Some("[dbo].[Or]]ders]".into()),
        };
        assert_eq!(
            message(&f, Language::En.translator()),
            "This DELETE has no WHERE and changes every row of [dbo].[Or]]ders]."
        );
        assert_eq!(
            message(&f, Language::Es.translator()),
            "Este DELETE no tiene WHERE y cambia todas las filas de [dbo].[Or]]ders]."
        );
        let null = Finding {
            rule: "SQL002".into(),
            detail: Some("IS NOT NULL".into()),
            ..f.clone()
        };
        assert_eq!(
            message(&null, Language::En.translator()),
            "A comparison with NULL is never true. Use IS NOT NULL."
        );
        let syntax = Finding {
            rule: SYNTAX.into(),
            detail: Some("Incorrect syntax near 'SELEC'.".into()),
            ..f.clone()
        };
        assert_eq!(
            message(&syntax, Language::Es.translator()),
            "Error de sintaxis: Incorrect syntax near 'SELEC'."
        );
        for r in &RULES {
            let any = Finding {
                rule: r.id.into(),
                detail: Some("x".into()),
                ..f.clone()
            };
            assert!(
                !message(&any, Language::En.translator()).is_empty(),
                "{}",
                r.id
            );
            assert!(
                !message(&any, Language::Es.translator()).is_empty(),
                "{}",
                r.id
            );
        }
    }

    fn reply(problems: Vec<Problem>) -> Reply {
        Reply {
            problems,
            ..Default::default()
        }
    }

    #[test]
    fn the_run_gate_asks_for_unfiltered_dml_and_whenever_it_cannot_tell() {
        let batches: Vec<Batch> = vec!["SELECT 1;".into(), "DELETE FROM t;".into()];
        // Other rules never stop a run.
        let clean = reply(vec![
            problem("SQL006", 1, 1, 13),
            problem("SQL004", 0, 1, 1),
        ]);
        assert_eq!(verdict(&batches, Some(&clean), 0), Verdict::Pass);
        let mut unfiltered = problem("SQL001", 1, 1, 1);
        unfiltered.detail = Some("DELETE".into());
        unfiltered.target = Some("[t]".into());
        let Verdict::Unfiltered(found) = verdict(&batches, Some(&reply(vec![unfiltered])), 4)
        else {
            panic!("an unfiltered DELETE must ask");
        };
        assert_eq!(
            (found[0].line, found[0].target.as_deref()),
            (4, Some("[t]"))
        );
        // No reply, a failed reply or a syntax error: nothing is proven, so it asks.
        assert_eq!(verdict(&batches, None, 0), Verdict::Unchecked(None));
        let failed = Reply {
            error: Some("The driver stopped.".into()),
            ..Default::default()
        };
        assert_eq!(
            verdict(&batches, Some(&failed), 0),
            Verdict::Unchecked(Some("The driver stopped.".into()))
        );
        let mut syntax = problem(SYNTAX, 0, 1, 1);
        syntax.detail = Some("Incorrect syntax.".into());
        assert_eq!(
            verdict(&batches, Some(&reply(vec![syntax])), 0),
            Verdict::Unchecked(Some("Incorrect syntax.".into()))
        );
        // An UPDATE inside CREATE PROCEDURE is marked in the editor but runs later.
        let mut later = problem("SQL001", 1, 1, 1);
        later.deferred = true;
        assert_eq!(
            verdict(&batches, Some(&reply(vec![later])), 0),
            Verdict::Pass
        );
        // A finding for a batch that was never sent proves nothing either.
        assert!(matches!(
            verdict(&batches, Some(&reply(vec![problem("SQL001", 9, 1, 1)])), 0),
            Verdict::Unchecked(_)
        ));
    }

    #[test]
    fn rule_switches_round_trip_as_ids_and_ignore_unknown_ones() {
        let mut rules = Rules::default();
        assert!(rules.is_empty() && rules.enabled("SQL005"));
        rules.toggle("SQL005");
        rules.toggle("SQL008");
        rules.toggle("SQL999");
        assert!(!rules.enabled("SQL005") && !rules.enabled("SQL008") && rules.enabled("SQL001"));
        // A syntax error always shows.
        rules.toggle(SYNTAX);
        assert!(rules.enabled(SYNTAX));
        let json = serde_json::to_string(&rules).unwrap();
        assert_eq!(json, r#"["SQL005","SQL008"]"#);
        let back: Rules = serde_json::from_str(r#"["SQL008","SQL005","SQL123"]"#).unwrap();
        assert_eq!(back, rules);
        rules.toggle("SQL005");
        assert!(rules.enabled("SQL005"));
    }
}
