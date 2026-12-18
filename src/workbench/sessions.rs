use super::{CLIENTS, Chat, Studio, next_turn_id};
use crate::{chat::Turn, studio::Ctx};
use sql_studio::{
    db::ChatMessage,
    history::{self, Change, Exchange, Id, Scope, Session},
};

#[derive(Default)]
pub struct History {
    pub open: bool,
    pub top: usize,
    pub sessions: Vec<Session>,
    pub busy: bool,
    pub temporary: bool,
    pub dirty: bool,
    queue: Vec<Change>,
}

impl Chat {
    pub fn active(&self) -> bool {
        self.pending.is_some() || self.live.is_some() || self.running()
    }

    pub fn snapshot(&mut self, scope: Scope) -> Session {
        let mut bytes = 0;
        let keep = self
            .turns
            .iter()
            .rev()
            .take(history::MAX_TURNS)
            .take_while(|turn| {
                bytes += turn.question.content.len() + turn.answer.content.len();
                bytes <= history::MAX_CHAT
            })
            .count();
        self.turns.drain(..self.turns.len() - keep);
        let (id, _) = *self
            .session
            .get_or_insert_with(|| (history::new_id(), scope));
        Session {
            id,
            scope,
            updated: chrono::Utc::now().timestamp_millis(),
            provider: CLIENTS[self.agent].into(),
            model: self.model.clone(),
            ask_only: self.ask_only,
            turns: self
                .turns
                .iter()
                .map(|turn| Exchange {
                    question: turn.question.content.clone(),
                    answer: turn.answer.content.clone(),
                    followup: turn.followup,
                })
                .collect(),
        }
    }

    fn restore(saved: &Session, database: &str) -> Option<Self> {
        let agent = CLIENTS.iter().position(|&p| p == saved.provider)?;
        let turns = saved
            .turns
            .iter()
            .map(|pair| {
                Turn::new(
                    next_turn_id(),
                    database.to_owned(),
                    ChatMessage {
                        role: "user".into(),
                        content: pair.question.clone(),
                    },
                    pair.answer.clone(),
                    pair.followup,
                )
            })
            .collect();
        Some(Self {
            agent,
            session: Some((saved.id, saved.scope)),
            model: saved.model.clone(),
            ask_only: saved.ask_only,
            turns,
            ..Default::default()
        })
    }
}

impl Studio {
    pub fn chat_scope(&self) -> Scope {
        history::scope(&self.conn().profile, &self.conn().database)
    }

    pub fn sessions(&self) -> impl Iterator<Item = &Session> {
        let scope = self.chat_scope();
        self.desk
            .history
            .sessions
            .iter()
            .filter(move |s| s.scope == scope)
    }

    pub(super) fn toggle_history(&mut self, ctx: &mut Ctx<'_>) {
        let history = &mut self.desk.history;
        history.open = !history.open;
        history.top = 0;
        if history.open {
            self.sync_history(ctx);
        }
    }

    pub(super) fn load_session(&mut self, id: Id, ctx: &mut Ctx<'_>) {
        if self.doc().chat.active() {
            return;
        }
        let scope = self.chat_scope();
        let Some(saved) = self
            .desk
            .history
            .sessions
            .iter()
            .find(|s| s.id == id && s.scope == scope)
        else {
            return;
        };
        if let Some(index) = self
            .conn()
            .tabs
            .iter()
            .position(|doc| doc.chat.session == Some((id, scope)))
        {
            self.conn_mut().active = index;
        } else if let Some(chat) = Chat::restore(saved, &self.conn().database) {
            self.doc_mut().chat = chat;
        } else {
            return;
        }
        self.desk.history.open = false;
        self.desk.approval = Default::default();
        self.grid_focus = false;
        self.check_account("status", ctx);
    }

    pub fn delete_session(&mut self, id: Id, ctx: &mut Ctx<'_>) {
        let scope = self.chat_scope();
        if !self.sessions().any(|s| s.id == id)
            || self
                .connections
                .iter()
                .flat_map(|c| &c.tabs)
                .any(|d| d.chat.session == Some((id, scope)) && d.chat.active())
        {
            return;
        }
        for doc in self.connections.iter_mut().flat_map(|c| &mut c.tabs) {
            if doc.chat.session == Some((id, scope)) {
                doc.chat = Chat {
                    agent: doc.chat.agent,
                    model: doc.chat.model.clone(),
                    ask_only: doc.chat.ask_only,
                    ..Default::default()
                };
            }
        }
        self.record_change(Change::Delete(id), ctx);
    }

    pub fn record_change(&mut self, change: Change, ctx: &mut Ctx<'_>) {
        let history = &mut self.desk.history;
        history::apply(&mut history.sessions, &change);
        if self.checking_ui {
            return;
        }
        // Pending saves supersede one another while the OS vault is locked.
        history.queue.retain(|old| match old {
            Change::Save(s) => {
                history.sessions.iter().any(|item| item.id == s.id)
                    && !matches!(&change, Change::Save(next) if next.id == s.id)
            }
            Change::Delete(_) => true,
        });
        history.dirty = true;
        history.queue.push(change);
        self.sync_history(ctx);
    }

    fn sync_history(&mut self, ctx: &mut Ctx<'_>) {
        let history = &mut self.desk.history;
        if self.checking_ui || history.busy {
            return;
        }
        history.busy = true;
        let batch = std::mem::take(&mut history.queue);
        ctx.spawn(history::sync(batch.clone()), move |s, result, ctx| {
            let history = &mut s.desk.history;
            history.busy = false;
            history.temporary = result.is_err();
            match result {
                Ok(mut records) => {
                    for change in &history.queue {
                        history::apply(&mut records, change);
                    }
                    history.sessions = records;
                    history.dirty = !history.queue.is_empty();
                    if !history.queue.is_empty() {
                        s.sync_history(ctx);
                    }
                }
                Err(_) => {
                    history.queue.splice(..0, batch);
                }
            }
            ctx.notify();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_has_no_authority_or_private_context() {
        let mut chat = Chat {
            agent: 1,
            model: Some("sonnet".into()),
            context: true,
            ..Default::default()
        };
        for n in 0..110 {
            chat.turns.push(Turn::new(
                n + 500,
                "db".into(),
                ChatMessage {
                    role: "user".into(),
                    content: format!("question {n}"),
                },
                "visible".into(),
                false,
            ));
        }
        let saved = chat.snapshot([1; 32]);
        assert_eq!(saved.turns.len(), history::MAX_TURNS);
        assert_eq!(saved.title(), "question 10");
        let mut restored = Chat::restore(&saved, "db").unwrap();
        assert_eq!(restored.agent, 1);
        assert_eq!(restored.model.as_deref(), Some("sonnet"));
        assert!(
            restored
                .turns
                .iter()
                .all(|turn| turn.steps.is_empty() && turn.results.is_empty())
        );
        assert!(!restored.active() && !restored.context && restored.execution.is_none());
        assert_eq!(restored.last(), Some("visible"));
        assert_ne!(restored.turns[0].id, chat.turns[0].id);
        assert_eq!(restored.snapshot([1; 32]).id, saved.id);
    }
}
