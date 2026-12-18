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
            for (j, (title, icon)) in [
                (t("Tables", "Tablas"), "table-2.svg"),
                (t("Views", "Vistas"), "panels-top-left.svg"),
                (t("Stored procedures", "Procedimientos"), "braces.svg"),
            ]
            .into_iter()
            .enumerate()
            {
                if conn.demo() && j == 2 {
                    continue;
                }
                let expanded = conn.folders[j];
                let group = &conn.groups[j];
                append(1, &|_| Entry {
                    level: 3,
                    arrow: Some(expanded),
                    icon: if expanded {
                        "folder-open.svg"
                    } else {
                        "folder.svg"
                    },
                    color: GOLD,
                    title: format!("{title} ({})", group.len()),
                    cmd: Cmd::Folder(j),
                    selected: false,
                });
                if expanded {
                    append(group.len(), &|row| {
                        let n = group[row];
                        let obj = &conn.objects[n];
                        Entry {
                            level: 4,
                            arrow: None,
                            icon,
                            color: DIM,
                            title: format!("{}.{}", obj.schema, obj.name),
                            cmd: Cmd::Object(n),
                            selected: conn.doc().previews(&conn.database, obj),
                        }
                    });
                }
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
            t("Object Explorer", "Explorador de objetos"),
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
        self.tool(
            r(6., TOP + 38., 101., 30.),
            "plug.svg",
            t("Connect", "Conectar"),
            Cmd::Connect,
            BLUE,
        );
        self.tool(
            r(m.x - 73., TOP + 38., 30., 30.),
            "unplug.svg",
            "",
            if s.conn().driver.is_some() || s.conn().opening.is_some() {
                Cmd::Disconnect
            } else {
                Cmd::Nothing
            },
            DIM,
        );
        self.tool(
            r(m.x - 39., TOP + 38., 30., 30.),
            "refresh-cw.svg",
            "",
            if s.conn().driver.is_some() {
                Cmd::Refresh
            } else {
                Cmd::Nothing
            },
            BLUE,
        );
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
            self.text(
                r(x + 40., y + 4., m.x - x - 47., 20.),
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
