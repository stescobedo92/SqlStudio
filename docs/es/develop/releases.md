---
title: Versiones
description: Cómo se compila, se prueba y se publica SQL Studio. La CI en pull requests y en master, etiquetas SemVer que deben coincidir con Cargo.toml, notas de versión desde docs/releases, el compilador fijado, compilaciones de etiquetas sin caché, la barrera de cargo-deny, atestaciones de procedencia, SHA256SUMS y cómo verificar una descarga.
---

# Versiones

Un único flujo de GitHub Actions, [`.github/workflows/release.yml`](https://github.com/stescobedo92/SqlStudio/blob/master/.github/workflows/release.yml), compila y prueba SQL Studio con cada cambio y publica una versión cuando se sube una etiqueta de versión. Un script auxiliar, [`.github/scripts/release.py`](https://github.com/stescobedo92/SqlStudio/blob/master/.github/scripts/release.py), comprueba la versión y arma cada paquete en su propia plataforma.

## Cuándo se ejecuta el flujo

| Evento | Qué pasa |
| --- | --- |
| Un pull request | Comprobación de versión, formato, avisos de seguridad, y compilación y prueba de los cuatro paquetes |
| Un push a `master` | Lo mismo |
| Un push de una etiqueta que empieza por `v` | Lo mismo y después **publish**, cuando todos los trabajos terminaron bien |
| Ejecución manual (`workflow_dispatch`) | Lo mismo que un push a `master` |

Las ejecuciones de la misma rama se cancelan entre sí, salvo las de etiquetas, que siempre terminan. Por defecto, el flujo solo tiene acceso de lectura al repositorio, y cada acción de terceros está fijada a un SHA de commit completo.

## Trabajos

```text
version ──────────► build × 4 ──┐
(comprobación de la             │
 etiqueta SemVer,               ├──► publish (solo etiquetas)
 cargo fmt --check)             │
                                │
advisories ─────────────────────┘
(cargo deny)
```

### version

1. Instala el compilador de Rust fijado en [`rust-toolchain.toml`](https://github.com/stescobedo92/SqlStudio/blob/master/rust-toolchain.toml) con `rustup toolchain install --no-self-update`.
2. Ejecuta `python3 .github/scripts/release.py version`, que lee la versión del paquete con `cargo metadata --locked`, así que es el propio Cargo quien interpreta el SemVer, incluidos los identificadores de prelanzamiento. En una compilación de etiqueta, la etiqueta debe ser exactamente `v` seguida de esa versión, o el trabajo falla con **Expected the Git tag v… for this Cargo.toml**.
3. Ejecuta `cargo fmt --check`.

### advisories

Ejecuta `cargo deny check advisories --all-features --locked` con las reglas de [`deny.toml`](https://github.com/stescobedo92/SqlStudio/blob/master/deny.toml):

| Aviso | Efecto |
| --- | --- |
| Una vulnerabilidad conocida en cualquier dependencia de Rust | Siempre falla |
| Sin mantenimiento o con código inseguro | Falla solo para las dependencias directas; las demás llegan a través de WarpUI |
| `RUSTSEC-2026-0543` | Se ignora: `chrono` no tiene mantenimiento, no tiene vulnerabilidades conocidas y solo da formato a la hora del historial de chats |

Publicar exige que este trabajo pase, así que nunca sale una versión con una vulnerabilidad conocida en una dependencia de Rust.

### build

Una matriz de cuatro compilaciones nativas, cada una en su propio runner y con un límite de 50 minutos:

| Destino | Runner | Paquete |
| --- | --- | --- |
| `linux-x64` | `ubuntu-24.04` | `sql-studio-v<version>-linux-x64.tar.gz` |
| `windows-x64` | `windows-2025` | `sql-studio-v<version>-windows-x64.zip` |
| `macos-arm64` | `macos-15` | `sql-studio-v<version>-macos-arm64.dmg` |
| `macos-x64` | `macos-15-intel` | `sql-studio-v<version>-macos-x64.dmg` |

Cada compilación:

1. Instala el SDK de .NET 10, las bibliotecas de desarrollo de Linux o el compilador de Metal de Apple, y el compilador de Rust fijado.
2. Restaura una caché del registro de Cargo, las dependencias de Git, los paquetes NuGet y `target/release`, con una clave por destino, versión del compilador y archivos de bloqueo, **salvo en las compilaciones de etiquetas**. Un paquete publicado se compila solo a partir del código de la etiqueta: ninguna compilación anterior aporta sus objetos, crates ni paquetes NuGet.
3. Ejecuta `cargo build --release --locked` y `cargo test --release --locked --all-targets`.
4. Arma y verifica el paquete con `release.py package <target>`. Cada paquete ejecuta `sql-studio --check-package`, que comprueba los proveedores de autenticación y ejecuta una consulta de ejemplo a través del controlador incluido. En cada runner de Mac, el script además monta el DMG, copia la app fuera como lo haría un usuario, expulsa la imagen, verifica las firmas con `codesign --strict` y ejecuta la comprobación con un entorno limpio, sin el `dotnet` del runner.
5. Sube el paquete como artefacto del flujo, que se conserva cinco días.

### publish

Solo se ejecuta para una etiqueta subida que empieza por `v`, después de que `version`, `advisories` y cada `build` terminaran bien. Es el único trabajo con permisos de escritura: `contents: write` para crear la versión, e `id-token: write` con `attestations: write` para firmar la procedencia.

1. Descarga los cuatro paquetes.
2. Atesta la procedencia de compilación de cada paquete con la acción `attest-build-provenance` de GitHub.
3. Comprueba que los cuatro archivos existen y no están vacíos, escribe `SHA256SUMS` con `sha256sum` y lo verifica.
4. Crea la versión de GitHub `SQL Studio <tag>` a partir de la etiqueta (`--verify-tag`), con los cuatro paquetes y `SHA256SUMS`.

| Detalle de la versión | Regla |
| --- | --- |
| Prelanzamiento | Una versión con identificador de prelanzamiento, como `v0.7.1-beta.1`, se convierte en un prerelease de GitHub. Los metadatos de compilación tras `+` no cuentan para esta comprobación. |
| Notas de versión | `docs/releases/<tag>.md` cuando existe, como `docs/releases/v0.7.1.md`. Si no, GitHub genera las notas. |

## Publicar una versión

1. Pon la versión nueva en `Cargo.toml` y deja que Cargo actualice `Cargo.lock`. Ambos deben coincidir, porque el flujo compila con `--locked`.
2. Escribe las notas en `docs/releases/v<version>.md`. Los archivos que ya hay en [`docs/releases`](https://github.com/stescobedo92/SqlStudio/tree/master/docs/releases) muestran el estilo. Consulta también el [Historial de cambios](/es/changelog) del sitio.
3. Fusiona en `master` y espera a que el flujo pase.
4. Etiqueta el commit de la fusión con `v<version>` y sube la etiqueta.

El trabajo publish crea entonces la versión. Una etiqueta que no coincide con `Cargo.toml` detiene la ejecución antes de compilar nada.

## Compilador y dependencias fijados

| Qué | Fijado por |
| --- | --- |
| Compilador de Rust | `rust-toolchain.toml` (ahora `1.99.1`), para las compilaciones locales, la CI y los paquetes |
| Crates de Rust | `Cargo.lock`, usado con `--locked` en todas partes |
| WarpUI | Una revisión de Git en `Cargo.toml` |
| Paquetes NuGet | `driver/packages.lock.json`, restaurado en modo bloqueado solo desde nuget.org |
| GitHub Actions | SHA de commit completos en el flujo |

[Dependabot](https://github.com/stescobedo92/SqlStudio/blob/master/.github/dependabot.yml) propone cada semana actualizaciones de los crates, el compilador de Rust, los paquetes NuGet del controlador, las acciones del flujo y los paquetes npm del sitio de documentación, así que cada actualización es un pull request que se revisa.

## Verificar una descarga

Cada versión incluye `SHA256SUMS` junto a los paquetes. Las versiones posteriores a v0.6.1 también llevan una atestación de procedencia de compilación.

**1. Comprueba el resumen SHA-256.** Calcula el resumen del archivo que descargaste y compáralo con su línea de `SHA256SUMS`:

::: code-group

```sh [Linux]
sha256sum sql-studio-v0.7.1-linux-x64.tar.gz
```

```sh [macOS]
shasum -a 256 ~/Downloads/sql-studio-v0.7.1-macos-arm64.dmg
```

```powershell [Windows]
Get-FileHash .\sql-studio-v0.7.1-windows-x64.zip -Algorithm SHA256
```

:::

En Linux, también puedes descargar `SHA256SUMS` en la misma carpeta y dejar que `sha256sum` compare por ti:

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

**2. Verifica la atestación de procedencia.** Con la [CLI de GitHub](https://cli.github.com/):

```sh
gh attestation verify sql-studio-v0.7.1-windows-x64.zip --repo stescobedo92/SqlStudio
```

Una verificación correcta confirma que el flujo de publicación de este repositorio compiló el archivo, y desde qué commit. Un resumen que coincide confirma que el archivo es el publicado.

::: warning Firmas
Los paquetes de Windows no llevan firma de editor. Los paquetes de macOS tienen una firma ad hoc, sin Apple Developer ID ni notarización, así que Gatekeeper puede avisar en el primer arranque. Consulta las [Preguntas frecuentes](/es/reference/faq#macos-dice-que-apple-no-pudo-verificar-sql-studio).
:::

## Sitio de documentación

Un flujo aparte compila este sitio con VitePress y lo publica en GitHub Pages con cada push a `master` que cambia `docs/`. Consulta [Pruebas](/es/develop/testing#ver-el-sitio-de-documentacion-en-local).
