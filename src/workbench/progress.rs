use super::Studio;
use crate::{
    chat::{self, Turn},
    studio::Ctx,
};
use sql_studio::{
    db::{Activity, ChatMessage},
    preferences::Translate,
};
use std::{
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};
use warpui::r#async::Timer;

pub struct Live {
    pub turn: Turn,
    pub started: Instant,
    phase: String,
    completed: Vec<String>,
    pub expanded: Option<bool>,
}

impl Live {
    pub fn new(question: ChatMessage, followup: bool) -> Self {
        Self {
            // The provisional turn never enters Chat::turns or its action map.
            turn: Turn::new(0, String::new(), question, String::new(), followup),
            started: Instant::now(),
            phase: "preparing".into(),
            completed: Vec::new(),
            expanded: None,
        }
    }

    pub fn label(&self, t: Translate) -> &'static str {
        Self::stage(&self.phase, t)
    }

    pub fn stage(phase: &str, t: Translate) -> &'static str {
        match phase {
            "catalog" => t("Read catalog", "Consultar catálogo"),
            "search" => t("Search tables and columns", "Buscar tablas y columnas"),
            "found" => t("Matches", "Coincidencias"),
            "columns" => t("Inspect columns", "Consultar columnas"),
            "fields" => t("Columns", "Columnas"),
            "keys" => t("Foreign keys", "Claves foráneas"),
            "round" => t("Model call", "Llamada al modelo"),
            "resume" => t("Retrying response", "Reintentando respuesta"),
            "summary" => t("Preparing answer", "Preparando respuesta"),
            "incomplete" => t("Task incomplete", "Tarea incompleta"),
            "validate" => t("Validate SQL", "Validar SQL"),
            "query" => t("Run SQL", "Ejecutar SQL"),
            "rows" => t("Rows returned", "Filas devueltas"),
            "retry" => t("Revise query", "Corregir consulta"),
            "blocked" => t("Blocked action", "Acción bloqueada"),
            "checking" => t("Checking sign-in", "Verificando sesión"),
            "connected" => t("Connected", "Conectado"),
            "sending" => t("Sending question", "Enviando pregunta"),
            "processing" => t("Processing request", "Procesando solicitud"),
            "thinking" => t("Thinking", "Pensando"),
            "writing" => t("Writing response", "Redactando respuesta"),
            "starting" => t("Starting assistant", "Iniciando asistente"),
            _ => t("Preparing request", "Preparando solicitud"),
        }
    }

    pub fn show_steps(&self) -> bool {
        self.expanded
            .unwrap_or(!self.turn.steps.is_empty() || self.turn.answer.content.is_empty())
    }

    pub fn steps(&self, t: Translate) -> impl Iterator<Item = &'static str> {
        self.completed
            .iter()
            .map(move |phase| Self::stage(phase, t))
    }

    pub fn advance(&mut self, events: Vec<Activity>) -> bool {
        let text = &mut self.turn.answer.content;
        let mut rewrite = false;
        let mut changed = false;
        for event in events {
            if let Some(grid) = event.grid.as_ref() {
                self.turn.results.push(chat::Preview::from_grid(
                    Some(grid),
                    self.started.elapsed().as_millis() as u64,
                ));
                changed = true;
                continue;
            }
            if matches!(
                event.phase.as_str(),
                "catalog"
                    | "search"
                    | "found"
                    | "columns"
                    | "fields"
                    | "keys"
                    | "round"
                    | "summary"
                    | "resume"
                    | "incomplete"
                    | "validate"
                    | "query"
                    | "rows"
                    | "retry"
                    | "blocked"
            ) {
                if matches!(
                    event.phase.as_str(),
                    "round" | "summary" | "resume" | "incomplete"
                ) {
                    text.clear();
                    self.turn.blocks.clear();
                }
                self.turn.steps.push(event.clone());
                changed = true;
            }
            if self.phase != event.phase {
                changed = true;
                let previous = std::mem::replace(&mut self.phase, event.phase);
                if self.completed.len() == 5 {
                    self.completed.remove(0);
                }
                self.completed.push(previous);
            }
            if self.phase == "writing"
                && let Some(delta) = event.text
            {
                text.push_str(&delta);
                rewrite = true;
            }
        }
        if !rewrite {
            return changed;
        }
        self.turn.blocks = chat::parse(text);
        true
    }
}

impl Studio {
    pub(super) fn watch_chat(ticket: u64, events: Receiver<Activity>, ctx: &mut Ctx<'_>) {
        let ui = ctx.spawner();
        ctx.spawn(
            async move {
                loop {
                    Timer::after(Duration::from_millis(120)).await;
                    let batch = events.try_iter().collect();
                    let active = ui
                        .spawn(move |s, ctx| {
                            let Some(chat) = s
                                .connections
                                .iter_mut()
                                .flat_map(|c| &mut c.tabs)
                                .map(|d| &mut d.chat)
                                .find(|chat| {
                                    chat.pending.as_ref().is_some_and(|(id, _)| *id == ticket)
                                })
                            else {
                                return false;
                            };
                            if let Some(live) = &mut chat.live
                                && live.advance(batch)
                            {
                                chat.layout.clear_live();
                            }
                            if s.desk.panel == Some(super::Panel::Chat)
                                && !s.desk.history.open
                                && s.doc()
                                    .chat
                                    .pending
                                    .as_ref()
                                    .is_some_and(|(id, _)| *id == ticket)
                            {
                                ctx.notify();
                            }
                            true
                        })
                        .await;
                    if !matches!(active, Ok(true)) {
                        break;
                    }
                }
            },
            |_, _, _| {},
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_round_replaces_a_rejected_proposal_but_keeps_steps_and_local_results() {
        let mut live = Live::new(
            ChatMessage {
                role: "user".into(),
                content: "Count".into(),
            },
            false,
        );
        let event = |phase: &str, text: &str| Activity {
            phase: phase.into(),
            text: Some(text.into()),
            grid: None,
        };
        live.advance(vec![event("writing", "wrong"), event("retry", "207")]);
        live.advance(vec![
            event("resume", "Incomplete reply"),
            event("round", "2/12"),
            event("query", "SELECT COUNT(*) FROM main.Orders"),
            Activity {
                phase: "grid".into(),
                text: None,
                grid: Some(sql_studio::db::Grid {
                    columns: vec!["total".into()],
                    rows: vec![vec![Some("60".into())]],
                    kinds: vec!["n".into()],
                    truncated: false,
                }),
            },
            event("writing", "fixed"),
        ]);
        assert!(live.show_steps());
        assert_eq!(live.turn.steps.len(), 4);
        assert_eq!(live.turn.answer.content, "fixed");
        assert_eq!(live.turn.results[0].rows[0][0].as_deref(), Some("60"));
        live.advance(vec![
            event("summary", "12/12"),
            event("writing", "Final answer"),
        ]);
        assert_eq!(live.turn.answer.content, "Final answer");
        assert_eq!(live.turn.results.len(), 1);
    }

    #[test]
    fn only_public_text_can_be_rendered_and_it_is_not_an_action() {
        let mut live = Live::new(
            ChatMessage {
                role: "user".into(),
                content: "test".into(),
            },
            false,
        );
        assert!(live.advance(vec![Activity {
            phase: "thinking".into(),
            grid: None,
            text: Some("private".into())
        }]));
        assert!(live.advance(vec![
            Activity {
                phase: "writing".into(),
                grid: None,
                text: Some("**visible".into())
            },
            Activity {
                phase: "writing".into(),
                grid: None,
                text: Some("**".into())
            }
        ]));
        assert!(!live.show_steps());
        assert_eq!(
            live.steps(|en, _| en).collect::<Vec<_>>(),
            ["Preparing request", "Thinking"]
        );
        assert_eq!(live.turn.answer.content, "**visible**");
        assert_eq!(live.turn.id, 0);
        assert_eq!(live.turn.blocks.len(), 1);
        assert!(live.turn.requested_query().is_none());
    }
}
