use super::*;
use crate::studio::export::count;
use crate::studio::monitor::{Mon, Monitor, Sort, View, refusal_text};
use sql_studio::activity::{Node, Session, TopQuery, first_line};

/// 812 ms, 48.2 s or 3 min 12 s.
pub(crate) fn duration(ms: i64) -> String {
    match ms {
        ..=0 => "0 ms".into(),
        1..10_000 => format!("{ms} ms"),
        10_000..120_000 => format!("{:.1} s", ms as f64 / 1000.),
        _ => format!("{} min {} s", ms / 60_000, ms % 60_000 / 1000),
    }
}

/// A column: its title, its width and whether it gives way in a narrow tab.
struct Column {
    title: &'static str,
    width: f32,
    optional: bool,
}

fn col(title: &'static str, width: f32, optional: bool) -> Column {
    Column {
        title,
        width,
        optional,
    }
}

/// The columns that fit, with their x. The last one takes the rest.
fn layout(columns: &[Column], x: f32, width: f32) -> Vec<Option<(f32, f32)>> {
    let mut keep: Vec<bool> = columns.iter().map(|_| true).collect();
    let fixed = |keep: &[bool]| -> f32 {
        columns
            .iter()
            .zip(keep)
            .take(columns.len() - 1)
            .filter(|(_, k)| **k)
            .map(|(c, _)| c.width)
            .sum()
    };
    // Optional columns give way from the right until the last has 180 px.
    for i in (0..columns.len() - 1).rev() {
        if fixed(&keep) + 180. <= width {
            break;
        }
        if columns[i].optional {
            keep[i] = false;
        }
    }
    let mut at = x;
    let last = columns.len() - 1;
    columns
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if !keep[i] {
                return None;
            }
            let w = if i == last {
                (x + width - at).max(60.)
            } else {
                c.width
            };
            let place = (at, w);
            at += w;
            Some(place)
        })
        .collect()
}

impl Canvas<'_> {
    fn segment(&mut self, x: f32, y: f32, w: f32, label: &str, cmd: Cmd, on: bool) -> f32 {
        let a = r(x, y, w, 28.);
        self.round(
            a,
            if on {
                PALE
            } else if self.hot(cmd) {
                TAB_HOT
            } else {
                FAINT
            },
            4.,
        );
        if on {
            self.rect(r(x + 4., y + 26., w - 8., 2.), BLUE);
        }
        self.text(
            r(x + 10., y + 5., w - 14., 19.),
            label,
            if on { BLUE } else { INK },
            13.,
            on,
        );
        self.hit(a, cmd);
        w + 4.
    }

    fn cells(&mut self, places: &[Option<(f32, f32)>], y: f32, values: Vec<(String, Tone, bool)>) {
        for (place, (text, tone, bold)) in places.iter().zip(values) {
            if let Some((x, w)) = place
                && !text.is_empty()
            {
                self.text(r(x + 8., y + 4., w - 14., 19.), text, tone, 13., bold);
            }
        }
    }

    /// The Activity Monitor tab, in place of the editor and its results.
    pub(super) fn monitor(&mut self, s: &Studio, mon: &Monitor) {
        let m = self.m;
        let t = s.t();
        let (x, w) = (m.x, m.w - m.x);
        let top = TOP + 35.;
        self.rect(r(x, top, w, m.end - top), SURFACE);
        self.rect(r(x, top, w, 46.), FAINT);
        self.rect(r(x, top + 45., w, 1.), EDGE);
        let snapshot = mon.snapshot.as_ref();
        let tree = mon.tree();
        let sessions = snapshot.map_or(0, |s| s.sessions.len());
        let heads = tree.iter().filter(|n| n.depth == 0).count();
        let mut px = x + 10.;
        let y = top + 9.;
        for (view, label) in [
            (
                View::Sessions,
                format!("{} ({sessions})", t("Sessions", "Sesiones")),
            ),
            (
                View::Blocking,
                format!("{} ({heads})", t("Blocking", "Bloqueos")),
            ),
            (View::Top, t("Top queries", "Consultas principales").into()),
        ] {
            let width = self.text_width(&label, 13.) + 28.;
            px += self.segment(
                px,
                y,
                width,
                &label,
                Cmd::Monitor(Mon::View(view)),
                mon.view == view,
            );
        }
        px += 14.;
        if mon.view == View::Top {
            for (sort, label) in [
                (Sort::Cpu, t("CPU", "CPU")),
                (Sort::Duration, t("Duration", "Duración")),
                (Sort::Reads, t("Reads", "Lecturas")),
            ] {
                let width = self.text_width(label, 13.) + 26.;
                px += self.segment(
                    px,
                    y,
                    width,
                    label,
                    Cmd::Monitor(Mon::Sort(sort)),
                    mon.sort == sort,
                );
            }
            px += 14.;
        }
        let every = t("Every", "Cada");
        let every_w = self.text_width(every, 13.) + 8.;
        if px + every_w + 150. < m.w - 260. {
            self.text(r(px, y + 5., every_w, 19.), every, DIM, 13., false);
            px += every_w;
            for seconds in [2, 5, 10] {
                px += self.segment(
                    px,
                    y,
                    44.,
                    &format!("{seconds} s"),
                    Cmd::Monitor(Mon::Every(seconds)),
                    mon.every == seconds,
                );
            }
            px += 10.;
        }
        let (pause_icon, pause_label) = if mon.paused {
            ("play.svg", t("Resume", "Reanudar"))
        } else {
            ("square.svg", t("Pause", "Pausar"))
        };
        let labels = px + 230. < m.w - 260.;
        let pause_w = if labels {
            self.text_width(pause_label, 14.) + 42.
        } else {
            32.
        };
        self.tool(
            r(px, y, pause_w, 28.),
            pause_icon,
            if labels { pause_label } else { "" },
            Cmd::Monitor(Mon::Pause),
            BLUE,
        );
        px += pause_w + 4.;
        let refresh = t("Refresh", "Actualizar");
        let refresh_w = if labels {
            self.text_width(refresh, 14.) + 42.
        } else {
            32.
        };
        self.tool(
            r(px, y, refresh_w, 28.),
            "refresh-cw.svg",
            if labels { refresh } else { "" },
            Cmd::Monitor(Mon::Refresh),
            BLUE,
        );
        px += refresh_w + 12.;
        let (state, tone) = if mon.waiting {
            (
                t(
                    "Paused while a query runs",
                    "En pausa mientras se ejecuta una consulta",
                )
                .into(),
                GOLD,
            )
        } else if mon.paused {
            (t("Paused", "En pausa").into(), GOLD)
        } else if mon.loading && mon.refreshed.is_none() {
            (t("Loading…", "Cargando…").into(), DIM)
        } else if let Some(time) = &mon.refreshed {
            (
                format!(
                    "{} {time} · {} {} s",
                    t("Updated", "Actualizado"),
                    t("every", "cada"),
                    mon.every
                ),
                DIM,
            )
        } else {
            (String::new(), DIM)
        };
        if m.w - 12. - px > 80. {
            let width = self.text_width(&state, 13.) + 8.;
            let sx = (m.w - 14. - width).max(px);
            self.text(r(sx, y + 5., m.w - 12. - sx, 19.), state, tone, 13., false);
        }
        // A notice line: an error, a missing permission or Query Store being off.
        let mut body = top + 46.;
        let notice = if let Some(e) = &mon.error {
            Some((e.lines().next().unwrap_or_default().to_string(), RED, true))
        } else if snapshot.is_some_and(|s| s.limited) && mon.view != View::Top {
            Some((
                t(
                    "Only your own sessions are visible: this login lacks VIEW SERVER STATE (VIEW DATABASE STATE on Azure SQL Database).",
                    "Solo se ven tus propias sesiones: este inicio de sesión no tiene VIEW SERVER STATE (VIEW DATABASE STATE en Azure SQL Database).",
                )
                .to_string(),
                GOLD,
                false,
            ))
        } else if mon.view == View::Top
            && snapshot
                .is_some_and(|s| !matches!(s.store.as_deref(), Some("read_only" | "read_write")))
            && snapshot.is_some_and(|s| s.store.is_some())
        {
            Some((
                t(
                    "Query Store is off for this database, so it has no top queries. Turn it on with ALTER DATABASE … SET QUERY_STORE = ON.",
                    "Query Store está desactivado en esta base de datos, así que no hay consultas principales. Actívalo con ALTER DATABASE … SET QUERY_STORE = ON.",
                )
                .to_string(),
                DIM,
                false,
            ))
        } else {
            None
        };
        if let Some((text, tone, bold)) = notice {
            self.text(r(x + 14., body + 6., w - 28., 19.), text, tone, 13., bold);
            body += 30.;
        }
        let bar = 46.;
        let bottom = m.end - bar;
        self.hit(r(x, body, w, bottom - body), Cmd::Nothing);
        match mon.view {
            View::Sessions => self.sessions(s, mon, body, bottom),
            View::Blocking => self.blocking(s, mon, &tree, body, bottom),
            View::Top => self.top_queries(s, mon, body, bottom),
        }
        self.monitor_bar(s, mon, bottom);
    }

    fn header(&mut self, places: &[Option<(f32, f32)>], columns: &[Column], y: f32) {
        let m = self.m;
        self.rect(r(m.x, y, m.w - m.x, 29.), GRID_HEADER);
        self.rect(r(m.x, y + 28., m.w - m.x, 1.), EDGE);
        for (place, c) in places.iter().zip(columns) {
            if let Some((x, w)) = place {
                self.text(r(x + 8., y + 5., w - 12., 19.), c.title, DIM, 12.5, true);
            }
        }
    }

    fn empty(&mut self, y: f32, text: &str) {
        let m = self.m;
        self.label(m.x + 20., y + 14., m.w - m.x - 40., text, DIM);
    }

    /// The rows of a list: background, selection and the row's click.
    fn row(&mut self, mon: &Monitor, i: usize, y: f32, tint: Option<Tone>, s: &Studio) {
        let m = self.m;
        let area = r(m.x, y, m.w - m.x - 12., ROW);
        if i == mon.selected && s.grid_focus {
            self.rect(area, SELECTED);
        } else if i == mon.selected {
            self.rect(area, PALE);
        } else if let Some(tone) = tint {
            self.rect(area, tone);
        }
        self.rect(r(m.x, y + ROW - 1., m.w - m.x, 1.), EDGE);
        self.hit(area, Cmd::Monitor(Mon::Row(i)));
    }

    fn page(&self, from: f32, to: f32) -> usize {
        (((to - from - 29.) / ROW).floor() as usize).max(1)
    }

    fn sessions(&mut self, s: &Studio, mon: &Monitor, y: f32, bottom: f32) {
        let t = s.t();
        let m = self.m;
        let columns = [
            col(t("Session", "Sesión"), 74., false),
            col(t("Login", "Inicio de sesión"), 128., false),
            col(t("Host", "Equipo"), 124., true),
            col(t("Program", "Programa"), 116., true),
            col(t("Database", "Base de datos"), 104., false),
            col(t("Status", "Estado"), 92., false),
            col(t("Command", "Comando"), 96., true),
            col(t("Wait", "Espera"), 150., false),
            col(t("Blocked by", "Bloqueada por"), 98., false),
            col(t("CPU", "CPU"), 76., true),
            col(t("Reads", "Lecturas"), 84., true),
            col(t("Elapsed", "Transcurrido"), 92., true),
            col("SQL", 0., false),
        ];
        let places = layout(&columns, m.x + 4., m.w - m.x - 20.);
        self.header(&places, &columns, y);
        let Some(snapshot) = &mon.snapshot else {
            return;
        };
        if snapshot.sessions.is_empty() {
            return self.empty(
                y + 29.,
                t(
                    "No other sessions. SQL Studio's own session is never listed.",
                    "No hay otras sesiones. La propia sesión de SQL Studio nunca aparece.",
                ),
            );
        }
        let page = self.page(y, bottom);
        let first = mon.top.min(snapshot.sessions.len().saturating_sub(page));
        for (i, session) in snapshot.sessions.iter().enumerate().skip(first).take(page) {
            let py = y + 29. + (i - first) as f32 * ROW;
            let blocked = session.blocked_by != 0 && session.blocked_by != session.id;
            self.row(mon, i, py, blocked.then_some(NULL_CELL), s);
            self.cells(&places, py, session_cells(session, t));
        }
        self.scroller(
            m.w - 9.,
            y + 32.,
            bottom - y - 36.,
            first,
            page,
            snapshot.sessions.len(),
        );
    }

    fn blocking(&mut self, s: &Studio, mon: &Monitor, tree: &[Node], y: f32, bottom: f32) {
        let t = s.t();
        let m = self.m;
        let columns = [
            col(t("Session", "Sesión"), 150., false),
            col(t("Waiting", "En espera"), 86., false),
            col(t("Login", "Inicio de sesión"), 128., false),
            col(t("Host", "Equipo"), 124., true),
            col(t("Program", "Programa"), 116., true),
            col(t("Database", "Base de datos"), 104., false),
            col(t("Status", "Estado"), 92., false),
            col(t("Wait", "Espera"), 150., false),
            col(t("Open tran.", "Trans. abiertas"), 92., true),
            col("SQL", 0., false),
        ];
        let places = layout(&columns, m.x + 4., m.w - m.x - 20.);
        self.header(&places, &columns, y);
        let Some(snapshot) = &mon.snapshot else {
            return;
        };
        if tree.is_empty() {
            return self.empty(
                y + 29.,
                t("No blocking right now.", "No hay bloqueos en este momento."),
            );
        }
        let page = self.page(y, bottom);
        let first = mon.top.min(tree.len().saturating_sub(page));
        for (i, node) in tree.iter().enumerate().skip(first).take(page) {
            let py = y + 29. + (i - first) as f32 * ROW;
            let head = node.depth == 0;
            self.row(mon, i, py, head.then_some(NULL_CELL), s);
            let session = node.session.and_then(|k| snapshot.sessions.get(k));
            let mut cells = match session {
                Some(session) => {
                    let mut c = session_cells(session, t);
                    // Session, Waiting, then the columns this view shares with Sessions.
                    vec![
                        c.remove(0),
                        (String::new(), INK, false),
                        c[0].clone(),
                        c[1].clone(),
                        c[2].clone(),
                        c[3].clone(),
                        c[4].clone(),
                        c[6].clone(),
                        (
                            if session.open_transactions > 0 {
                                session.open_transactions.to_string()
                            } else {
                                String::new()
                            },
                            INK,
                            false,
                        ),
                        c[11].clone(),
                    ]
                }
                None => {
                    let mut c = vec![(String::new(), INK, false); 10];
                    c[2] = (
                        if snapshot.spid == node.id {
                            t("SQL Studio's own session", "La propia sesión de SQL Studio").into()
                        } else {
                            t("Not listed", "No listada").into()
                        },
                        DIM,
                        false,
                    );
                    c
                }
            };
            let indent = node.depth.min(12) as f32 * 16.;
            cells[0] = (
                format!(
                    "{}{}",
                    node.id,
                    if node.cycle {
                        t(" · cycle", " · ciclo")
                    } else {
                        ""
                    }
                ),
                if head { RED } else { INK },
                head,
            );
            if node.waiting > 0 {
                cells[1] = (count(node.waiting as u64, t), RED, true);
            }
            if let Some((cx, cw)) = places[0] {
                if head {
                    self.icon(cx + 8., py + 5., "lock.svg", RED, 15.);
                }
                let (text, tone, bold) = &cells[0];
                let lead = if head { 28. } else { 12. + indent };
                self.text(
                    r(cx + lead, py + 4., cw - lead - 6., 19.),
                    text.as_str(),
                    *tone,
                    13.,
                    *bold,
                );
            }
            cells[0].0.clear();
            self.cells(&places, py, cells);
        }
        self.scroller(m.w - 9., y + 32., bottom - y - 36., first, page, tree.len());
    }

    fn top_queries(&mut self, s: &Studio, mon: &Monitor, y: f32, bottom: f32) {
        let t = s.t();
        let m = self.m;
        let columns = [
            col(t("Query", "Consulta"), 80., false),
            col(t("Executions", "Ejecuciones"), 104., false),
            col(t("CPU (ms)", "CPU (ms)"), 110., false),
            col(t("Duration (ms)", "Duración (ms)"), 124., false),
            col(t("Logical reads", "Lecturas lógicas"), 130., true),
            col(t("Last run (UTC)", "Última ejecución (UTC)"), 170., true),
            col("SQL", 0., false),
        ];
        let places = layout(&columns, m.x + 4., m.w - m.x - 20.);
        self.header(&places, &columns, y);
        let Some(snapshot) = &mon.snapshot else {
            return;
        };
        if snapshot.top.is_empty() {
            if matches!(snapshot.store.as_deref(), Some("read_only" | "read_write")) {
                self.empty(
                    y + 29.,
                    t(
                        "Query Store recorded no queries in the last 24 hours.",
                        "Query Store no registró consultas en las últimas 24 horas.",
                    ),
                );
            }
            return;
        }
        let page = self.page(y, bottom);
        let first = mon.top.min(snapshot.top.len().saturating_sub(page));
        let whole = |v: f64| count(v.max(0.).round() as u64, t);
        for (i, q) in snapshot.top.iter().enumerate().skip(first).take(page) {
            let py = y + 29. + (i - first) as f32 * ROW;
            self.row(mon, i, py, None, s);
            let TopQuery {
                query_id,
                executions,
                cpu_ms,
                duration_ms,
                reads,
                last_run,
                sql,
            } = q;
            let emphasis = |sort| {
                if mon.sort == sort {
                    (BLUE, true)
                } else {
                    (INK, false)
                }
            };
            let (cpu_tone, cpu_bold) = emphasis(Sort::Cpu);
            let (duration_tone, duration_bold) = emphasis(Sort::Duration);
            let (reads_tone, reads_bold) = emphasis(Sort::Reads);
            self.cells(
                &places,
                py,
                vec![
                    (query_id.to_string(), INK, false),
                    (count((*executions).max(0) as u64, t), INK, false),
                    (whole(*cpu_ms), cpu_tone, cpu_bold),
                    (whole(*duration_ms), duration_tone, duration_bold),
                    (whole(*reads), reads_tone, reads_bold),
                    (last_run.replace('T', " "), DIM, false),
                    (first_line(sql).to_string(), INK, false),
                ],
            );
        }
        self.scroller(
            m.w - 9.,
            y + 32.,
            bottom - y - 36.,
            first,
            page,
            snapshot.top.len(),
        );
    }

    /// The selected line's actions: copy or open its SQL, or end its session.
    fn monitor_bar(&mut self, s: &Studio, mon: &Monitor, y: f32) {
        let t = s.t();
        let m = self.m;
        self.rect(r(m.x, y, m.w - m.x, 46.), FAINT);
        self.rect(r(m.x, y, m.w - m.x, 1.), EDGE);
        let has_sql = mon.sql().is_some();
        let session = mon.session();
        let refusal = mon.refusal();
        let mut right = m.w - 12.;
        let kill_label = t("Kill session…", "Terminar sesión…");
        let kill_w = self.text_width(kill_label, 14.) + 28.;
        if mon.view != View::Top {
            right -= kill_w;
            let cmd = if session.is_some() && refusal.is_none() {
                Cmd::Monitor(Mon::Kill)
            } else {
                Cmd::Nothing
            };
            if cmd == Cmd::Nothing {
                self.round(r(right, y + 7., kill_w, 32.), FAINT, 5.);
                self.text(
                    r(right + 13., y + 13., kill_w - 18., 20.),
                    kill_label,
                    GRAY,
                    14.,
                    true,
                );
            } else {
                self.danger(r(right, y + 7., kill_w, 32.), kill_label, cmd);
            }
            right -= 8.;
        }
        for (icon, label, act) in [
            (
                "file-plus.svg",
                t("Open SQL in new tab", "Abrir SQL en pestaña nueva"),
                Mon::OpenSql,
            ),
            ("copy.svg", t("Copy SQL", "Copiar SQL"), Mon::Copy),
        ] {
            let w = self.text_width(label, 14.) + 42.;
            right -= w;
            self.tool(
                r(right, y + 8., w, 30.),
                icon,
                label,
                if has_sql {
                    Cmd::Monitor(act)
                } else {
                    Cmd::Nothing
                },
                if has_sql { BLUE } else { GRAY },
            );
            right -= 4.;
        }
        let summary = match (session, refusal) {
            (Some(_), Some(refusal)) => (refusal_text(refusal, t).to_string(), GOLD),
            (Some(session), None) => (
                format!(
                    "{} {} · {} · {} · {}",
                    t("Session", "Sesión"),
                    session.id,
                    session.login,
                    session.host,
                    session.program
                ),
                INK,
            ),
            (None, _) if mon.view == View::Top => (
                mon.snapshot
                    .as_ref()
                    .and_then(|s| s.top.get(mon.selected))
                    .map(|q| format!("{} {}", t("Query", "Consulta"), q.query_id))
                    .unwrap_or_default(),
                INK,
            ),
            _ => (String::new(), INK),
        };
        if right - m.x > 120. {
            self.text(
                r(m.x + 14., y + 14., right - m.x - 24., 19.),
                summary.0,
                summary.1,
                13.,
                false,
            );
        }
    }

    /// Kill session: the details of the session, before anything is sent.
    pub(super) fn kill_prompt(&mut self, s: &Studio, production: bool) {
        let t = s.t();
        let c = s.conn();
        let session = c
            .monitor_tab()
            .and_then(|tab| c.tabs[tab].monitor.as_ref())
            .and_then(|m| m.kill.clone())
            .unwrap_or_default();
        let (x, y, w) = self.dialog(if production { 208. } else { 318. });
        if production {
            self.text(
                r(x + 22., y + 18., w - 44., 26.),
                t(
                    "End a session on Production?",
                    "¿Terminar una sesión en Producción?",
                ),
                INK,
                18.,
                true,
            );
            let badge = self.environment_badge(x + 22., y + 58., c.environment(), t);
            self.text(
                r(x + 32. + badge, y + 58., w - 64. - badge, 20.),
                c.target(t),
                INK,
                13.5,
                true,
            );
            self.label(
                x + 22.,
                y + 96.,
                w - 44.,
                format!(
                    "{} {} · {} · {}",
                    t("Session", "Sesión"),
                    session.id,
                    session.login,
                    session.host
                ),
                INK,
            );
            self.label(
                x + 22.,
                y + 124.,
                w - 44.,
                t(
                    "Its work rolls back. Check the server before you end it.",
                    "Su trabajo se revierte. Revisa el servidor antes de terminarla.",
                ),
                DIM,
            );
            self.button(
                r(x + w - 342., y + 156., 100., 34.),
                t("Cancel", "Cancelar"),
                Cmd::Dismiss,
                false,
            );
            self.danger(
                r(x + w - 232., y + 156., 210., 34.),
                t("End on Production", "Terminar en Producción"),
                Cmd::Confirm,
            );
            return;
        }
        self.text(
            r(x + 22., y + 18., w - 44., 26.),
            format!(
                "{} {}?",
                t("End session", "¿Terminar la sesión"),
                session.id
            ),
            INK,
            18.,
            true,
        );
        let none = t("(none)", "(ninguno)");
        let or = |text: &str| {
            if text.is_empty() {
                none.to_string()
            } else {
                text.to_string()
            }
        };
        for (i, (label, value)) in [
            (t("Login", "Inicio de sesión"), or(&session.login)),
            (t("Host", "Equipo"), or(&session.host)),
            (t("Program", "Programa"), or(&session.program)),
            (t("Database", "Base de datos"), or(&session.database)),
            (
                t("Status", "Estado"),
                format!(
                    "{}{}{}",
                    session.status,
                    if session.command.is_empty() {
                        ""
                    } else {
                        " · "
                    },
                    session.command
                ),
            ),
            (
                t("Open transactions", "Transacciones abiertas"),
                session.open_transactions.to_string(),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let ly = y + 56. + i as f32 * 26.;
            self.text(r(x + 22., ly, 150., 20.), label, DIM, 13.5, false);
            self.text(r(x + 172., ly, w - 194., 20.), value, INK, 13.5, true);
        }
        self.label(
            x + 22.,
            y + 220.,
            w - 44.,
            t(
                "Its running statement stops and its open transaction rolls back.",
                "Su instrucción en curso se detiene y su transacción abierta se revierte.",
            ),
            DIM,
        );
        self.button(
            r(x + w - 302., y + 262., 100., 34.),
            t("Cancel", "Cancelar"),
            Cmd::Dismiss,
            false,
        );
        self.danger(
            r(x + w - 192., y + 262., 170., 34.),
            t("End session", "Terminar sesión"),
            Cmd::Confirm,
        );
    }
}

/// The Sessions view's cells, in its column order.
fn session_cells(session: &Session, t: Translate) -> Vec<(String, Tone, bool)> {
    let blocked = session.blocked_by != 0 && session.blocked_by != session.id;
    let status_tone = match session.status.as_str() {
        "running" | "runnable" => GREEN,
        "suspended" if blocked => RED,
        "suspended" => GOLD,
        _ => DIM,
    };
    let wait = if session.wait_type.is_empty() {
        String::new()
    } else {
        format!("{} · {}", session.wait_type, duration(session.wait_ms))
    };
    vec![
        (session.id.to_string(), INK, true),
        (session.login.clone(), INK, false),
        (session.host.clone(), INK, false),
        (session.program.clone(), INK, false),
        (session.database.clone(), INK, false),
        (session.status.clone(), status_tone, false),
        (session.command.clone(), INK, false),
        (wait, if blocked { RED } else { INK }, false),
        (
            if blocked {
                session.blocked_by.to_string()
            } else {
                String::new()
            },
            RED,
            true,
        ),
        (count(session.cpu_ms.max(0) as u64, t), INK, false),
        (count(session.reads.max(0) as u64, t), INK, false),
        (
            session.elapsed_ms.map(duration).unwrap_or_default(),
            INK,
            false,
        ),
        (first_line(&session.sql).to_string(), DIM, false),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_naturally() {
        assert_eq!(duration(0), "0 ms");
        assert_eq!(duration(812), "812 ms");
        assert_eq!(duration(48_210), "48.2 s");
        assert_eq!(duration(192_000), "3 min 12 s");
    }

    #[test]
    fn narrow_tabs_drop_optional_columns_first() {
        let columns = [
            col("A", 100., false),
            col("B", 100., true),
            col("C", 100., false),
            col("SQL", 0., false),
        ];
        let wide = layout(&columns, 0., 1000.);
        assert!(wide.iter().all(Option::is_some));
        assert_eq!(wide[3], Some((300., 700.)));
        let narrow = layout(&columns, 0., 420.);
        assert_eq!(
            narrow,
            [
                Some((0., 100.)),
                None,
                Some((100., 100.)),
                Some((200., 220.))
            ]
        );
    }
}
