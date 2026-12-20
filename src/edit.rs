//! Safe data editing in the result grid. The driver says which result sets
//! come from one table with a key; this module keeps the pending edits apart
//! from the loaded rows, which never change, and turns them into the changes
//! the driver applies in one transaction. Statements here are only for
//! review: the driver builds the executed ones from the same values, with a
//! parameter for every value.
use crate::{db::Grid, preferences::Translate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A column of an editable result set, from the table's own metadata.
#[derive(Clone, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditColumn {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub max_length: i32,
    pub precision: u8,
    pub scale: u8,
    pub nullable: bool,
    pub key: bool,
    /// SET and INSERT may give it a value: not identity, computed, rowversion or generated.
    pub writable: bool,
    /// An optimistic check may compare it with the loaded value.
    pub comparable: bool,
}

/// The table behind a result set, with one entry per result column.
#[derive(Clone, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditSource {
    pub database: String,
    pub schema: String,
    pub table: String,
    #[serde(default)]
    pub temporary: bool,
    pub columns: Vec<Option<EditColumn>>,
}

/// The change that rolled back an apply, and how many rows it matched.
/// `affected` is -1 when the statement failed.
#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub change: usize,
    pub row: usize,
    pub affected: i64,
}

#[derive(Clone, Serialize, Debug, PartialEq, Eq)]
pub struct EditValue {
    pub column: String,
    pub value: Option<String>,
}

/// One change for the driver: `update`, `insert` or `delete`.
#[derive(Clone, Serialize, Debug, PartialEq, Eq)]
pub struct EditChange {
    pub kind: &'static str,
    /// The grid row: a loaded row's index, or the loaded count plus the new row's index.
    pub row: usize,
    pub key: Vec<EditValue>,
    pub set: Vec<EditValue>,
    pub check: Vec<EditValue>,
}

/// A row of the grid while editing: loaded from the server, or added.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Row {
    Loaded(usize),
    New(usize),
}

pub fn quote(name: &str) -> String {
    format!("[{}]", name.replace(']', "]]"))
}

impl EditSource {
    /// `[schema].[table]`, or `[#table]` for a temporary table.
    pub fn target(&self) -> String {
        if self.temporary {
            quote(&self.table)
        } else {
            format!("{}.{}", quote(&self.schema), quote(&self.table))
        }
    }

    pub fn column(&self, col: usize) -> Option<&EditColumn> {
        self.columns.get(col).and_then(Option::as_ref)
    }

    /// The source describes this grid and its key is in it.
    pub fn fits(&self, grid: &Grid) -> bool {
        self.columns.len() == grid.columns.len() && self.columns.iter().flatten().any(|c| c.key)
    }

    /// Whether the user may type in this cell. Keys of loaded rows, identity,
    /// computed and rowversion columns and shortened values stay read-only.
    pub fn editable(&self, grid: &Grid, row: Row, col: usize) -> bool {
        let Some(c) = self.column(col).filter(|c| c.writable) else {
            return false;
        };
        match row {
            Row::New(_) => true,
            Row::Loaded(i) => !c.key && i < grid.rows.len() && !shortened(grid, i, col),
        }
    }
}

/// A cell the driver shortened: the grid does not hold its stored value.
pub fn shortened(grid: &Grid, row: usize, col: usize) -> bool {
    crate::grid::kind(grid, row, col) == b't'
}

/// Pending edits over one loaded result set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pending {
    updates: BTreeMap<usize, BTreeMap<usize, Option<String>>>,
    deletes: BTreeSet<usize>,
    inserts: Vec<BTreeMap<usize, Option<String>>>,
}

impl Pending {
    pub fn is_empty(&self) -> bool {
        self.updates.is_empty() && self.deletes.is_empty() && self.inserts.is_empty()
    }

    /// New rows, shown after the loaded ones.
    pub fn added(&self) -> usize {
        self.inserts.len()
    }

    pub fn deleted(&self, row: usize) -> bool {
        self.deletes.contains(&row)
    }

    /// The pending value of a cell, if it has one. `Some(None)` is NULL.
    pub fn value(&self, row: Row, col: usize) -> Option<Option<&str>> {
        let cells = match row {
            Row::Loaded(i) => self.updates.get(&i)?,
            Row::New(i) => self.inserts.get(i)?,
        };
        cells.get(&col).map(Option::as_deref)
    }

    /// Sets a cell. Setting a loaded cell back to its loaded value drops the edit.
    /// Returns false when the cell can't be edited.
    pub fn set(
        &mut self,
        source: &EditSource,
        grid: &Grid,
        row: Row,
        col: usize,
        value: Option<String>,
    ) -> bool {
        if !source.editable(grid, row, col) {
            return false;
        }
        match row {
            Row::Loaded(i) => {
                if self.deletes.contains(&i) {
                    return false;
                }
                let loaded = grid.rows[i].get(col).cloned().flatten();
                let cells = self.updates.entry(i).or_default();
                if loaded == value {
                    cells.remove(&col);
                } else {
                    cells.insert(col, value);
                }
                if cells.is_empty() {
                    self.updates.remove(&i);
                }
            }
            Row::New(i) => match self.inserts.get_mut(i) {
                Some(cells) => {
                    cells.insert(col, value);
                }
                None => return false,
            },
        }
        true
    }

    /// Marks a loaded row for deletion, or clears the mark.
    pub fn toggle_delete(&mut self, row: usize) {
        if !self.deletes.remove(&row) {
            self.deletes.insert(row);
        }
    }

    /// Adds an empty row and returns its index among the new rows.
    pub fn insert(&mut self) -> usize {
        self.inserts.push(BTreeMap::new());
        self.inserts.len() - 1
    }

    pub fn revert_cell(&mut self, row: Row, col: usize) {
        match row {
            Row::Loaded(i) => {
                if let Some(cells) = self.updates.get_mut(&i) {
                    cells.remove(&col);
                    if cells.is_empty() {
                        self.updates.remove(&i);
                    }
                }
            }
            Row::New(i) => {
                if let Some(cells) = self.inserts.get_mut(i) {
                    cells.remove(&col);
                }
            }
        }
    }

    /// Drops a loaded row's edits and deletion mark, or removes a new row.
    pub fn revert_row(&mut self, row: Row) {
        match row {
            Row::Loaded(i) => {
                self.updates.remove(&i);
                self.deletes.remove(&i);
            }
            Row::New(i) if i < self.inserts.len() => {
                self.inserts.remove(i);
            }
            Row::New(_) => {}
        }
    }

    pub fn revert_all(&mut self) {
        *self = Self::default();
    }

    /// How many statements Apply would run.
    pub fn count(&self) -> usize {
        self.deletes.len()
            + self
                .updates
                .keys()
                .filter(|i| !self.deletes.contains(i))
                .count()
            + self.inserts.len()
    }

    /// The changes in the order they run: deletes, updates, then inserts.
    pub fn changes(&self, source: &EditSource, grid: &Grid) -> Vec<EditChange> {
        let named = |cols: &mut dyn Iterator<Item = (usize, Option<String>)>| -> Vec<EditValue> {
            cols.filter_map(|(col, value)| {
                Some(EditValue {
                    column: source.column(col)?.name.clone(),
                    value,
                })
            })
            .collect()
        };
        let loaded = |row: usize, col: usize| {
            grid.rows
                .get(row)
                .and_then(|r| r.get(col))
                .cloned()
                .flatten()
        };
        let key = |row: usize| {
            named(
                &mut (0..source.columns.len())
                    .filter(|&c| source.column(c).is_some_and(|c| c.key))
                    .map(|c| (c, loaded(row, c))),
            )
        };
        let mut changes = Vec::with_capacity(self.count());
        for &row in &self.deletes {
            // Every loaded value the grid holds exactly must still be there.
            let check = (0..source.columns.len()).filter(|&c| {
                source.column(c).is_some_and(|c| c.comparable && !c.key) && !shortened(grid, row, c)
            });
            changes.push(EditChange {
                kind: "delete",
                row,
                key: key(row),
                set: vec![],
                check: named(&mut check.map(|c| (c, loaded(row, c)))),
            });
        }
        for (&row, cells) in &self.updates {
            if self.deletes.contains(&row) {
                continue;
            }
            changes.push(EditChange {
                kind: "update",
                row,
                key: key(row),
                set: named(&mut cells.iter().map(|(&c, v)| (c, v.clone()))),
                check: named(&mut cells.keys().map(|&c| (c, loaded(row, c)))),
            });
        }
        for (i, cells) in self.inserts.iter().enumerate() {
            changes.push(EditChange {
                kind: "insert",
                row: grid.rows.len() + i,
                key: vec![],
                set: named(&mut cells.iter().map(|(&c, v)| (c, v.clone()))),
                check: vec![],
            });
        }
        changes
    }
}

/// A statement for review, with its parameters as literals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    pub row: usize,
    pub text: String,
    pub parameters: String,
}

/// How a value reads in review: never part of executed SQL.
pub fn literal(column: &EditColumn, value: Option<&str>) -> String {
    let Some(value) = value else {
        return "NULL".into();
    };
    let quoted = || format!("'{}'", value.replace('\'', "''"));
    match column.kind.to_ascii_lowercase().as_str() {
        "nchar" | "nvarchar" => format!("N{}", quoted()),
        "char" | "varchar" | "date" | "datetime" | "datetime2" | "smalldatetime"
        | "datetimeoffset" | "time" | "uniqueidentifier" => quoted(),
        _ => value.into(),
    }
}

/// The statements the driver will run for these changes, for review. The
/// text and the parameter names match the driver's, which builds the
/// executed statements from the same changes.
pub fn statements(source: &EditSource, changes: &[EditChange]) -> Vec<Statement> {
    let target = source.target();
    let column = |name: &str| source.columns.iter().flatten().find(|c| c.name == name);
    changes
        .iter()
        .map(|change| {
            let mut parameters: Vec<String> = vec![];
            let mut counts = [0usize; 3];
            let mut add = |prefix: usize, v: &EditValue| {
                counts[prefix] += 1;
                let name = format!("@{}{}", ["v", "k", "o"][prefix], counts[prefix]);
                let shown = column(&v.column).map_or_else(
                    || v.value.clone().unwrap_or_else(|| "NULL".into()),
                    |c| literal(c, v.value.as_deref()),
                );
                parameters.push(format!("{name} = {shown}"));
                name
            };
            let where_ = |add: &mut dyn FnMut(usize, &EditValue) -> String| {
                let mut terms: Vec<String> = vec![];
                for k in &change.key {
                    terms.push(format!("{} = {}", quote(&k.column), add(1, k)));
                }
                for o in &change.check {
                    terms.push(match o.value {
                        None => format!("{} IS NULL", quote(&o.column)),
                        Some(_) => format!("{} = {}", quote(&o.column), add(2, o)),
                    });
                }
                terms.join(" AND ")
            };
            let text = match change.kind {
                "update" => {
                    let set: Vec<String> = change
                        .set
                        .iter()
                        .map(|s| format!("{} = {}", quote(&s.column), add(0, s)))
                        .collect();
                    format!(
                        "UPDATE {target} SET {} WHERE {};",
                        set.join(", "),
                        where_(&mut add)
                    )
                }
                "delete" => format!("DELETE FROM {target} WHERE {};", where_(&mut add)),
                _ if change.set.is_empty() => format!("INSERT INTO {target} DEFAULT VALUES;"),
                _ => {
                    let names: Vec<String> = change.set.iter().map(|s| quote(&s.column)).collect();
                    let values: Vec<String> = change.set.iter().map(|s| add(0, s)).collect();
                    format!(
                        "INSERT INTO {target} ({}) VALUES ({});",
                        names.join(", "),
                        values.join(", ")
                    )
                }
            };
            Statement {
                row: change.row,
                text,
                parameters: parameters.join(", "),
            }
        })
        .collect()
}

/// The readable change script for the query history.
pub fn script(source: &EditSource, statements: &[Statement], t: Translate) -> String {
    let target = source.target();
    let mut text = if statements.len() == 1 {
        format!(
            "-- {} · {target} · {}\n",
            t("Edit data", "Editar datos"),
            t("1 change in one transaction", "1 cambio en una transacción")
        )
    } else {
        format!(
            "-- {} · {target} · {} {}\n",
            t("Edit data", "Editar datos"),
            statements.len(),
            t("changes in one transaction", "cambios en una transacción")
        )
    };
    for s in statements {
        text.push_str(&s.text);
        text.push('\n');
        if !s.parameters.is_empty() {
            text.push_str("--   ");
            text.push_str(&s.parameters);
            text.push('\n');
        }
    }
    text.trim_end_matches('\n').into()
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// `YYYY-MM-DD`.
fn date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && digits(&text[..4])
        && digits(&text[5..7])
        && digits(&text[8..])
        && (1..=12).contains(&text[5..7].parse::<u8>().unwrap_or(0))
        && (1..=31).contains(&text[8..].parse::<u8>().unwrap_or(0))
}

/// `hh:mm`, `hh:mm:ss` or `hh:mm:ss.fffffff`.
fn time(text: &str) -> bool {
    let (clock, fraction) = text.split_once('.').unwrap_or((text, "0"));
    let parts: Vec<&str> = clock.split(':').collect();
    (2..=3).contains(&parts.len())
        && parts.iter().all(|p| p.len() == 2 && digits(p))
        && parts[0].parse::<u8>().is_ok_and(|h| h < 24)
        && parts[1..]
            .iter()
            .all(|p| p.parse::<u8>().is_ok_and(|v| v < 60))
        && digits(fraction)
        && fraction.len() <= 7
}

/// Checks typed text against the column's type and returns it as the driver
/// reads it, or a message for the status bar.
pub fn normalize(column: &EditColumn, text: &str, t: Translate) -> Result<String, String> {
    let kind = column.kind.to_ascii_lowercase();
    let trimmed = text.trim();
    let integer = |min: i128, max: i128| {
        trimmed
            .parse::<i128>()
            .ok()
            .filter(|v| (min..=max).contains(v))
            .map(|v| v.to_string())
            .ok_or_else(|| {
                format!(
                    "{} {min} {} {max}.",
                    t("Enter a whole number from", "Escribe un número entero de"),
                    t("to", "a")
                )
            })
    };
    let decimal = |whole: usize, fraction: usize| {
        let unsigned = trimmed.strip_prefix(['-', '+']).unwrap_or(trimmed);
        let (int, frac) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        let int = int.trim_start_matches('0');
        let valid = (digits(int) || int.is_empty())
            && (frac.is_empty() || digits(frac))
            && !(int.is_empty() && frac.is_empty() && !unsigned.starts_with('0'))
            && int.len() <= whole
            && frac.len() <= fraction;
        if valid {
            Ok(trimmed.to_owned())
        } else {
            Err(format!(
                "{} {whole} {} {fraction} {}",
                t("Enter a number with up to", "Escribe un número con hasta"),
                t("digits before the point and", "dígitos antes del punto y"),
                t("after it.", "después.")
            ))
        }
    };
    match kind.as_str() {
        "tinyint" => integer(0, 255),
        "smallint" => integer(-32_768, 32_767),
        "int" => integer(i32::MIN.into(), i32::MAX.into()),
        "bigint" => integer(i64::MIN.into(), i64::MAX.into()),
        "bit" => match trimmed.to_ascii_lowercase().as_str() {
            "true" | "1" => Ok("True".into()),
            "false" | "0" => Ok("False".into()),
            _ => Err(t("Enter true or false.", "Escribe true o false.").into()),
        },
        "decimal" | "numeric" => decimal(
            usize::from(column.precision.saturating_sub(column.scale)),
            column.scale.into(),
        ),
        "money" => decimal(15, 4),
        "smallmoney" => decimal(6, 4),
        "float" | "real" => trimmed
            .parse::<f64>()
            .ok()
            .filter(|v| {
                v.is_finite()
                    && !trimmed.is_empty()
                    && trimmed
                        .bytes()
                        .all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b))
            })
            .map(|_| trimmed.to_owned())
            .ok_or_else(|| {
                t(
                    "Enter a number, such as 1.5 or 2E-3.",
                    "Escribe un número, como 1.5 o 2E-3.",
                )
                .into()
            }),
        "date" => date(trimmed).then(|| trimmed.to_owned()).ok_or_else(|| {
            t(
                "Enter a date as YYYY-MM-DD.",
                "Escribe una fecha como AAAA-MM-DD.",
            )
            .into()
        }),
        "datetime" | "datetime2" | "smalldatetime" => {
            let (day, clock) = trimmed.split_once([' ', 'T']).unwrap_or((trimmed, "00:00"));
            (date(day) && time(clock))
                .then(|| trimmed.to_owned())
                .ok_or_else(|| {
                    t(
                        "Enter a date and time as YYYY-MM-DD hh:mm:ss.",
                        "Escribe una fecha y hora como AAAA-MM-DD hh:mm:ss.",
                    )
                    .into()
                })
        }
        "time" => time(trimmed).then(|| trimmed.to_owned()).ok_or_else(|| {
            t(
                "Enter a time as hh:mm:ss.",
                "Escribe una hora como hh:mm:ss.",
            )
            .into()
        }),
        "datetimeoffset" => (trimmed.len() >= 16 && date(&trimmed[..10]))
            .then(|| trimmed.to_owned())
            .ok_or_else(|| {
                t(
                    "Enter a date, time and offset as YYYY-MM-DD hh:mm:ss +hh:mm.",
                    "Escribe fecha, hora y desfase como AAAA-MM-DD hh:mm:ss +hh:mm.",
                )
                .into()
            }),
        "uniqueidentifier" => {
            let groups: Vec<&str> = trimmed.split('-').collect();
            let shape = groups.iter().map(|g| g.len()).collect::<Vec<_>>() == [8, 4, 4, 4, 12];
            (shape
                && groups
                    .iter()
                    .all(|g| g.bytes().all(|b| b.is_ascii_hexdigit())))
            .then(|| trimmed.to_owned())
            .ok_or_else(|| {
                t(
                    "Enter a GUID such as 3f2504e0-4f89-11d3-9a0c-0305e82c3301.",
                    "Escribe un GUID como 3f2504e0-4f89-11d3-9a0c-0305e82c3301.",
                )
                .into()
            })
        }
        "binary" | "varbinary" => {
            let hex = trimmed
                .strip_prefix("0x")
                .or_else(|| trimmed.strip_prefix("0X"))
                .unwrap_or("?");
            let bytes = hex.len() / 2;
            (hex.len().is_multiple_of(2)
                && hex.bytes().all(|b| b.is_ascii_hexdigit())
                && (column.max_length < 0 || bytes <= column.max_length as usize))
                .then(|| trimmed.to_owned())
                .ok_or_else(|| {
                    format!(
                        "{} {}",
                        t(
                            "Enter bytes as 0x followed by hex digits, up to",
                            "Escribe bytes como 0x seguido de dígitos hexadecimales, hasta"
                        ),
                        if column.max_length < 0 {
                            "2 GB".to_owned()
                        } else {
                            format!("{} bytes.", column.max_length)
                        }
                    )
                })
        }
        _ => {
            let limit = match kind.as_str() {
                _ if column.max_length < 0 => usize::MAX,
                "nchar" | "nvarchar" => column.max_length as usize / 2,
                _ => column.max_length as usize,
            };
            (text.chars().count() <= limit)
                .then(|| text.to_owned())
                .ok_or_else(|| {
                    format!(
                        "{} {limit} {}",
                        t("Enter up to", "Escribe hasta"),
                        t("characters.", "caracteres.")
                    )
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::Language;

    fn column(name: &str, kind: &str, key: bool, writable: bool) -> EditColumn {
        EditColumn {
            name: name.into(),
            kind: kind.into(),
            max_length: match kind {
                "int" => 4,
                "nvarchar" => 40,
                _ => 10,
            },
            precision: if kind == "int" { 10 } else { 0 },
            scale: 0,
            nullable: !key,
            key,
            writable,
            comparable: true,
        }
    }

    /// `[dbo].[Or]]ders]`: Id key, `a]b` nvarchar, Code varchar, Seq identity, a computed column
    /// left out of the source.
    fn fixture() -> (EditSource, Grid) {
        let source = EditSource {
            database: "Sales".into(),
            schema: "dbo".into(),
            table: "Or]ders".into(),
            temporary: false,
            columns: vec![
                Some(column("Id", "int", true, true)),
                Some(column("a]b", "nvarchar", false, true)),
                Some(column("Code", "varchar", false, true)),
                Some(column("Seq", "int", false, false)),
                None,
            ],
        };
        let grid = Grid {
            columns: ["Id", "a]b", "Code", "Seq", "Total"]
                .map(String::from)
                .into(),
            rows: vec![
                vec![
                    Some("1".into()),
                    Some("O'Brien".into()),
                    Some("A".into()),
                    Some("10".into()),
                    Some("2".into()),
                ],
                vec![
                    Some("2".into()),
                    None,
                    Some("B'".into()),
                    Some("11".into()),
                    None,
                ],
                vec![
                    Some("3".into()),
                    Some("long…".into()),
                    Some("C".into()),
                    Some("12".into()),
                    None,
                ],
            ],
            kinds: vec!["nssns".into(), "nssnn".into(), "ntsnn".into()],
            truncated: false,
        };
        (source, grid)
    }

    #[test]
    fn only_writable_cells_that_hold_their_stored_value_are_editable() {
        let (source, grid) = fixture();
        assert!(source.fits(&grid));
        assert_eq!(source.target(), "[dbo].[Or]]ders]");
        let editable = |row, col| source.editable(&grid, row, col);
        assert!(editable(Row::Loaded(0), 1) && editable(Row::Loaded(0), 2));
        // The key of a loaded row, an identity column and an expression stay read-only.
        assert!(!editable(Row::Loaded(0), 0) && !editable(Row::Loaded(0), 3));
        assert!(!editable(Row::Loaded(0), 4) && !editable(Row::Loaded(0), 9));
        // A shortened value is not the stored one.
        assert!(!editable(Row::Loaded(2), 1) && editable(Row::Loaded(2), 2));
        // A new row may set its key, never an identity or an expression.
        assert!(editable(Row::New(0), 0) && !editable(Row::New(0), 3) && !editable(Row::New(0), 4));
        // A source without a key, or for other columns, does not fit.
        let mut keyless = source.clone();
        keyless.columns[0] = Some(column("Id", "int", false, true));
        assert!(!keyless.fits(&grid));
        let mut short = source.clone();
        short.columns.pop();
        assert!(!short.fits(&grid));
        let temp = EditSource {
            temporary: true,
            table: "#Cust]omers".into(),
            ..source.clone()
        };
        assert_eq!(temp.target(), "[#Cust]]omers]");
    }

    #[test]
    fn pending_edits_never_touch_the_loaded_rows_and_revert_cleanly() {
        let (source, grid) = fixture();
        let loaded = grid.rows.clone();
        let mut p = Pending::default();
        assert!(p.set(&source, &grid, Row::Loaded(0), 1, Some("Smith".into())));
        assert!(
            !p.set(&source, &grid, Row::Loaded(0), 0, Some("9".into())),
            "a key"
        );
        assert!(
            !p.set(&source, &grid, Row::Loaded(2), 1, Some("x".into())),
            "shortened"
        );
        assert_eq!(p.value(Row::Loaded(0), 1), Some(Some("Smith")));
        // Back to the loaded value: nothing pending.
        assert!(p.set(&source, &grid, Row::Loaded(0), 1, Some("O'Brien".into())));
        assert!(p.is_empty());
        p.set(&source, &grid, Row::Loaded(1), 1, None);
        assert!(p.is_empty(), "NULL was already NULL");
        p.set(&source, &grid, Row::Loaded(1), 1, Some("Ann".into()));
        p.set(&source, &grid, Row::Loaded(1), 2, None);
        p.revert_cell(Row::Loaded(1), 1);
        assert_eq!(p.value(Row::Loaded(1), 1), None);
        assert_eq!(p.value(Row::Loaded(1), 2), Some(None));
        p.toggle_delete(0);
        assert!(p.deleted(0));
        // A row marked for deletion can't be edited until the mark is cleared.
        assert!(!p.set(&source, &grid, Row::Loaded(0), 2, Some("Z".into())));
        let new = p.insert();
        assert!(p.set(&source, &grid, Row::New(new), 0, Some("4".into())));
        assert_eq!(p.added(), 1);
        p.revert_row(Row::Loaded(1));
        p.revert_row(Row::New(new));
        assert_eq!(p.added(), 0);
        assert!(p.deleted(0) && !p.is_empty());
        p.revert_all();
        assert!(p.is_empty());
        assert_eq!(grid.rows, loaded);
    }

    #[test]
    fn changes_name_the_key_and_check_the_loaded_values() {
        let (source, grid) = fixture();
        let mut p = Pending::default();
        p.set(&source, &grid, Row::Loaded(1), 1, Some("Ann".into()));
        p.set(&source, &grid, Row::Loaded(1), 2, None);
        p.toggle_delete(0);
        let new = p.insert();
        p.set(&source, &grid, Row::New(new), 0, Some("4".into()));
        p.set(&source, &grid, Row::New(new), 1, Some("It's".into()));
        let value = |column: &str, value: Option<&str>| EditValue {
            column: column.into(),
            value: value.map(str::to_owned),
        };
        assert_eq!(
            p.changes(&source, &grid),
            [
                // Deletes check every comparable loaded column.
                EditChange {
                    kind: "delete",
                    row: 0,
                    key: vec![value("Id", Some("1"))],
                    set: vec![],
                    check: vec![
                        value("a]b", Some("O'Brien")),
                        value("Code", Some("A")),
                        value("Seq", Some("10")),
                    ],
                },
                // Updates check the columns they change, NULL included.
                EditChange {
                    kind: "update",
                    row: 1,
                    key: vec![value("Id", Some("2"))],
                    set: vec![value("a]b", Some("Ann")), value("Code", None)],
                    check: vec![value("a]b", None), value("Code", Some("B'"))],
                },
                EditChange {
                    kind: "insert",
                    row: 3,
                    key: vec![],
                    set: vec![value("Id", Some("4")), value("a]b", Some("It's"))],
                    check: vec![],
                },
            ]
        );
        // A shortened value is never compared, because the grid lacks it.
        let mut q = Pending::default();
        q.toggle_delete(2);
        let changes = q.changes(&source, &grid);
        assert!(changes[0].check.iter().all(|v| v.column != "a]b"));
    }

    #[test]
    fn statements_quote_hostile_names_and_keep_values_out_of_the_sql() {
        let (source, grid) = fixture();
        let mut p = Pending::default();
        p.set(
            &source,
            &grid,
            Row::Loaded(1),
            1,
            Some("O'Neil]; DROP TABLE x;--".into()),
        );
        p.set(&source, &grid, Row::Loaded(1), 2, None);
        p.toggle_delete(0);
        p.insert();
        let changes = p.changes(&source, &grid);
        let s = statements(&source, &changes);
        assert_eq!(
            s.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(),
            [
                "DELETE FROM [dbo].[Or]]ders] WHERE [Id] = @k1 AND [a]]b] = @o1 AND [Code] = @o2 AND [Seq] = @o3;",
                "UPDATE [dbo].[Or]]ders] SET [a]]b] = @v1, [Code] = @v2 WHERE [Id] = @k1 AND [a]]b] IS NULL AND [Code] = @o1;",
                "INSERT INTO [dbo].[Or]]ders] DEFAULT VALUES;",
            ]
        );
        assert_eq!(
            s[1].parameters,
            "@v1 = N'O''Neil]; DROP TABLE x;--', @v2 = NULL, @k1 = 2, @o1 = 'B'''"
        );
        assert_eq!(
            s[0].parameters,
            "@k1 = 1, @o1 = N'O''Brien', @o2 = 'A', @o3 = 10"
        );
        assert!(
            s.iter()
                .all(|s| !s.text.contains("O'Neil") && !s.text.contains("Brien"))
        );
        // The same text the driver writes to the query history.
        let text = script(&source, &s[1..2], Language::En.translator());
        assert_eq!(
            text,
            "-- Edit data · [dbo].[Or]]ders] · 1 change in one transaction\n\
             UPDATE [dbo].[Or]]ders] SET [a]]b] = @v1, [Code] = @v2 WHERE [Id] = @k1 AND [a]]b] IS NULL AND [Code] = @o1;\n\
             --   @v1 = N'O''Neil]; DROP TABLE x;--', @v2 = NULL, @k1 = 2, @o1 = 'B'''"
        );
        assert!(
            script(&source, &s, Language::Es.translator())
                .starts_with("-- Editar datos · [dbo].[Or]]ders] · 3 cambios en una transacción\n")
        );
    }

    #[test]
    fn typed_values_follow_the_column_type() {
        let t = Language::En.translator();
        let typed = |kind: &str, precision: u8, scale: u8, max_length: i32| EditColumn {
            precision,
            scale,
            max_length,
            ..column("c", kind, false, true)
        };
        let ok = |c: &EditColumn, text: &str| normalize(c, text, t);
        assert_eq!(ok(&typed("int", 10, 0, 4), " 42 "), Ok("42".into()));
        assert!(ok(&typed("tinyint", 3, 0, 1), "256").is_err());
        assert!(ok(&typed("int", 10, 0, 4), "4.5").is_err());
        assert_eq!(ok(&typed("bit", 1, 0, 1), "TRUE"), Ok("True".into()));
        assert_eq!(ok(&typed("bit", 1, 0, 1), "0"), Ok("False".into()));
        assert!(ok(&typed("bit", 1, 0, 1), "yes").is_err());
        let money = typed("decimal", 5, 2, 9);
        assert_eq!(ok(&money, "-123.4"), Ok("-123.4".into()));
        assert!(ok(&money, "1234.5").is_err() && ok(&money, "1.234").is_err());
        assert_eq!(
            ok(&typed("date", 10, 0, 3), "2026-12-20"),
            Ok("2026-12-20".into())
        );
        assert!(ok(&typed("date", 10, 0, 3), "20/12/2026").is_err());
        assert_eq!(
            ok(&typed("datetime2", 27, 7, 8), "2026-12-20 10:30"),
            Ok("2026-12-20 10:30".into())
        );
        assert!(ok(&typed("uniqueidentifier", 0, 0, 16), "not-a-guid").is_err());
        assert!(ok(&typed("varbinary", 0, 0, 2), "0x0A0B0C").is_err());
        assert_eq!(
            ok(&typed("varbinary", 0, 0, 2), "0x0a0B"),
            Ok("0x0a0B".into())
        );
        // Text keeps its spaces; a length limit counts characters.
        assert_eq!(ok(&typed("nvarchar", 0, 0, 8), " ab "), Ok(" ab ".into()));
        assert!(ok(&typed("nvarchar", 0, 0, 8), "abcde").is_err());
        assert!(ok(&typed("nvarchar", 0, 0, -1), &"x".repeat(9000)).is_ok());
        assert_eq!(literal(&typed("nchar", 0, 0, 8), Some("it's")), "N'it''s'");
        assert_eq!(literal(&typed("float", 53, 0, 8), Some("1.5")), "1.5");
        assert_eq!(literal(&typed("date", 10, 0, 3), None), "NULL");
    }
}
