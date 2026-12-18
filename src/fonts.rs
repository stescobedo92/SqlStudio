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

pub fn finder(cache: &mut Cache) -> Result<impl FnMut(&[&str]) -> Result<FamilyId> + '_> {
    // En Linux, fontconfig 0.8.0 intenta crear un slice con puntero nulo al
    // consultar familias inexistentes. Comprobamos primero el catálogo instalado.
    #[cfg(target_os = "linux")]
    let available = {
        use anyhow::{Context, ensure};
        let output = std::process::Command::new("fc-list")
            .arg("--format=%{family}\n")
            .output()
            .context("Se requiere fontconfig (fc-list)")?;
        ensure!(
            output.status.success(),
            "No se pudieron enumerar las tipografías"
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
        Err(anyhow!(
            "Instala una de estas tipografías en el sistema. {}",
            names.join(", ")
        ))
    })
}
