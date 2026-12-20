use sql_studio::db::Grid;
use std::collections::HashSet;

/// One immutable snapshot for drawing visible lines and copying the exact same JSON.
pub struct JsonView {
    pub text: String,
    starts: Vec<usize>,
    pub width: usize,
}

impl JsonView {
    pub fn from_grid(grid: &Grid) -> Option<Self> {
        // Preserve column order. A join can legitimately return several columns named "id".
        let mut used = HashSet::new();
        let mut keys = Vec::with_capacity(grid.columns.len());
        for name in &grid.columns {
            let mut key = name.clone();
            let mut n = 2;
            while !used.insert(key.clone()) {
                key = format!("{name}_{n}");
                n += 1;
            }
            keys.push(serde_json::to_string(&key).ok()?);
        }

        let mut text = String::from("[");
        for (index, row) in grid.rows.iter().enumerate() {
            if index != 0 {
                text.push(',');
            }
            text.push_str("\n  {");
            let kinds = grid.kinds.get(index).map_or(&[][..], |s| s.as_bytes());
            for (i, key) in keys.iter().enumerate() {
                // Long column names repeat per row. Bound the expanded view as well as the grid.
                if text.len() + key.len() > 32 * 1024 * 1024 {
                    return None;
                }
                if i != 0 {
                    text.push(',');
                }
                text.push_str("\n    ");
                text.push_str(key);
                text.push_str(": ");
                let value = row.get(i).and_then(Option::as_deref);
                match (value, kinds.get(i)) {
                    (None, _) => text.push_str("null"),
                    (Some("True" | "true"), Some(b'b')) => text.push_str("true"),
                    (Some("False" | "false"), Some(b'b')) => text.push_str("false"),
                    // Keep SQL decimals and large integers in their original precision.
                    (Some(n), Some(b'n'))
                        if serde_json::from_str::<serde_json::Number>(n).is_ok() =>
                    {
                        text.push_str(n)
                    }
                    (Some(value), _) => text.push_str(&serde_json::to_string(value).ok()?),
                }
            }
            text.push_str("\n  }");
        }
        if !grid.rows.is_empty() {
            text.push('\n');
        }
        text.push(']');
        if text.len() > 32 * 1024 * 1024 {
            return None;
        }
        let mut starts = vec![0];
        let mut width = 0;
        for line in text.split_inclusive('\n') {
            width = width.max(line.trim_end_matches('\n').chars().count());
            starts.push(starts.last()? + line.len());
        }
        Some(Self {
            text,
            starts,
            width,
        })
    }

    pub fn len(&self) -> usize {
        self.starts.len() - 1
    }
    pub fn line(&self, i: usize) -> &str {
        self.text[self.starts[i]..self.starts[i + 1]].trim_end_matches('\n')
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_columns_mixed_sql_types_and_escapes() {
        let grid = Grid {
            columns: ["id", "id", "id_2", "active", "city\"", "price", "note"]
                .map(String::from)
                .into(),
            rows: vec![vec![
                Some("0012".into()),
                Some("12".into()),
                None,
                Some("True".into()),
                Some("León\n\"\\xyz".into()),
                Some("98765432109876543210.0100".into()),
                Some("null".into()),
            ]],
            kinds: vec!["snsbsns".into()],
            truncated: false,
        };
        let view = JsonView::from_grid(&grid).unwrap();
        let json: serde_json::Value = serde_json::from_str(&view.text).unwrap();
        let row = &json[0];
        assert_eq!(row["id"], "0012");
        assert_eq!(row["id_2"], 12);
        assert!(row["id_2_2"].is_null());
        assert_eq!(row["active"], true);
        assert_eq!(row["city\""], "León\n\"\\xyz");
        assert!(view.text.contains("98765432109876543210.0100"));
        assert_eq!(row["note"], "null");
        assert_eq!(
            (0..view.len())
                .map(|i| view.line(i))
                .collect::<Vec<_>>()
                .join("\n"),
            view.text
        );
        let empty = Grid {
            rows: vec![],
            ..grid
        };
        assert_eq!(JsonView::from_grid(&empty).unwrap().text, "[]");
    }

    #[test]
    fn the_shared_export_vector_is_exactly_what_copy_json_writes() {
        // The driver's JSON export writes the same text for the same cells.
        let v: serde_json::Value =
            serde_json::from_str(include_str!("../driver/export-vector.json")).unwrap();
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
        assert_eq!(
            JsonView::from_grid(&grid).unwrap().text,
            v["json"].as_str().unwrap()
        );
    }
}
