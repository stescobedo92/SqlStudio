//! Compare plans: a pinned baseline against the current plan, statement by
//! statement. Operators are aligned by their position in the tree and their
//! physical operator. Everything here works on plans already in memory and
//! never runs anything.
use super::*;

/// How an aligned operator or statement differs from the baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Same,
    /// The same place in the tree holds another operator, object or index.
    Changed,
    /// Only in the current plan.
    Added,
    /// Only in the baseline.
    Removed,
}

/// A warning as the comparison counts it, without its numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Flag {
    ImplicitConversion,
    MissingIndex,
    Spill,
    NoJoinPredicate,
    Misestimate,
}

impl Flag {
    pub fn label(self, t: Translate) -> &'static str {
        match self {
            Self::ImplicitConversion => t("Implicit conversion", "Conversión implícita"),
            Self::MissingIndex => t("Missing index", "Índice faltante"),
            Self::Spill => t("Spill to tempdb", "Volcado a tempdb"),
            Self::NoJoinPredicate => t("No join predicate", "Sin predicado de combinación"),
            Self::Misestimate => t("Misestimate", "Estimación errónea"),
        }
    }
}

/// A number in the baseline and in the current plan.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Delta {
    pub before: Option<f64>,
    pub after: Option<f64>,
}

impl Delta {
    pub fn new(before: Option<f64>, after: Option<f64>) -> Self {
        Self { before, after }
    }

    /// After minus before, when both exist.
    pub fn diff(&self) -> Option<f64> {
        Some(self.after? - self.before?)
    }

    /// The change in percent of the baseline. None from zero to something.
    pub fn percent(&self) -> Option<f64> {
        let (before, after) = (self.before?, self.after?);
        if before == 0. {
            return (after == 0.).then_some(0.);
        }
        Some((after - before) / before * 100.)
    }
}

/// Totals of one side: the estimated cost of every statement and, when the
/// run had I/O and time statistics on, its elapsed time and logical reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Totals {
    pub cost: Option<f64>,
    pub elapsed_ms: Option<f64>,
    pub cpu_ms: Option<f64>,
    pub logical_reads: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Statement,
    Operator,
}

/// One aligned line of the comparison.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub kind: Kind,
    pub change: Change,
    pub depth: usize,
    pub before: Option<String>,
    pub after: Option<String>,
    /// Object or index, from whichever side has it.
    pub object: String,
    /// Estimated rows over all executions.
    pub estimated: Delta,
    pub actual: Delta,
    /// The operator's own share of its statement's cost, in percent.
    pub cost: Delta,
    /// Estimated subtree cost, or a statement's estimated cost.
    pub subtree: Delta,
    pub added: Vec<Flag>,
    pub removed: Vec<Flag>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Comparison {
    pub before: Totals,
    pub after: Totals,
    pub rows: Vec<Row>,
}

/// The statistics an editor run printed in Messages: STATISTICS TIME's
/// execution times and STATISTICS IO's logical reads, summed.
pub fn statistics(messages: &[String]) -> Totals {
    let mut totals = Totals::default();
    for message in messages {
        if message.contains("Execution Times") {
            if let Some(ms) = number_after(message, "elapsed time = ") {
                *totals.elapsed_ms.get_or_insert(0.) += ms;
            }
            if let Some(ms) = number_after(message, "CPU time = ") {
                *totals.cpu_ms.get_or_insert(0.) += ms;
            }
        }
        let mut rest = message.as_str();
        while let Some(at) = rest.find("logical reads ") {
            // "lob logical reads" counts large values separately.
            let lob = rest[..at].ends_with("lob ");
            rest = &rest[at + "logical reads ".len()..];
            if !lob && let Some(reads) = leading_number(rest) {
                *totals.logical_reads.get_or_insert(0.) += reads;
            }
        }
    }
    totals
}

fn number_after(text: &str, label: &str) -> Option<f64> {
    leading_number(&text[text.find(label)? + label.len()..])
}

fn leading_number(text: &str) -> Option<f64> {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The plan pinned as the baseline. It lives in memory only, without the
/// plan XML, until the user clears it or closes SQL Studio.
#[derive(Clone, Debug, PartialEq)]
pub struct Baseline {
    pub plans: Vec<Plan>,
    pub statistics: Totals,
    pub actual: bool,
    /// The tab it came from and when, for its label.
    pub source: String,
}

impl Baseline {
    pub fn new(plans: &[Plan], messages: &[String], source: String) -> Self {
        let plans: Vec<Plan> = plans
            .iter()
            .map(|p| Plan {
                xml: None,
                ..p.clone()
            })
            .collect();
        Self {
            actual: plans.iter().any(|p| p.actual),
            plans,
            statistics: statistics(messages),
            source,
        }
    }
}

/// The baseline against the current plans and the messages of their run.
pub fn compare(baseline: &Baseline, plans: &[Plan], messages: &[String]) -> Comparison {
    let before: Vec<&Statement> = baseline.plans.iter().flat_map(|p| &p.statements).collect();
    let after: Vec<&Statement> = plans.iter().flat_map(|p| &p.statements).collect();
    let mut rows = Vec::new();
    // Statements align in order: a script that gained a statement shows it as added.
    for i in 0..before.len().max(after.len()) {
        statement(before.get(i).copied(), after.get(i).copied(), &mut rows);
    }
    Comparison {
        before: Totals {
            cost: cost(&before),
            ..baseline.statistics
        },
        after: Totals {
            cost: cost(&after),
            ..statistics(messages)
        },
        rows,
    }
}

/// The estimated cost of every statement on one side.
fn cost(statements: &[&Statement]) -> Option<f64> {
    if statements.is_empty() {
        return None;
    }
    Some(
        statements
            .iter()
            .map(|s| total_cost(s, &own_costs(&s.operators)))
            .sum(),
    )
}

fn statement_flags(s: &Statement) -> Vec<Flag> {
    let mut flags = Vec::new();
    if !s.conversions.is_empty() {
        flags.push(Flag::ImplicitConversion);
    }
    if !s.missing.is_empty() {
        flags.push(Flag::MissingIndex);
    }
    flags
}

fn operator_flags(op: &Operator) -> Vec<Flag> {
    let mut flags: Vec<Flag> = warnings(op)
        .into_iter()
        .map(|w| match w {
            Warning::ImplicitConversion => Flag::ImplicitConversion,
            Warning::MissingIndex => Flag::MissingIndex,
            Warning::Spill => Flag::Spill,
            Warning::NoJoinPredicate => Flag::NoJoinPredicate,
            Warning::Misestimate { .. } => Flag::Misestimate,
        })
        .collect();
    flags.sort();
    flags.dedup();
    flags
}

/// What appeared on the current side and what went away from the baseline.
fn diff(before: &[Flag], after: &[Flag]) -> (Vec<Flag>, Vec<Flag>) {
    (
        after
            .iter()
            .filter(|f| !before.contains(f))
            .copied()
            .collect(),
        before
            .iter()
            .filter(|f| !after.contains(f))
            .copied()
            .collect(),
    )
}

fn statement(before: Option<&Statement>, after: Option<&Statement>, rows: &mut Vec<Row>) {
    let (added, removed) = diff(
        &before.map(statement_flags).unwrap_or_default(),
        &after.map(statement_flags).unwrap_or_default(),
    );
    let change = match (before, after) {
        (Some(_), None) => Change::Removed,
        (None, Some(_)) => Change::Added,
        (Some(b), Some(a)) if b.text == a.text => Change::Same,
        _ => Change::Changed,
    };
    let value = |s: Option<&Statement>, f: fn(&Statement) -> Option<f64>| s.and_then(f);
    rows.push(Row {
        kind: Kind::Statement,
        change,
        depth: 0,
        before: before.map(statement_label),
        after: after.map(statement_label),
        object: String::new(),
        estimated: Delta::new(value(before, |s| s.rows), value(after, |s| s.rows)),
        actual: Delta::default(),
        cost: Delta::default(),
        subtree: Delta::new(value(before, |s| s.cost), value(after, |s| s.cost)),
        added,
        removed,
    });
    let empty = Statement::default();
    let (b, a) = (
        Side::new(before.unwrap_or(&empty)),
        Side::new(after.unwrap_or(&empty)),
    );
    Aligner { b: &b, a: &a, rows }.lists(&b.roots(), &a.roots(), 1);
}

/// One side's operators with what the comparison needs of each.
struct Side<'a> {
    ops: &'a [Operator],
    own: Vec<f64>,
    total: f64,
}

impl<'a> Side<'a> {
    fn new(statement: &'a Statement) -> Self {
        let own = own_costs(&statement.operators);
        let total = total_cost(statement, &own);
        Self {
            ops: &statement.operators,
            own,
            total,
        }
    }

    fn roots(&self) -> Vec<usize> {
        let top = self.ops.iter().map(|o| o.depth).min().unwrap_or(0);
        (0..self.ops.len())
            .filter(|&i| self.ops[i].depth == top)
            .collect()
    }

    fn children(&self, i: usize) -> Vec<usize> {
        let depth = self.ops[i].depth;
        (i + 1..self.ops.len())
            .take_while(|&j| self.ops[j].depth > depth)
            .filter(|&j| self.ops[j].depth == depth + 1)
            .collect()
    }

    /// The operator and everything below it, with each one's depth under it.
    fn subtree(&self, i: usize) -> Vec<(usize, usize)> {
        let depth = self.ops[i].depth;
        std::iter::once((i, 0))
            .chain(
                (i + 1..self.ops.len())
                    .take_while(|&j| self.ops[j].depth > depth)
                    .map(|j| (j, self.ops[j].depth - depth)),
            )
            .collect()
    }

    fn share(&self, i: usize) -> f64 {
        percent(self.own[i], self.total)
    }
}

/// The same operator: the same physical and logical operator on the same object and index.
fn identical(b: &Operator, a: &Operator) -> bool {
    b.physical == a.physical && b.logical == a.logical && b.object == a.object && b.index == a.index
}

struct Aligner<'s, 'a> {
    b: &'s Side<'a>,
    a: &'s Side<'a>,
    rows: &'s mut Vec<Row>,
}

impl Aligner<'_, '_> {
    /// Aligns two lists of sibling operators. Identical operators anchor the
    /// alignment, in order, so an operator inserted among siblings leaves the
    /// others in place. Between anchors, operators pair by position.
    fn lists(&mut self, bs: &[usize], as_: &[usize], depth: usize) {
        let (b, a) = (self.b.ops, self.a.ops);
        // Longest common subsequence of identical operators.
        let mut table = vec![vec![0usize; as_.len() + 1]; bs.len() + 1];
        for i in (0..bs.len()).rev() {
            for j in (0..as_.len()).rev() {
                table[i][j] = if identical(&b[bs[i]], &a[as_[j]]) {
                    table[i + 1][j + 1] + 1
                } else {
                    table[i + 1][j].max(table[i][j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        let (mut gap_b, mut gap_a) = (Vec::new(), Vec::new());
        while i < bs.len() && j < as_.len() {
            if identical(&b[bs[i]], &a[as_[j]]) && table[i][j] == table[i + 1][j + 1] + 1 {
                self.gap(&gap_b, &gap_a, depth);
                gap_b.clear();
                gap_a.clear();
                self.pair(bs[i], as_[j], depth);
                i += 1;
                j += 1;
            } else if table[i + 1][j] >= table[i][j + 1] {
                gap_b.push(bs[i]);
                i += 1;
            } else {
                gap_a.push(as_[j]);
                j += 1;
            }
        }
        gap_b.extend_from_slice(&bs[i..]);
        gap_a.extend_from_slice(&as_[j..]);
        self.gap(&gap_b, &gap_a, depth);
    }

    /// Unanchored operators pair by position. One that gained or lost a single
    /// parent stays aligned with itself, and the parent is added or removed.
    fn gap(&mut self, bs: &[usize], as_: &[usize], depth: usize) {
        let (b, a) = (self.b.ops, self.a.ops);
        let (mut i, mut j) = (0, 0);
        while i < bs.len() && j < as_.len() {
            let (x, y) = (bs[i], as_[j]);
            let a_kids = self.a.children(y);
            let b_kids = self.b.children(x);
            if b[x].physical != a[y].physical
                && let [kid] = a_kids[..]
                && a[kid].physical == b[x].physical
            {
                self.one(None, Some(y), Change::Added, depth);
                self.lists(&[x], &[kid], depth + 1);
                i += 1;
                j += 1;
            } else if b[x].physical != a[y].physical
                && let [kid] = b_kids[..]
                && b[kid].physical == a[y].physical
            {
                self.one(Some(x), None, Change::Removed, depth);
                self.lists(&[kid], &[y], depth + 1);
                i += 1;
                j += 1;
            } else {
                self.pair(x, y, depth);
                i += 1;
                j += 1;
            }
        }
        for &x in &bs[i..] {
            for (k, below) in self.b.subtree(x) {
                self.one(Some(k), None, Change::Removed, depth + below);
            }
        }
        for &y in &as_[j..] {
            for (k, below) in self.a.subtree(y) {
                self.one(None, Some(k), Change::Added, depth + below);
            }
        }
    }

    fn pair(&mut self, x: usize, y: usize, depth: usize) {
        let change = if identical(&self.b.ops[x], &self.a.ops[y]) {
            Change::Same
        } else {
            Change::Changed
        };
        self.one(Some(x), Some(y), change, depth);
        let (b_kids, a_kids) = (self.b.children(x), self.a.children(y));
        self.lists(&b_kids, &a_kids, depth + 1);
    }

    fn one(&mut self, x: Option<usize>, y: Option<usize>, change: Change, depth: usize) {
        let (b, a) = (self.b, self.a);
        let before = x.map(|i| &b.ops[i]);
        let after = y.map(|i| &a.ops[i]);
        let (added, removed) = diff(
            &before.map(operator_flags).unwrap_or_default(),
            &after.map(operator_flags).unwrap_or_default(),
        );
        self.rows.push(Row {
            kind: Kind::Operator,
            change,
            depth,
            before: before.map(operator_label),
            after: after.map(operator_label),
            object: after.or(before).map(operator_object).unwrap_or_default(),
            estimated: Delta::new(before.map(estimated), after.map(estimated)),
            actual: Delta::new(
                before.and_then(|o| o.actual_rows),
                after.and_then(|o| o.actual_rows),
            ),
            cost: Delta::new(x.map(|i| b.share(i)), y.map(|i| a.share(i))),
            subtree: Delta::new(before.map(|o| o.cost), after.map(|o| o.cost)),
            added,
            removed,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(depth: usize, physical: &str, rows: f64, cost: f64) -> Operator {
        Operator {
            depth,
            physical: physical.into(),
            logical: physical.into(),
            rows,
            executions: 1.,
            cost,
            ..Default::default()
        }
    }

    fn plan(operators: Vec<Operator>) -> Plan {
        let cost = operators.first().map(|o| o.cost);
        Plan {
            actual: true,
            xml: Some("<ShowPlanXML/>".into()),
            statements: vec![Statement {
                text: "SELECT * FROM t".into(),
                kind: "SELECT".into(),
                cost,
                operators,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn join() -> Vec<Operator> {
        vec![
            op(0, "Hash Match", 100., 2.),
            op(1, "Clustered Index Scan", 1000., 1.5),
            op(1, "Index Seek", 10., 0.25),
        ]
    }

    fn baseline(plans: &[Plan]) -> Baseline {
        Baseline::new(plans, &[], "Query1.sql".into())
    }

    /// A row's kind, change, depth and both labels.
    type Shape<'a> = (Kind, Change, usize, Option<&'a str>, Option<&'a str>);

    fn shape(c: &Comparison) -> Vec<Shape<'_>> {
        c.rows
            .iter()
            .map(|r| {
                (
                    r.kind,
                    r.change,
                    r.depth,
                    r.before.as_deref(),
                    r.after.as_deref(),
                )
            })
            .collect()
    }

    #[test]
    fn identical_plans_align_every_operator_with_no_change() {
        let before = [plan(join())];
        let c = compare(&baseline(&before), &before, &[]);
        assert_eq!(
            shape(&c),
            [
                (
                    Kind::Statement,
                    Change::Same,
                    0,
                    Some("SELECT · SELECT * FROM t"),
                    Some("SELECT · SELECT * FROM t")
                ),
                (
                    Kind::Operator,
                    Change::Same,
                    1,
                    Some("Hash Match"),
                    Some("Hash Match")
                ),
                (
                    Kind::Operator,
                    Change::Same,
                    2,
                    Some("Clustered Index Scan"),
                    Some("Clustered Index Scan")
                ),
                (
                    Kind::Operator,
                    Change::Same,
                    2,
                    Some("Index Seek"),
                    Some("Index Seek")
                ),
            ]
        );
        assert!(
            c.rows
                .iter()
                .all(|r| r.added.is_empty() && r.removed.is_empty())
        );
        assert!(c.rows.iter().all(|r| r.subtree.diff() == Some(0.)));
        assert_eq!(c.before.cost, Some(2.));
        assert_eq!(c.after.cost, Some(2.));
    }

    #[test]
    fn an_inserted_operator_keeps_its_child_aligned() {
        let mut after = join();
        // A Sort now sits above the scan, which moves one level down.
        after.insert(1, op(1, "Sort", 1000., 1.8));
        after[2].depth = 2;
        let c = compare(&baseline(&[plan(join())]), &[plan(after)], &[]);
        assert_eq!(
            shape(&c)[1..],
            [
                (
                    Kind::Operator,
                    Change::Same,
                    1,
                    Some("Hash Match"),
                    Some("Hash Match")
                ),
                (Kind::Operator, Change::Added, 2, None, Some("Sort")),
                (
                    Kind::Operator,
                    Change::Same,
                    3,
                    Some("Clustered Index Scan"),
                    Some("Clustered Index Scan")
                ),
                (
                    Kind::Operator,
                    Change::Same,
                    2,
                    Some("Index Seek"),
                    Some("Index Seek")
                ),
            ]
        );
    }

    #[test]
    fn a_removed_operator_keeps_its_child_aligned() {
        let mut before = join();
        before.insert(1, op(1, "Sort", 1000., 1.8));
        before[2].depth = 2;
        let c = compare(&baseline(&[plan(before)]), &[plan(join())], &[]);
        assert_eq!(
            shape(&c)[1..],
            [
                (
                    Kind::Operator,
                    Change::Same,
                    1,
                    Some("Hash Match"),
                    Some("Hash Match")
                ),
                (Kind::Operator, Change::Removed, 2, Some("Sort"), None),
                (
                    Kind::Operator,
                    Change::Same,
                    3,
                    Some("Clustered Index Scan"),
                    Some("Clustered Index Scan")
                ),
                (
                    Kind::Operator,
                    Change::Same,
                    2,
                    Some("Index Seek"),
                    Some("Index Seek")
                ),
            ]
        );
    }

    #[test]
    fn a_changed_operator_and_whole_added_or_removed_subtrees() {
        let mut after = join();
        // The scan became a seek on another index, and the seek lost its place
        // to a new nested loops with its own children.
        after[1] = Operator {
            index: Some("[IX_Date]".into()),
            ..op(1, "Index Seek", 120., 0.2)
        };
        after[2] = op(1, "Nested Loops", 10., 0.3);
        after.push(op(2, "Constant Scan", 1., 0.01));
        after.push(op(2, "Key Lookup", 10., 0.2));
        let mut before = join();
        before.push(op(1, "Filter", 5., 0.1));
        before.push(op(2, "Table Scan", 5., 0.05));
        let c = compare(&baseline(&[plan(before)]), &[plan(after)], &[]);
        assert_eq!(
            shape(&c)[1..],
            [
                (
                    Kind::Operator,
                    Change::Same,
                    1,
                    Some("Hash Match"),
                    Some("Hash Match")
                ),
                (
                    Kind::Operator,
                    Change::Changed,
                    2,
                    Some("Clustered Index Scan"),
                    Some("Index Seek")
                ),
                (
                    Kind::Operator,
                    Change::Changed,
                    2,
                    Some("Index Seek"),
                    Some("Nested Loops")
                ),
                (
                    Kind::Operator,
                    Change::Added,
                    3,
                    None,
                    Some("Constant Scan")
                ),
                (Kind::Operator, Change::Added, 3, None, Some("Key Lookup")),
                (Kind::Operator, Change::Removed, 2, Some("Filter"), None),
                (Kind::Operator, Change::Removed, 3, Some("Table Scan"), None),
            ]
        );
        // The same operator on another index is a change too.
        let mut moved = join();
        moved[2].index = Some("[IX_Other]".into());
        let c = compare(&baseline(&[plan(join())]), &[plan(moved)], &[]);
        assert_eq!(c.rows[3].change, Change::Changed);
        assert_eq!(c.rows[3].object, ".[IX_Other]");
    }

    #[test]
    fn deltas_cover_rows_cost_share_and_subtree() {
        let mut after = join();
        after[0].cost = 0.5;
        after[1] = op(1, "Clustered Index Scan", 12., 0.2);
        after[1].actual_rows = Some(4800.);
        after[2].cost = 0.1;
        let mut before = join();
        before[1].actual_rows = Some(1000.);
        let c = compare(&baseline(&[plan(before)]), &[plan(after)], &[]);
        let statement = &c.rows[0];
        assert_eq!(statement.subtree, Delta::new(Some(2.), Some(0.5)));
        assert_eq!(statement.subtree.percent(), Some(-75.));
        let scan = &c.rows[2];
        assert_eq!(scan.estimated, Delta::new(Some(1000.), Some(12.)));
        assert_eq!(scan.actual, Delta::new(Some(1000.), Some(4800.)));
        assert_eq!(scan.actual.diff(), Some(3800.));
        assert_eq!(scan.actual.percent(), Some(380.));
        assert_eq!(
            scan.subtree.diff().map(|d| (d * 100.).round() / 100.),
            Some(-1.3)
        );
        // Own cost: 1.5 of 2 before, 0.2 of 0.5 after.
        assert_eq!(scan.cost.before, Some(75.));
        assert!((scan.cost.after.unwrap() - 40.).abs() < 1e-9);
        assert_eq!(Delta::new(Some(0.), Some(3.)).percent(), None);
        assert_eq!(Delta::new(Some(0.), Some(0.)).percent(), Some(0.));
        assert_eq!(Delta::new(None, Some(3.)).diff(), None);
        assert_eq!((c.before.cost, c.after.cost), (Some(2.), Some(0.5)));
    }

    #[test]
    fn the_warnings_diff_names_what_appeared_and_what_went_away() {
        let mut before = join();
        before[0].spill = true;
        before[1].conversion = true;
        let mut after = join();
        after[1].conversion = true;
        after[1].actual_rows = Some(20_000.);
        after[2].no_join_predicate = true;
        let mut first = plan(before);
        first.statements[0].missing.push(MissingIndex {
            impact: 80.,
            table: "[t]".into(),
            ..Default::default()
        });
        let mut second = plan(after);
        second.statements[0]
            .conversions
            .push("CONVERT_IMPLICIT".into());
        let c = compare(&baseline(&[first]), &[second], &[]);
        assert_eq!(c.rows[0].added, [Flag::ImplicitConversion]);
        assert_eq!(c.rows[0].removed, [Flag::MissingIndex]);
        assert_eq!(
            (c.rows[1].added.as_slice(), c.rows[1].removed.as_slice()),
            (&[][..], &[Flag::Spill][..])
        );
        // The conversion stays, a misestimate appears: 1,000 estimated, 20,000 actual.
        assert_eq!(c.rows[2].added, [Flag::Misestimate]);
        assert!(c.rows[2].removed.is_empty());
        assert_eq!(c.rows[3].added, [Flag::NoJoinPredicate]);
        // A removed operator takes its warnings away, an added one brings them.
        let mut gone = join();
        gone[2].spill = true;
        let c = compare(&baseline(&[plan(gone)]), &[plan(join()[..2].to_vec())], &[]);
        let removed = c.rows.last().unwrap();
        assert_eq!(
            (removed.change, removed.removed.as_slice()),
            (Change::Removed, &[Flag::Spill][..])
        );
    }

    #[test]
    fn statements_align_in_order_and_an_extra_one_is_added() {
        let two = Plan {
            statements: vec![
                plan(join()).statements[0].clone(),
                Statement {
                    text: "SELECT 1".into(),
                    kind: "SELECT".into(),
                    cost: Some(0.01),
                    operators: vec![op(0, "Constant Scan", 1., 0.01)],
                    ..Default::default()
                },
            ],
            ..plan(join())
        };
        let c = compare(&baseline(&[plan(join())]), &[two], &[]);
        let statements: Vec<_> = c
            .rows
            .iter()
            .filter(|r| r.kind == Kind::Statement)
            .map(|r| r.change)
            .collect();
        assert_eq!(statements, [Change::Same, Change::Added]);
        assert_eq!(c.rows.last().unwrap().change, Change::Added);
        assert!((c.after.cost.unwrap() - 2.01).abs() < 1e-9);
    }

    #[test]
    fn run_statistics_come_from_messages_and_the_baseline_keeps_no_xml() {
        let messages: Vec<String> = [
            "SQL Server parse and compile time: \n   CPU time = 15 ms, elapsed time = 20 ms.",
            "Table 'Orders'. Scan count 1, logical reads 1200, physical reads 0, page server reads 0, read-ahead reads 0, lob logical reads 7, lob physical reads 0.",
            "Table 'Worktable'. Scan count 0, logical reads 45, physical reads 0.",
            "\n SQL Server Execution Times:\n   CPU time = 94 ms,  elapsed time = 312 ms.",
            "\n SQL Server Execution Times:\n   CPU time = 0 ms,  elapsed time = 1 ms.",
            "3 orders",
        ]
        .map(String::from)
        .into();
        let totals = statistics(&messages);
        assert_eq!(totals.elapsed_ms, Some(313.));
        assert_eq!(totals.cpu_ms, Some(94.));
        assert_eq!(totals.logical_reads, Some(1245.));
        assert_eq!(statistics(&["PRINT only".into()]), Totals::default());
        let pinned = Baseline::new(&[plan(join())], &messages, "Query1.sql".into());
        assert!(pinned.actual && pinned.plans[0].xml.is_none());
        assert_eq!(pinned.statistics.logical_reads, Some(1245.));
        let c = compare(
            &pinned,
            &[plan(join())],
            &["Table 'Orders'. Scan count 1, logical reads 200.".into()],
        );
        assert_eq!(
            (c.before.logical_reads, c.after.logical_reads),
            (Some(1245.), Some(200.))
        );
        assert_eq!(
            c.after.elapsed_ms, None,
            "the current run had no time statistics"
        );
    }
}
