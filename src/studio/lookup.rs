//! Column types that an open dialog can use: the parameters dialog, for the
//! type of a variable compared with a column, and the Ask AI prompt, for the
//! schema it can include. They come from the same fixed,
//! parameterized metadata request as autocompletion, one object at a time and
//! only while the connection is idle, and they fill the same cache. The
//! user's own SQL never runs here.
use super::*;
use crate::suggest::column_key;

/// Tickets of these lookups. They count from 1 and never reach the bit that
/// marks the Activity Monitor's refreshes, so the monitor never mistakes one
/// for its own and waits for it like for any other lookup.
fn next_ticket() -> u64 {
    static TICKET: AtomicU64 = AtomicU64::new(1);
    TICKET.fetch_add(1, Ordering::Relaxed)
}

impl Connection {
    /// Nothing holds the session: no run, no lookup, no refresh of the
    /// Activity Monitor and no request waiting for one. Only then may a
    /// dialog's lookup start, so it never cancels or delays anything.
    fn lookup_free(&self) -> bool {
        !self.busy
            && !self.cancelling
            && self.opening.is_none()
            && self.lookup.is_none()
            && self.deferred.is_none()
    }
}

impl Studio {
    /// Catalog objects, as schema and name, whose columns a dialog wants.
    fn wanted_tables(&self) -> Vec<(String, String)> {
        let mut wanted = self.parameter_tables();
        wanted.extend(self.ask_tables());
        wanted
    }

    /// Starts the lookup of the next wanted object that is not cached yet.
    pub(crate) fn fetch_columns(&mut self, ctx: &mut Ctx<'_>) {
        let language = self.preferences.language;
        let wanted = self.wanted_tables();
        let c = self.conn_mut();
        if !c.lookup_free() {
            return;
        }
        let Some((schema, name)) = wanted
            .into_iter()
            .find(|(s, n)| !c.columns.contains_key(&column_key(&c.database, s, n)))
        else {
            return;
        };
        let key = column_key(&c.database, &schema, &name);
        let Some(driver) = &c.driver else {
            return;
        };
        let task = driver.send_localized(Request::Columns { schema, name }, language);
        let ticket = next_ticket();
        let id = c.id;
        c.busy = true;
        c.lookup = Some((ticket, key));
        ctx.spawn(task, move |s, result, ctx| {
            let Some(i) = s.index_of(id) else {
                return;
            };
            let c = &mut s.connections[i];
            let Some((_, key)) = c.lookup.take_if(|(n, _)| *n == ticket) else {
                return;
            };
            c.busy = false;
            c.cancelling = false;
            match result {
                Ok(reply) => {
                    if !reply.connected {
                        c.driver = None;
                    }
                    // A failed lookup caches an empty list until the next refresh.
                    if reply.connected && !reply.cancelled && reply.database.to_lowercase() == key.0
                    {
                        let columns = if reply.error.is_none() {
                            reply
                                .objects
                                .into_iter()
                                .filter(|o| o.kind == "column")
                                .map(|o| sql_studio::completion::Column {
                                    name: o.name,
                                    kind: o.schema,
                                })
                                .collect()
                        } else {
                            vec![]
                        };
                        c.columns.insert(key, columns);
                    }
                }
                Err(_) => c.driver = None,
            }
            // A run that waited for this lookup starts first.
            s.after_lookup(i, ctx);
            if s.current == i {
                s.refresh_parameter_types();
                s.fetch_columns(ctx);
            }
            ctx.notify();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::monitor::Monitor;
    use sql_studio::editor::Batch;
    use sql_studio::params::{Kind, Parameter};
    use sql_studio::preferences::Language;
    use sql_studio::profiles::Environment;

    fn server(environment: Environment) -> Connection {
        Connection::new(
            Profile {
                server: "prod-sql".into(),
                database: "Sales".into(),
                auth: Auth::Windows,
                environment,
                ..Profile::demo()
            },
            Language::En.translator(),
        )
    }

    fn bound(sql: &str) -> parameters::Bound {
        let p = Parameter::new("@id", Kind::Int, Some("7"), vec![0]).unwrap();
        parameters::Bound::new(0, &[Batch::from(sql)], vec![p])
    }

    #[test]
    fn a_dialog_lookup_waits_for_the_monitor_and_the_monitor_waits_for_it() {
        let mut c = server(Environment::Test);
        assert!(c.lookup_free());
        // The monitor's refresh holds the slot: the dialog's lookup waits.
        c.busy = true;
        c.lookup = Some((Monitor::new(false).ticket, Default::default()));
        assert!(!c.lookup_free() && !c.busy_for_monitor());
        // The dialog's lookup holds it: the monitor skips its refresh and
        // never takes the lookup for its own.
        c.lookup = Some((next_ticket(), Default::default()));
        assert!(!c.lookup_free() && c.busy_for_monitor());
        // A run that waits behind either keeps the slot until it starts.
        c.lookup = None;
        c.busy = false;
        c.deferred = Some(Deferred {
            tab: 0,
            request: Request::Query { batches: vec![] },
            new_query: None,
            run: None,
        });
        assert!(!c.lookup_free());
    }

    #[test]
    fn a_run_during_either_lookup_still_passes_the_gate_and_the_guard_with_its_values() {
        let sql = "UPDATE dbo.Orders SET Status = 'x' WHERE Id = @id;";
        for environment in [Environment::Test, Environment::Production] {
            for ticket in [next_ticket(), Monitor::new(false).ticket] {
                let mut c = server(environment);
                c.busy = true;
                c.lookup = Some((ticket, Default::default()));
                // The lookup makes way for the run, which still waits for the
                // run gate and, on Production, the guard.
                assert!(c.accepts() && c.gates_run());
                assert_eq!(c.guards_run(), environment == Environment::Production);
                // request_at defers the run behind the lookup. Its values stay
                // until it really leaves, then go with exactly its batches.
                c.bound = Some(bound(sql));
                c.deferred = Some(Deferred {
                    tab: 0,
                    request: Request::Query {
                        batches: vec![sql.into()],
                    },
                    new_query: None,
                    run: None,
                });
                // A second F5 meanwhile can't start, so it can't take them.
                assert!(!c.accepts() && !c.gates_run() && !c.guards_run());
                let Some(Deferred { request, .. }) = c.deferred.take() else {
                    unreachable!()
                };
                c.lookup = None;
                c.busy = false;
                let sent = c.bound_for(0, &request);
                assert_eq!(sent.len(), 1);
                assert_eq!(sent[0].value.as_deref(), Some("7"));
                assert!(c.bound.is_none());
            }
        }
    }
}
