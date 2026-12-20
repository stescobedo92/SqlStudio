use super::*;

struct Entry {
    level: usize,
    arrow: Option<bool>,
    icon: &'static str,
    color: Tone,
    title: String,
    cmd: Cmd,
    selected: bool,
}

// Las ramas con miles de objetos se saltan por intervalos, incluso al mover el ratón.
fn entries(s: &Studio, visible: std::ops::Range<usize>) -> (usize, Vec<Entry>) {
    let t = s.t();
    let mut rows = Vec::with_capacity(visible.len());
    let mut offset = 0;
    let mut append = |n: usize, build: &dyn Fn(usize) -> Entry| {
        let first = visible.start.saturating_sub(offset).min(n);
        let end = visible.end.saturating_sub(offset).min(n);
        rows.extend((first..end).map(build));
        offset += n;
    };
    for (i, conn) in s.connections.iter().enumerate() {
        if conn.scratch() {
            continue;
        }
        let open = i == s.current && conn.expanded && conn.driver.is_some();
        append(1, &|_| Entry {
            level: 0,
            arrow: Some(open),
            icon: "server.svg",
            color: if conn.opening.is_some() {
                GOLD
            } else if conn.driver.is_some() {
                GREEN
            } else {
                GRAY
            },
            title: conn.title(t),
            cmd: Cmd::Session(i),
            selected: i == s.current && !open,
        });
        if !open {
            continue;
        }
        append(1, &|_| Entry {
            level: 1,
            arrow: Some(conn.databases_open),
            icon: "folder-open.svg",
            color: GOLD,
            title: t("Databases", "Bases de datos").into(),
            cmd: Cmd::Databases,
            selected: false,
        });
        if !conn.databases_open {
            continue;
        }
        for (db_idx, db) in conn.databases.iter().enumerate() {
            let current = db == &conn.database;
            append(1, &|_| Entry {
                level: 2,
                arrow: Some(current),
                icon: "database.svg",
                color: BLUE,
                title: db.clone(),
                cmd: Cmd::Database(db_idx),
                selected: current,
            });
            if !current {
                continue;
            }
            use Report::*;
            let folders: &[(usize, usize, &str, &[Report])] = &[
                (
                    8,
                    3,
                    t("Database Diagrams", "Diagramas de base de datos"),
                    &[Diagrams, Relations],
                ),
                (0, 3, t("Tables", "Tablas"), &[]),
                (1, 3, t("Views", "Vistas"), &[]),
                (
                    9,
                    3,
                    t("External Resources", "Recursos externos"),
                    &[External, ExternalTables],
                ),
                (3, 3, t("Synonyms", "Sinónimos"), &[]),
                (7, 3, t("Programmability", "Programación"), &[]),
                (2, 4, t("Stored procedures", "Procedimientos"), &[]),
                (4, 4, t("Functions", "Funciones"), &[]),
                (5, 4, t("Sequences", "Secuencias"), &[]),
                (6, 4, t("Triggers", "Desencadenadores"), &[]),
                (15, 4, t("Types", "Tipos"), &[Types]),
                (10, 3, "Query Store", &[Store, Slow]),
                (11, 3, t("Extended Events", "Eventos extendidos"), &[Events]),
                (12, 3, "XEvent Profiler", &[RecentEvents, Profiler]),
                (13, 3, t("Storage", "Almacenamiento"), &[Files, Partitions]),
                (
                    14,
                    3,
                    t("Security", "Seguridad"),
                    &[Users, Roles, Schemas, Permissions],
                ),
            ];
            for &(j, level, title, reports) in folders {
                if conn.demo() && j >= 2 || level == 4 && !conn.folders[7] {
                    continue;
                }
                let expanded = conn.folders[j];
                let group = conn.groups.get(j);
                append(1, &|_| Entry {
                    level,
                    arrow: Some(expanded),
                    icon: if expanded {
                        "folder-open.svg"
                    } else {
                        "folder.svg"
                    },
                    color: GOLD,
                    title: group
                        .map_or_else(|| title.to_owned(), |g| format!("{title} ({})", g.len())),
                    cmd: Cmd::Folder(j),
                    selected: false,
                });
                if !expanded {
                    continue;
                }
                if let Some(group) = group {
                    let expanded = conn
                        .members
                        .as_ref()
                        .and_then(|(n, items)| group.binary_search(n).ok().map(|at| (at, items)));
                    let count = expanded.map_or(0, |(_, items)| items.len());
                    append(group.len() + count, &|row| {
                        let mut offset = row;
                        if let Some((at, items)) = expanded
                            && row > at
                        {
                            if let Some(member) = items.get(row - at - 1) {
                                return Entry {
                                    level: level + 2,
                                    arrow: None,
                                    icon: if member.kind == "PK" {
                                        "lock.svg"
                                    } else {
                                        "rows-3.svg"
                                    },
                                    color: if member.kind == "PK" { GOLD } else { DIM },
                                    title: format!("{} · {}", member.name, member.schema),
                                    cmd: Cmd::Inspect(group[at]),
                                    selected: false,
                                };
                            }
                            offset -= count;
                        }
                        let n = group[offset];
                        let obj = &conn.objects[n];
                        Entry {
                            level: level + 1,
                            arrow: (j <= 1).then_some(expanded.is_some_and(|(at, _)| at == offset)),
                            icon: match j {
                                0 => "table-2.svg",
                                1 => "panels-top-left.svg",
                                _ => "braces.svg",
                            },
                            color: DIM,
                            title: format!("{}.{}", obj.schema, obj.name),
                            cmd: Cmd::Object(n),
                            selected: conn.doc().previews(&conn.database, obj),
                        }
                    });
                }
                append(reports.len(), &|row| {
                    let report = reports[row];
                    Entry {
                        level: level + 1,
                        arrow: None,
                        icon: "file-code.svg",
                        color: DIM,
                        title: report.label(t).into(),
                        cmd: Cmd::Report(report),
                        selected: false,
                    }
                });
            }
        }
    }
    (offset, rows)
}

pub(crate) fn tree_len(s: &Studio) -> usize {
    entries(s, 0..0).0
}

impl Canvas<'_> {
    pub(super) fn explorer(&mut self, s: &Studio) {
        let t = s.t();
        let m = self.m;
        if m.x == 0. {
            return;
        }
        self.rect(r(0., TOP, m.x, m.end - TOP), EXPLORER);
        self.rect(r(0., TOP, m.x - 1., 34.), TREE_HEADER);
        self.text(
            r(12., TOP + 8., m.x - 42., 22.),
            if s.conn().filter.is_empty() {
                t("Object Explorer", "Explorador de objetos").to_owned()
            } else {
                format!("{} · {}", t("Filter", "Filtro"), s.conn().filter)
            },
            INK,
            14.,
            true,
        );
        self.tool(
            r(m.x - 33., TOP + 3., 28., 28.),
            "panel-left.svg",
            "",
            Cmd::ToggleTree,
            DIM,
        );
        let c = s.conn();
        let ready = c.driver.is_some() && !c.busy;
        let wide = m.x >= 295.;
        let width = if wide { 100. } else { 32. };
        self.tool(
            r(6., TOP + 38., width, 30.),
            "plug.svg",
            if wide { t("Connect", "Conectar") } else { "" },
            Cmd::Connect,
            BLUE,
        );
        let mut x = width + 8.;
        for (icon, cmd, color, enabled) in [
            (
                "unplug.svg",
                Cmd::Disconnect,
                DIM,
                c.driver.is_some() || c.opening.is_some(),
            ),
            ("square.svg", Cmd::Stop, RED, c.busy),
            (
                "filter.svg",
                Cmd::Tool(Tool::Prompt(Dialog::Filter)),
                if c.filter.is_empty() { DIM } else { BLUE },
                ready,
            ),
            ("refresh-cw.svg", Cmd::Refresh, BLUE, ready),
            (
                "panels-top-left.svg",
                Cmd::Report(Report::Details),
                DIM,
                ready,
            ),
            (
                "activity.svg",
                Cmd::Report(Report::Activity),
                GREEN,
                ready && !c.demo(),
            ),
            (
                "database.svg",
                Cmd::Tool(Tool::Prompt(Dialog::Database)),
                BLUE,
                ready && !c.demo(),
            ),
        ] {
            if x + 26. > m.x - 4. {
                break;
            }
            self.tool(
                r(x, TOP + 38., 26., 30.),
                icon,
                "",
                if enabled { cmd } else { Cmd::Nothing },
                if enabled { color } else { GRAY },
            );
            x += 26.;
        }
        self.rect(r(0., TOP + 72., m.x, 1.), EDGE);
        let total = tree_len(s);
        if total == 0 {
            self.label(
                16.,
                TOP + 88.,
                m.x - 28.,
                t("No saved connections", "Sin conexiones guardadas"),
                DIM,
            );
        }
        let top = s.tree_top.min(total.saturating_sub(m.tree_rows));
        let (_, rows) = entries(s, top..top + m.tree_rows);
        for (n, item) in rows.iter().enumerate() {
            let y = TOP + 78. + n as f32 * TREE_ROW;
            let area = r(0., y, m.x - 4., TREE_ROW);
            self.hit(area, item.cmd);
            let x = 8. + item.level as f32 * 16.;
            if item.selected || self.hot(item.cmd) {
                self.rect(area, if item.selected { SELECTED } else { TREE_HOT });
            }
            if let Some(expanded) = item.arrow {
                if let Cmd::Object(i) = item.cmd {
                    self.hit(r(x - 3., y, 20., TREE_ROW), Cmd::Expand(i));
                }
                self.icon(
                    x,
                    y + 6.,
                    if expanded {
                        "chevron-down.svg"
                    } else {
                        "chevron-right.svg"
                    },
                    DIM,
                    14.,
                );
            }
            self.icon(x + 17., y + 5., item.icon, item.color, 16.);
            let reserved = match item.cmd {
                Cmd::Session(i) => self.session_marks(s, i, y),
                _ => 0.,
            };
            self.text(
                r(x + 40., y + 4., m.x - x - 47. - reserved, 20.),
                &item.title,
                if item.selected { BLUE } else { INK },
                13.5,
                item.level == 0 || item.selected,
            );
        }
        if total > m.tree_rows {
            self.scroller(
                m.x - 8.,
                TOP + 78.,
                m.end - TOP - 80.,
                top,
                m.tree_rows,
                total,
            );
        }
        self.rect(
            r(m.x - 4., TOP, 4., m.end - TOP),
            if self.hot(Cmd::SplitX) { BLUE } else { EDGE },
        );
        self.hit(r(m.x - 6., TOP, 6., m.end - TOP), Cmd::SplitX);
    }
}
