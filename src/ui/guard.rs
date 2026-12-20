use super::*;
use crate::studio::{Form, transaction_count};
use sql_studio::profiles::Environment;

/// Production red, Test amber, Development green, with text that keeps its
/// contrast on the light and dark themes.
pub(super) fn environment_tones(environment: Environment) -> Option<(Tone, Tone)> {
    match environment {
        Environment::None => None,
        Environment::Development => Some((ENV_DEVELOPMENT, WHITE)),
        Environment::Test => Some((ENV_TEST, ENV_TEST_TEXT)),
        Environment::Production => Some((ENV_PRODUCTION, WHITE)),
    }
}

impl Canvas<'_> {
    pub(super) fn text_width(&self, text: &str, size: f32) -> f32 {
        let widths = self.fonts.prose_widths;
        let sum: f32 = text
            .chars()
            .map(|c| widths.get(c as usize).copied().unwrap_or(9.))
            .sum();
        // Badges use semibold text, slightly wider than the measured regular face.
        sum * size / 14. * 1.08
    }

    /// A pill with a light outline that stands out on any status bar color. Returns its width.
    pub(super) fn badge(
        &mut self,
        x: f32,
        y: f32,
        label: &str,
        tones: (Tone, Tone),
        cmd: Cmd,
    ) -> f32 {
        let w = self.text_width(label, 12.) + 18.;
        self.round(r(x - 1., y - 1., w + 2., 22.), WHITE, 6.);
        self.round(r(x, y, w, 20.), tones.0, 5.);
        self.text(r(x + 9., y + 2., w - 12., 17.), label, tones.1, 12., true);
        if cmd != Cmd::Nothing {
            self.hit(r(x, y, w, 20.), cmd);
        }
        w
    }

    pub(super) fn environment_badge(
        &mut self,
        x: f32,
        y: f32,
        environment: Environment,
        t: Translate,
    ) -> f32 {
        environment_tones(environment).map_or(0., |tones| {
            self.badge(
                x,
                y,
                &environment.label(t).to_uppercase(),
                tones,
                Cmd::Nothing,
            )
        })
    }

    /// Status bar badges for the active connection. Returns where the status text starts.
    pub(super) fn session_badges(&mut self, s: &Studio, x: f32, y: f32) -> f32 {
        let t = s.t();
        let c = s.conn();
        let mut x = x;
        let w = self.environment_badge(x, y, c.environment(), t);
        if w > 0. {
            x += w + 8.;
        }
        if c.transactions > 0 {
            let label = transaction_count(c.transactions, t);
            x += self.badge(x, y, &label, (OPEN_TRANSACTION, WHITE), Cmd::Transactions) + 8.;
        }
        x
    }

    pub(super) fn danger(&mut self, a: Area, title: &str, cmd: Cmd) {
        self.round(
            a,
            if self.hot(cmd) {
                FAILURE
            } else {
                ENV_PRODUCTION
            },
            5.,
        );
        self.text(
            r(a.x + 13., a.y + 7., a.w - 18., 22.),
            title,
            WHITE,
            14.,
            true,
        );
        self.hit(a, cmd);
    }

    pub(super) fn dialog(&mut self, h: f32) -> (f32, f32, f32) {
        let w = (self.m.w - 24.).min(500.);
        let x = ((self.m.w - w) / 2.).round();
        let y = ((self.m.h - h) / 2.).round();
        self.panel(r(x, y, w, h));
        (x, y, w)
    }

    pub(super) fn production_prompt(&mut self, s: &Studio) {
        let t = s.t();
        let (x, y, w) = self.dialog(208.);
        self.text(
            r(x + 22., y + 18., w - 44., 26.),
            t("Run on Production?", "¿Ejecutar en Producción?"),
            INK,
            18.,
            true,
        );
        if let Some(c) = s.guarded() {
            let badge = self.environment_badge(x + 22., y + 58., c.environment(), t);
            self.text(
                r(x + 32. + badge, y + 58., w - 64. - badge, 20.),
                c.target(t),
                INK,
                13.5,
                true,
            );
        }
        self.label(
            x + 22.,
            y + 96.,
            w - 44.,
            t(
                "SQL Studio could not confirm that this script only reads.",
                "SQL Studio no pudo confirmar que este script solo lee.",
            ),
            DIM,
        );
        self.label(
            x + 22.,
            y + 120.,
            w - 44.,
            t(
                "Check the server and database before you run it.",
                "Revisa el servidor y la base de datos antes de ejecutarlo.",
            ),
            DIM,
        );
        self.button(
            r(x + w - 330., y + 156., 100., 34.),
            t("Cancel", "Cancelar"),
            Cmd::Dismiss,
            false,
        );
        self.danger(
            r(x + w - 220., y + 156., 198., 34.),
            t("Run on Production", "Ejecutar en Producción"),
            Cmd::Confirm,
        );
    }

    pub(super) fn transaction_prompt(&mut self, s: &Studio, cmd: Cmd) {
        let t = s.t();
        let c = s.conn();
        let (x, y, w) = self.dialog(208.);
        let title = match cmd {
            Cmd::Disconnect => t(
                "Disconnect with an open transaction?",
                "¿Desconectar con una transacción abierta?",
            ),
            Cmd::Remove => t(
                "Delete with an open transaction?",
                "¿Eliminar con una transacción abierta?",
            ),
            _ => t(
                "End the open transaction?",
                "¿Terminar la transacción abierta?",
            ),
        };
        self.text(r(x + 22., y + 18., w - 44., 26.), title, INK, 18., true);
        let badge = self.badge(
            x + 22.,
            y + 58.,
            &transaction_count(c.transactions, t),
            (OPEN_TRANSACTION, WHITE),
            Cmd::Nothing,
        );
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
            t(
                "Commit keeps the changes. Roll back discards them.",
                "Confirmar guarda los cambios. Revertir los descarta.",
            ),
            DIM,
        );
        let next = if c.busy {
            t(
                "Wait for the running query to finish.",
                "Espera a que termine la consulta en curso.",
            )
        } else {
            match cmd {
                Cmd::Disconnect => t(
                    "Then SQL Studio closes the session.",
                    "Después SQL Studio cierra la sesión.",
                ),
                Cmd::Remove => t(
                    "Then you can confirm the deletion.",
                    "Después podrás confirmar la eliminación.",
                ),
                _ => t(
                    "The session stays open either way.",
                    "La sesión sigue abierta en ambos casos.",
                ),
            }
        };
        self.label(
            x + 22.,
            y + 120.,
            w - 44.,
            next,
            if c.busy { RED } else { DIM },
        );
        let enabled = |cmd| if c.busy { Cmd::Nothing } else { cmd };
        // Spanish names the transaction, apart from the Git panel's Confirmar.
        let (roll_back, commit) = (
            t("Roll back", "Revertir transacción"),
            t("Commit", "Confirmar transacción"),
        );
        let fit = |label: &str, least: f32| least.max(self.text_width(label, 14.) + 28.);
        let (back_w, commit_w) = (fit(roll_back, 112.), fit(commit, 108.));
        let commit_x = x + w - 22. - commit_w;
        let back_x = commit_x - 10. - back_w;
        self.button(
            r(back_x - 110., y + 156., 100., 34.),
            t("Cancel", "Cancelar"),
            Cmd::Dismiss,
            false,
        );
        self.button(
            r(back_x, y + 156., back_w, 34.),
            roll_back,
            enabled(Cmd::Transaction(false)),
            false,
        );
        self.button(
            r(commit_x, y + 156., commit_w, 34.),
            commit,
            enabled(Cmd::Transaction(true)),
            true,
        );
    }

    pub(super) fn exit_prompt(&mut self, s: &Studio) {
        let t = s.t();
        let (x, y, w) = self.dialog(184.);
        self.text(
            r(x + 22., y + 18., w - 44., 26.),
            t(
                "Roll back open transactions?",
                "¿Revertir las transacciones abiertas?",
            ),
            INK,
            18.,
            true,
        );
        let sessions = s.open_transactions();
        self.label(
            x + 22.,
            y + 62.,
            w - 44.,
            format!(
                "{sessions} {}",
                if sessions == 1 {
                    t(
                        "connection has an open transaction.",
                        "conexión tiene una transacción abierta.",
                    )
                } else {
                    t(
                        "connections have open transactions.",
                        "conexiones tienen transacciones abiertas.",
                    )
                }
            ),
            INK,
        );
        self.label(
            x + 22.,
            y + 88.,
            w - 44.,
            t(
                "SQL Studio discards their uncommitted changes and exits.",
                "SQL Studio descarta sus cambios sin confirmar y se cierra.",
            ),
            DIM,
        );
        self.button(
            r(x + w - 330., y + 132., 100., 34.),
            t("Cancel", "Cancelar"),
            Cmd::Dismiss,
            false,
        );
        self.danger(
            r(x + w - 220., y + 132., 198., 34.),
            t("Roll back and exit", "Revertir y salir"),
            Cmd::Confirm,
        );
    }

    /// The environment choice in the connection form. Returns false when it does not fit.
    pub(super) fn environment_row(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        f: &Form,
        t: Translate,
    ) -> bool {
        let label = t("Environment", "Entorno");
        let mut px = x + self.text_width(label, 13.) + 16.;
        let widths = Environment::ALL.map(|e| self.text_width(e.label(t), 12.5) + 20.);
        if px + widths.iter().map(|w| w + 6.).sum::<f32>() > x + w {
            return false;
        }
        self.text(r(x, y + 5., 100., 19.), label, INK, 13., true);
        for (environment, pw) in Environment::ALL.into_iter().zip(widths) {
            let title = environment.label(t);
            let a = r(px, y, pw, 28.);
            let cmd = Cmd::Environment(environment);
            let chosen = f.environment == environment;
            let (fill, ink) = match environment_tones(environment) {
                Some(tones) if chosen => tones,
                _ if chosen => (PALE, BLUE),
                _ => (if self.hot(cmd) { TAB_HOT } else { FAINT }, INK),
            };
            self.round(a, fill, 4.);
            self.text(r(px + 10., y + 5., pw - 12., 19.), title, ink, 12.5, chosen);
            self.hit(a, cmd);
            px += pw + 6.;
        }
        true
    }
}

impl Canvas<'_> {
    /// Environment tag and open transaction marks at the end of a server row.
    /// Returns the width they take from the title.
    pub(super) fn session_marks(&mut self, s: &Studio, i: usize, y: f32) -> f32 {
        let Some(c) = s.connections.get(i) else {
            return 0.;
        };
        let t = s.t();
        let mut right = self.m.x - 10.;
        if c.transactions > 0 {
            right -= 18.;
            self.icon(right, y + 5., "lock.svg", OPEN_TRANSACTION, 15.);
        }
        if let Some((fill, ink)) = environment_tones(c.environment()) {
            let label = c.environment().label(t).to_uppercase();
            let w = self.text_width(&label, 10.5) + 12.;
            right -= w + 4.;
            self.round(r(right, y + 4., w, 18.), fill, 4.);
            self.text(r(right + 6., y + 5., w - 8., 15.), label, ink, 10.5, true);
        }
        self.m.x - 10. - right
    }
}
