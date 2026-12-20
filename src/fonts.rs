use crate::preferences::Language;
use anyhow::{Result, anyhow};
use warpui::fonts::{Cache, FamilyId};

pub const MONO: &[&str] = &[
    "Consolas",
    "Menlo",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
    "Courier New",
];

/// Font errors come before the window: in the saved interface language, or
/// in both before the first save.
fn say(language: Option<Language>, en: &'static str, es: &'static str) -> String {
    match language {
        Some(language) => language.translator()(en, es).into(),
        None => format!("{en}\n{es}"),
    }
}

fn missing(names: &[&str], language: Option<Language>) -> String {
    let install = say(
        language,
        "Install one of these fonts on the system:",
        "Instala una de estas tipografías en el sistema:",
    );
    format!("{install}\n{}", names.join(", "))
}

pub fn finder(
    cache: &mut Cache,
    language: Option<Language>,
) -> Result<impl FnMut(&[&str]) -> Result<FamilyId> + '_> {
    // On Linux, fontconfig 0.8.0 builds a slice from a null pointer when asked
    // for a family that is not installed. Check the installed families first.
    #[cfg(target_os = "linux")]
    let available = {
        use anyhow::{Context, ensure};
        let output = std::process::Command::new("fc-list")
            .arg("--format=%{family}\n")
            .output()
            .with_context(|| {
                say(
                    language,
                    "SQL Studio needs fontconfig (fc-list).",
                    "SQL Studio necesita fontconfig (fc-list).",
                )
            })?;
        ensure!(
            output.status.success(),
            "{}",
            say(
                language,
                "Could not list the installed fonts.",
                "No se pudieron enumerar las tipografías instaladas.",
            )
        );
        String::from_utf8_lossy(&output.stdout)
            .split([',', '\n'])
            .map(str::to_owned)
            .collect::<std::collections::HashSet<_>>()
    };
    Ok(move |names: &[&str]| {
        for &name in names {
            #[cfg(target_os = "linux")]
            if !available.contains(name) {
                continue;
            }
            if let Ok(id) = cache.load_system_font(name) {
                return Ok(id);
            }
        }
        Err(anyhow!(missing(names, language)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_errors_follow_the_saved_language_or_show_both() {
        let names = ["Consolas", "Menlo"];
        assert_eq!(
            missing(&names, Some(Language::En)),
            "Install one of these fonts on the system:\nConsolas, Menlo"
        );
        assert_eq!(
            missing(&names, Some(Language::Es)),
            "Instala una de estas tipografías en el sistema:\nConsolas, Menlo"
        );
        assert_eq!(
            missing(&names, None),
            "Install one of these fonts on the system:\nInstala una de estas tipografías en el sistema:\nConsolas, Menlo"
        );
    }
}
