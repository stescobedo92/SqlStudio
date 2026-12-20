//! The live Activity Monitor: sessions and requests from fixed, read-only DMV
//! queries, the blocking chains between them, the top queries from Query
//! Store and the rules for ending a session. Nothing here runs SQL.
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// A session as the driver reports it. SQL Studio's own session is never listed.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub id: i32,
    pub login: String,
    pub host: String,
    pub program: String,
    pub database: String,
    pub status: String,
    pub command: String,
    pub wait_type: String,
    pub wait_ms: i64,
    /// The session that blocks this one, or 0. SQL Server reports a negative
    /// number for an orphaned distributed transaction or a latch owner it
    /// cannot name, and a parallel query can report itself.
    pub blocked_by: i32,
    pub cpu_ms: i64,
    pub reads: i64,
    /// The running request's elapsed time. None while the session sleeps.
    pub elapsed_ms: Option<i64>,
    pub open_transactions: i32,
    pub user_process: bool,
    /// When the session logged in, so a reused session id is never mistaken for it.
    pub login_time: String,
    /// The running statement's batch, or the session's last one.
    pub sql: String,
}

/// A query from Query Store, totals over the last 24 hours.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct TopQuery {
    pub query_id: i64,
    pub executions: i64,
    pub cpu_ms: f64,
    pub duration_ms: f64,
    pub reads: f64,
    pub last_run: String,
    pub sql: String,
}

/// One refresh of the monitor.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Snapshot {
    /// SQL Studio's own session on this connection.
    pub spid: i32,
    pub sessions: Vec<Session>,
    pub top: Vec<TopQuery>,
    /// The login lacks the permission to see other sessions.
    pub limited: bool,
    /// Query Store's state in the current database: off, read_only, read_write or error.
    pub store: Option<String>,
}

/// The first line of a statement, for its column.
pub fn first_line(sql: &str) -> &str {
    sql.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default()
}

/// One line of the blocking tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    /// The listed session, or None for a blocker the list does not hold.
    pub session: Option<usize>,
    pub id: i32,
    pub depth: usize,
    /// How many sessions wait behind this one, directly or not.
    pub waiting: usize,
    /// Part of a cycle of sessions that block each other.
    pub cycle: bool,
}

/// The blocking chains, each head blocker first with the sessions it blocks
/// below it. Sessions outside any chain are left out. A cycle never loops:
/// its lowest session id stands in as the head.
pub fn blocking_tree(sessions: &[Session]) -> Vec<Node> {
    use std::collections::{BTreeMap, BTreeSet, HashMap};
    let index: HashMap<i32, usize> = sessions
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id, i))
        .collect();
    let blocker = |s: &Session| (s.blocked_by != 0 && s.blocked_by != s.id).then_some(s.blocked_by);
    let parent = |id: i32| index.get(&id).and_then(|&i| blocker(&sessions[i]));
    let mut children: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    for s in sessions {
        if let Some(b) = blocker(s) {
            children.entry(b).or_default().push(s.id);
        }
    }
    for list in children.values_mut() {
        list.sort_unstable();
        list.dedup();
    }
    let involved: BTreeSet<i32> = children
        .iter()
        .flat_map(|(b, list)| std::iter::once(*b).chain(list.iter().copied()))
        .collect();
    // Walk up from each session to the head of its chain, or around its cycle.
    let mut heads = BTreeSet::new();
    let mut cycle = BTreeSet::new();
    for &start in &involved {
        let mut path = vec![start];
        let mut at = start;
        while let Some(up) = parent(at) {
            if let Some(from) = path.iter().position(|&p| p == up) {
                let members = &path[from..];
                cycle.extend(members.iter().copied());
                heads.insert(*members.iter().min().unwrap_or(&up));
                break;
            }
            path.push(up);
            at = up;
        }
        if parent(at).is_none() {
            heads.insert(at);
        }
    }
    // Depth-first from each head. A session already placed is never revisited.
    fn walk(
        id: i32,
        depth: usize,
        children: &BTreeMap<i32, Vec<i32>>,
        seen: &mut std::collections::HashSet<i32>,
        out: &mut Vec<(i32, usize)>,
    ) {
        seen.insert(id);
        out.push((id, depth));
        for &child in children.get(&id).map_or(&[][..], Vec::as_slice) {
            if !seen.contains(&child) {
                walk(child, depth + 1, children, seen, out);
            }
        }
    }
    let mut chains: Vec<(usize, i32, Vec<Node>)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for &head in &heads {
        if seen.contains(&head) {
            continue;
        }
        let mut order = Vec::new();
        walk(head, 0, &children, &mut seen, &mut order);
        let total = order.len() - 1;
        let nodes = order
            .iter()
            .enumerate()
            .map(|(k, &(id, depth))| {
                // Everything after this node and deeper waits behind it.
                let waiting = order[k + 1..]
                    .iter()
                    .take_while(|(_, d)| *d > depth)
                    .count();
                Node {
                    session: index.get(&id).copied(),
                    id,
                    depth,
                    waiting,
                    cycle: cycle.contains(&id),
                }
            })
            .collect();
        chains.push((total, head, nodes));
    }
    // The chain with the most sessions waiting comes first.
    chains.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    chains.into_iter().flat_map(|(_, _, nodes)| nodes).collect()
}

/// Why SQL Studio refuses to end a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// SQL Studio's own session on this connection.
    Own,
    /// A system session: id 50 or lower, or not a user process.
    System,
}

pub fn can_kill(session: &Session, spid: i32) -> Result<(), Refusal> {
    if session.id == spid {
        Err(Refusal::Own)
    } else if session.id <= 50 || !session.user_process {
        Err(Refusal::System)
    } else {
        Ok(())
    }
}

/// What the refresh timer does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Refresh,
    /// Not yet time.
    Wait,
    Paused,
    /// The tab is not on screen.
    Hidden,
    /// The connection runs a query: one operation per connection.
    Busy,
}

pub fn tick(
    paused: bool,
    visible: bool,
    busy: bool,
    last: Option<Instant>,
    now: Instant,
    every: Duration,
) -> Tick {
    if !visible {
        Tick::Hidden
    } else if paused {
        Tick::Paused
    } else if busy {
        Tick::Busy
    } else if last.is_some_and(|last| now.duration_since(last) < every) {
        Tick::Wait
    } else {
        Tick::Refresh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: i32, blocked_by: i32) -> Session {
        Session {
            id,
            blocked_by,
            user_process: true,
            login: format!("login{id}"),
            ..Default::default()
        }
    }

    fn tree(sessions: &[Session]) -> Vec<(i32, usize, usize, bool, bool)> {
        blocking_tree(sessions)
            .into_iter()
            .map(|n| (n.id, n.depth, n.waiting, n.cycle, n.session.is_some()))
            .collect()
    }

    #[test]
    fn chains_start_at_the_head_blocker() {
        // 61 blocks 64, which blocks 67 and 70. 72 runs alone. 80 blocks 81.
        let list = [
            session(67, 64),
            session(72, 0),
            session(64, 61),
            session(81, 80),
            session(61, 0),
            session(70, 64),
            session(80, 0),
        ];
        assert_eq!(
            tree(&list),
            [
                (61, 0, 3, false, true),
                (64, 1, 2, false, true),
                (67, 2, 0, false, true),
                (70, 2, 0, false, true),
                (80, 0, 1, false, true),
                (81, 1, 0, false, true),
            ]
        );
        assert!(blocking_tree(&[session(1, 0), session(2, 0)]).is_empty());
    }

    #[test]
    fn a_blocker_missing_from_the_list_still_heads_its_chain() {
        // SQL Studio's own session, or one the login cannot see, blocks 64.
        let nodes = tree(&[session(64, 58), session(67, 64)]);
        assert_eq!(
            nodes,
            [
                (58, 0, 2, false, false),
                (64, 1, 1, false, true),
                (67, 2, 0, false, true)
            ]
        );
    }

    #[test]
    fn cycles_and_self_blocking_never_loop() {
        // 61 → 64 → 67 → 61 block each other, and 70 waits on 67.
        let nodes = tree(&[
            session(64, 61),
            session(67, 64),
            session(61, 67),
            session(70, 67),
        ]);
        assert_eq!(
            nodes,
            [
                (61, 0, 3, true, true),
                (64, 1, 2, true, true),
                (67, 2, 1, true, true),
                (70, 3, 0, false, true),
            ]
        );
        // A parallel query reports itself as its blocker: that is no chain.
        assert!(blocking_tree(&[session(90, 90)]).is_empty());
        // Negative ids are SQL Server's markers, not sessions.
        let orphaned = tree(&[session(95, -2)]);
        assert_eq!(
            orphaned,
            [(-2, 0, 1, false, false), (95, 1, 0, false, true)]
        );
    }

    #[test]
    fn kill_is_refused_for_this_and_system_sessions() {
        let user = session(64, 0);
        assert_eq!(can_kill(&user, 58), Ok(()));
        assert_eq!(can_kill(&user, 64), Err(Refusal::Own));
        for system in [
            session(50, 0),
            session(1, 0),
            session(-2, 0),
            Session {
                user_process: false,
                ..session(120, 0)
            },
        ] {
            assert_eq!(can_kill(&system, 58), Err(Refusal::System), "{system:?}");
        }
        assert_eq!(can_kill(&session(51, 0), 58), Ok(()));
    }

    #[test]
    fn the_refresh_waits_for_its_interval_and_skips_while_busy() {
        let now = Instant::now();
        let every = Duration::from_secs(5);
        let earlier = now - Duration::from_secs(2);
        let long_ago = now - Duration::from_secs(6);
        assert_eq!(tick(false, true, false, None, now, every), Tick::Refresh);
        assert_eq!(
            tick(false, true, false, Some(earlier), now, every),
            Tick::Wait
        );
        assert_eq!(
            tick(false, true, false, Some(long_ago), now, every),
            Tick::Refresh
        );
        // One operation per connection: a running query comes first.
        assert_eq!(
            tick(false, true, true, Some(long_ago), now, every),
            Tick::Busy
        );
        assert_eq!(tick(false, true, true, None, now, every), Tick::Busy);
        // Paused or off screen, nothing runs, busy or not.
        assert_eq!(tick(true, true, true, None, now, every), Tick::Paused);
        assert_eq!(tick(false, false, true, None, now, every), Tick::Hidden);
        assert_eq!(tick(true, false, false, None, now, every), Tick::Hidden);
    }

    #[test]
    fn the_first_line_skips_blank_lines() {
        assert_eq!(first_line("\n\n  SELECT 1\nFROM t"), "SELECT 1");
        assert_eq!(first_line(""), "");
        let wire: Snapshot = serde_json::from_str(
            r#"{"spid":58,"sessions":[{"id":61,"login":"app_reporting","blockedBy":0,"waitMs":5,"elapsedMs":null,"userProcess":true,"future":1}],"limited":true}"#,
        )
        .unwrap();
        assert_eq!(wire.sessions[0].login, "app_reporting");
        assert!(wire.limited && wire.sessions[0].user_process && wire.store.is_none());
    }
}
