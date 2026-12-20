use super::*;

impl Form {
    pub fn for_profile(p: &Profile) -> Self {
        Self {
            auth: p.auth,
            fields: [
                Editor::new(&p.server),
                Editor::new(&p.database),
                Editor::new(&p.user),
                Editor::default(),
            ],
            focus: if p.auth == Auth::Sql { 3 } else { 0 },
            trust: p.trust,
            forget_password: p.auth == Auth::Sql && !p.remember_password,
            environment: p.environment,
            ..Default::default()
        }
    }
}

impl Connection {
    fn connected(&mut self, bridge: Bridge, reply: Reply) {
        self.expanded = true;
        self.driver = Some(bridge);
        self.transactions = 0;
        self.database = reply.database;
        self.azure = reply.azure;
        self.set_catalog(reply.databases, reply.objects);
        let d = self.doc_mut();
        d.status = Status::Connected;
        if d.result.error.take().is_some() {
            d.output = Output::Table;
        }
    }

    pub fn disconnect(&mut self) {
        self.clear_pending_preview();
        self.opening = None;
        self.driver = None;
        self.transactions = 0;
        self.set_catalog(vec![], vec![]);
        self.expanded = false;
        self.doc_mut().status = Status::Disconnected;
    }

    /// The server as the explorer shows it, without the login. Empty for the sample.
    pub fn server_name(&self) -> String {
        if self.demo() {
            return String::new();
        }
        let p = &self.profile;
        let server = p.server.strip_prefix("tcp:").unwrap_or(&p.server);
        let server = server.strip_suffix(",1433").unwrap_or(server);
        if p.auth == Auth::Azure {
            server
                .strip_suffix(".database.windows.net")
                .unwrap_or(server)
        } else {
            server
        }
        .to_owned()
    }

    pub fn title(&self, t: Translate) -> String {
        if self.demo() {
            return t("Local sample (SQLite)", "Ejemplo local (SQLite)").into();
        }
        let p = &self.profile;
        let mut title = self.server_name();
        if !p.database.is_empty() {
            title.push_str(" · ");
            title.push_str(&p.database);
        }
        if !p.user.is_empty() {
            title.push_str(" · ");
            title.push_str(&p.user);
        }
        title
    }
}

fn checked(reply: anyhow::Result<Reply>, t: Translate) -> Result<Reply, String> {
    match reply {
        Ok(r) if r.connected && r.error.is_none() => Ok(r),
        Ok(r) => Err(r
            .error
            .unwrap_or_else(|| t("Unable to connect.", "No se estableció la conexión.").into())),
        Err(e) => Err(e.to_string()),
    }
}

impl Studio {
    pub fn load_connections(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        let profiles = self.store.load();
        let failed = profiles.is_err();
        self.connections = profiles
            .unwrap_or_default()
            .into_iter()
            .map(|p| Connection::new(p, t))
            .collect();
        self.restore = self.connections.iter().map(|c| c.id).collect();
        if self.connections.is_empty() {
            self.connections.push(Connection::empty(t));
        }
        self.current = self.connections.len() - 1;
        self.tree_top = self.current.saturating_sub(1);
        self.grid_focus = false;
        if failed {
            self.error(t(
                "Could not load saved connections. Check connections.json.",
                "No se pudieron cargar las conexiones. Revisa connections.json.",
            ));
        }
        // Microsoft's Windows account picker needs an already drawn owner window.
        if cfg!(windows) && self.connections.iter().any(|c| c.profile.auth.is_entra()) {
            let (tx, rx) = futures::channel::oneshot::channel();
            let ready = std::cell::RefCell::new(Some(tx));
            ctx.on_next_frame_drawn(move || {
                if let Some(tx) = ready.take() {
                    let _ = tx.send(());
                }
            });
            ctx.spawn(rx, |s, _, ctx| {
                s.restore_next(ctx);
                ctx.notify();
            });
        } else {
            self.restore_next(ctx);
        }
    }

    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.connections.iter().position(|c| c.id == id)
    }

    pub fn new_tab(&mut self, index: usize) {
        let name = format!("{}{}.sql", self.t()("Query", "Consulta"), self.next_tab);
        self.next_tab += 1;
        self.connections[index].add_tab(Document::new(name, ""));
        if index == self.current {
            self.grid_focus = false;
        }
    }

    pub fn new_here(&mut self, ctx: &mut Ctx<'_>) {
        self.conn_mut().clear_pending_preview();
        if let Some(database) = self.context_database.take() {
            if self.conn().busy
                || self.conn().driver.is_none()
                || !self.conn().databases.contains(&database)
            {
                return;
            }
            if self.conn().database != database {
                self.request_at(
                    self.current,
                    self.conn().active,
                    Request::Catalog {
                        database: database.clone(),
                    },
                    Some(database),
                    ctx,
                );
                return;
            }
        }
        self.new_tab(self.current);
        self.reconnect(self.current, true, ctx);
    }

    fn persist(&self, exclude: Option<u64>) -> anyhow::Result<()> {
        let profiles: Vec<_> = self
            .connections
            .iter()
            .filter(|c| !c.scratch() && Some(c.id) != exclude)
            .map(|c| &c.profile)
            .collect();
        self.store.save(&profiles)
    }

    fn persist_or_warn(&mut self) {
        if self.persist(None).is_err() {
            self.error(self.t()(
                "Could not save connections. Check file permissions and connections.json.",
                "No se pudieron guardar las conexiones. Revisa los permisos y connections.json.",
            ));
        }
    }

    pub fn remove_connection(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        let id = self.conn().id;
        if self.conn().scratch() {
            return;
        }
        if self.conn().profile.remember_password {
            let profile = self.conn().profile.clone();
            self.vault_task(
                ctx,
                move || profile.forget_password().is_ok(),
                move |s, ok, ctx| {
                    if ok {
                        s.finish_removal(id, ctx);
                    } else {
                        s.error(t(
                            "Unlock the system credential store and try deleting again.",
                            "Desbloquea el almacén de credenciales e intenta eliminar de nuevo.",
                        ));
                    }
                },
            );
        } else {
            self.finish_removal(id, ctx);
        }
    }

    fn finish_removal(&mut self, id: u64, ctx: &mut Ctx<'_>) {
        let t = self.t();
        let Some(index) = self.index_of(id) else {
            return;
        };
        if self.persist(Some(id)).is_err() {
            return self.error(t(
                "Could not remove the saved connection.",
                "No se pudo eliminar la conexión guardada.",
            ));
        }
        self.restore.retain(|v| *v != id);
        self.connections.remove(index);
        if self.connections.is_empty() {
            self.connections.push(Connection::empty(t));
        }
        self.current = if index < self.current {
            self.current - 1
        } else {
            self.current.min(self.connections.len() - 1)
        };
        self.grid_focus = false;
        self.tree_top = 0;
        self.restore_next(ctx);
    }

    // Keychain and Secret Service can prompt for permission. Keep the UI thread free.
    fn vault_task(
        &mut self,
        ctx: &mut Ctx<'_>,
        work: impl FnOnce() -> bool + Send + 'static,
        done: impl FnOnce(&mut Self, bool, &mut Ctx<'_>) + 'static,
    ) {
        let (tx, rx) = futures::channel::oneshot::channel();
        self.updating_vault = true;
        let task = std::thread::Builder::new()
            .name("sql-credentials".into())
            .spawn(move || {
                let _ = tx.send(work());
            });
        if task.is_err() {
            self.updating_vault = false;
            done(self, false, ctx);
            return;
        }
        ctx.spawn(rx, move |s, result, ctx| {
            s.updating_vault = false;
            done(s, result.unwrap_or(false), ctx);
            ctx.notify();
        });
    }

    /// Tags the current saved connection. The sample and scratch tabs have no tag.
    pub fn set_environment(&mut self, environment: Environment) {
        let c = self.conn_mut();
        if c.demo() || c.scratch() || c.profile.environment == environment {
            return;
        }
        c.profile.environment = environment;
        self.persist_or_warn();
    }

    fn add_profile(&mut self, profile: Profile) -> usize {
        let t = self.t();
        let mut c = Connection::new(profile, t);
        if self.conn().scratch() {
            let prev = self.conn_mut();
            if prev.tabs.len() > 1 || prev.doc().dirty || !prev.doc().editor.text.is_empty() {
                c.tabs = std::mem::take(&mut prev.tabs);
                c.active = prev.active;
            }
            *prev = c;
            self.current
        } else {
            self.connections.push(c);
            self.connections.len() - 1
        }
    }

    pub fn sample(&mut self, ctx: &mut Ctx<'_>) {
        self.current = if let Some(i) = self.connections.iter().position(Connection::demo) {
            i
        } else {
            let i = self.add_profile(Profile::demo());
            self.persist_or_warn();
            i
        };
        self.reconnect(self.current, true, ctx);
    }

    // Restore saved sessions in the background without stealing focus or replaying scripts.
    // Limit simultaneous worker processes and show only one Microsoft sign-in at a time.
    pub fn restore_next(&mut self, ctx: &mut Ctx<'_>) {
        while !self.restore.is_empty()
            && self
                .connections
                .iter()
                .filter(|c| c.opening.is_some())
                .count()
                < 3
        {
            let microsoft = self
                .connections
                .iter()
                .any(|c| c.profile.auth.is_entra() && c.opening.is_some());
            let Some(n) = self.restore.iter().position(|&id| {
                !microsoft
                    || self
                        .index_of(id)
                        .is_none_or(|i| !self.connections[i].profile.auth.is_entra())
            }) else {
                break;
            };
            let id = self.restore.remove(n).unwrap();
            if let Some(i) = self.index_of(id) {
                self.reconnect(i, false, ctx);
            }
        }
    }

    pub fn reconnect(&mut self, index: usize, interactive: bool, ctx: &mut Ctx<'_>) {
        let t = self.t();
        let c = &mut self.connections[index];
        if interactive {
            c.expanded = true;
        }
        if c.scratch() || c.driver.is_some() || c.opening.is_some() || c.busy {
            return;
        }
        let id = c.id;
        self.restore.retain(|v| *v != id);
        if c.profile.auth == Auth::Sql && !c.profile.remember_password {
            c.doc_mut().status = Status::Disconnected;
            if interactive {
                self.form = Some(Form::for_profile(&c.profile));
            }
            return;
        }
        let driver = match Bridge::open(t) {
            Ok(d) => d,
            Err(e) => {
                self.reconnect_failed(index, interactive, e.to_string());
                return;
            }
        };
        let task = driver.reconnect(c.profile.clone(), self.preferences.language);
        static NEXT_OPEN: AtomicU64 = AtomicU64::new(1);
        let ticket = NEXT_OPEN.fetch_add(1, Ordering::Relaxed);
        c.opening = Some((ticket, driver));
        ctx.spawn(task, move |s, reply, ctx| {
            let Some(i) = s.index_of(id) else {
                return;
            };
            let c = &mut s.connections[i];
            if !matches!(c.opening, Some((n, _)) if n == ticket) {
                return;
            }
            let (_, driver) = c.opening.take().unwrap();
            match checked(reply, t) {
                Ok(r) => {
                    c.connected(driver, r);
                    if !interactive
                        && c.demo()
                        && c.active == 0
                        && s.current == i
                        && !c.doc().dirty
                        && c.doc().editor.text == DEMO_QUERY
                        && c.doc().editor.selection().is_empty()
                    {
                        s.run_script(false, ctx);
                    }
                }
                Err(e) => s.reconnect_failed(i, interactive, e),
            }
            s.restore_next(ctx);
            ctx.notify();
        });
    }

    fn reconnect_failed(&mut self, i: usize, interactive: bool, message: String) {
        let d = self.connections[i].doc_mut();
        d.status = Status::Failed;
        d.result.error = Some(message.clone());
        d.output = Output::Messages;
        d.reset_grid();
        if self.current == i {
            self.show_output = true;
            if interactive
                && !self.conn().demo()
                && self.form.is_none()
                && self.confirm.is_none()
                && !self.about
            {
                let mut form = Form::for_profile(&self.conn().profile);
                form.error = message;
                self.menu = None;
                self.form = Some(form);
            }
        }
    }

    pub fn connect(&mut self, ctx: &mut Ctx<'_>) {
        if self.pending.is_some() {
            return;
        }
        let t = self.t();
        let Some(form) = &mut self.form else {
            return;
        };
        let (mut profile, password) = match form.login(t) {
            Ok(login) => login,
            Err(e) => return self.error(e),
        };
        if self.checking_ui {
            profile.remember_password = false;
        }
        let saved = profile.remember_password.then(|| password.clone());
        let request = profile.request(password);
        if let Some(i) = self
            .connections
            .iter()
            .position(|c| c.profile.same_login(&profile))
            && (self.connections[i].driver.is_some()
                || self.connections[i].opening.is_some()
                || self.connections[i].busy)
        {
            self.form = None;
            self.current = i;
            self.conn_mut().expanded = true;
            return;
        }
        let driver = match Bridge::open(t) {
            Ok(d) => d,
            Err(e) => return self.error(e.to_string()),
        };
        let task = driver.send_localized(request, self.preferences.language);
        self.pending = Some(driver);
        self.attempt += 1;
        let attempt = self.attempt;
        ctx.spawn(task, move |s, reply, ctx| {
            if attempt != s.attempt {
                return;
            }
            let Some(bridge) = s.pending.take() else {
                return;
            };
            match checked(reply, t) {
                Ok(r) => s.save_login(profile, saved, bridge, r, ctx),
                Err(e) => s.error(e),
            }
            ctx.notify();
        });
    }

    fn save_login(
        &mut self,
        mut profile: Profile,
        password: Option<String>,
        bridge: Bridge,
        reply: Reply,
        ctx: &mut Ctx<'_>,
    ) {
        let old = self
            .connections
            .iter()
            .find(|c| c.profile.same_login(&profile))
            .map(|c| &c.profile)
            .filter(|p| p.remember_password);
        if password.is_none() && old.is_none() {
            self.complete_login(profile, bridge, reply);
            return;
        }
        let replacing = old.is_some();
        let remove = old
            .filter(|p| p.trust != profile.trust || password.is_none())
            .cloned();
        let dest = profile.clone();
        self.vault_task(
            ctx,
            move || {
                if let Some(p) = remove
                    && p.forget_password().is_err()
                {
                    return false;
                }
                password.is_none_or(|secret| dest.store_password(&secret).is_ok())
            },
            move |s, ok, _| {
                if !ok && replacing {
                    // Keep the old credential address available for a retry or explicit deletion.
                    return s.error(s.t()(
                        "Unlock the system credential store and try again.",
                        "Desbloquea el almacén de credenciales e intenta de nuevo.",
                    ));
                }
                if !ok {
                    profile.remember_password = false;
                }
                s.complete_login(profile, bridge, reply);
                if !ok {
                    s.error(s.t()(
                        "Connected, but the password could not be saved. Enter it next time.",
                        "Conectado, pero no se guardó la contraseña. Escríbela la próxima vez.",
                    ));
                }
            },
        );
    }

    fn complete_login(&mut self, profile: Profile, bridge: Bridge, reply: Reply) {
        self.form = None;
        self.grid_focus = false;
        // Never replace a session that still has an open transaction.
        if let Some(i) = self
            .connections
            .iter()
            .position(|c| c.profile.same_login(&profile) && c.transactions > 0)
        {
            drop(bridge);
            self.current = i;
            self.confirm = Some(Cmd::Transactions);
            return;
        }
        self.current = if let Some(i) = self
            .connections
            .iter()
            .position(|c| c.profile.same_login(&profile))
        {
            self.connections[i].profile = profile;
            i
        } else {
            self.add_profile(profile)
        };
        self.conn_mut().connected(bridge, reply);
        self.tree_top = self.current.saturating_sub(1);
        self.persist_or_warn();
    }
}
