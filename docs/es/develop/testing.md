---
title: Pruebas
description: Cómo probar SQL Studio. Pruebas unitarias y comprobaciones del controlador con cargo test, las autocomprobaciones --check-auth del controlador, las pruebas de integración opcionales con SQL Server, el almacén de credenciales y Git, la prueba visual, las capturas de la documentación y el sitio de documentación.
---

# Pruebas

SQL Studio tiene cuatro capas de pruebas. Las dos primeras se ejecutan en cualquier sitio con `cargo test` y no necesitan servidor, cuenta ni red. Las dos últimas son opcionales y tocan recursos reales de tu equipo.

| Capa | Comando | Necesita |
| --- | --- | --- |
| Pruebas unitarias y comprobaciones del controlador | `cargo test --locked --all-targets` | Rust, el SDK de .NET 10 y Git (las pruebas del repositorio crean repositorios de prueba) |
| Autocomprobaciones del controlador | `dotnet target/debug/driver/SqlBridge.dll --check-auth` | El controlador publicado |
| Pruebas de integración | `cargo test --locked --all-targets -- --include-ignored` | Un SQL Server de pruebas, el almacén de credenciales del sistema, Git |
| Prueba visual | `cargo run --locked --features visual-test -- --check-ui` | Un backend gráfico que admita copias de la superficie |

## Pruebas unitarias

```sh
cargo test --locked --all-targets
```

Esto compila la app, publica el controlador a través de `build.rs` y ejecuta todas las pruebas que no están marcadas con `#[ignore]`:

- **Pruebas de Rust puro**, junto al código que prueban: la división en lotes en `GO`, buscar y reemplazar, ir a la línea, los ámbitos y el orden del autocompletado, el orden, el filtro y los totales exactos de la cuadrícula, la salida CSV y JSON, las filas y advertencias del plan, el resumen del plan para el asistente, los límites y el cifrado de los historiales (con una clave de prueba fija), la validación de perfiles, la revisión de confianza de Git sobre repositorios de prueba, y más.
- **Pruebas del controlador** que arrancan el controlador real publicado para las pruebas (`SQL_STUDIO_TEST_DRIVER`) y hablan con él por el protocolo. Se ejecutan contra el ejemplo SQLite en memoria o solo contra el analizador: el ejemplo tiene 60 ventas, las consultas canceladas mantienen la sesión abierta, **Generar script de tabla** y **Generar script de vista** nunca ejecutan los scripts, Formatear SQL y la protección de Producción nunca ejecutan nada, las vistas previas ponen los nombres entre comillas, las búsquedas de columnas pasan los nombres como parámetros, el ejemplo no tiene planes y siempre indica que no hay ninguna transacción abierta.

La CI ejecuta el mismo comando en modo release en las cuatro plataformas, después de `cargo build --release --locked`:

```sh
cargo test --release --locked --all-targets
```

Antes de abrir un pull request, ejecuta también:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

## Autocomprobaciones del controlador con --check-auth

El controlador tiene un modo de autocomprobación sin conexión. No necesita base de datos, cuenta ni red:

```sh
dotnet target/debug/driver/SqlBridge.dll --check-auth
```

Comprueba, en este orden:

| Comprobación | Qué demuestra |
| --- | --- |
| Ajustes de autenticación | La cadena de conexión de cada método de inicio de sesión: seguridad integrada para **Windows**, una contraseña de SQL para **SQL Server**, inicio de sesión interactivo de Microsoft Entra con el proveedor de Azure para **Microsoft Entra ID** y **Azure SQL**, y siempre `Encrypt=Mandatory` sin secretos persistidos. |
| Proveedores de IA | Las peticiones a Ollama, OpenAI y Anthropic y sus respuestas en streaming, contra respuestas simuladas. No se usa ninguna credencial. |
| Tareas de base de datos | Las herramientas de esquema, la validación y las reglas de lectura del agente, sobre el ejemplo en memoria. |
| Clientes oficiales | El protocolo con Codex CLI y Claude Code, simulado. |
| Lecturas del agente | Qué instrucciones `SELECT` y qué funciones acepta una lectura del agente. |
| Protección de Producción | Los scripts de solo lectura pasan, y cualquier escritura, `EXEC`, `BEGIN TRAN`, `SELECT INTO` o error de sintaxis pregunta. |
| Formatear SQL | El diseño, el manejo de comentarios y la comprobación de tokens. |
| Búsquedas de columnas | Los nombres se pasan como parámetros, nunca se concatenan en el SQL. |
| Comprobación del plan estimado | Se rechazan los scripts que tocan opciones de plan, y no los comentarios o cadenas que solo las mencionan. |
| Lector de planes y límites | El lector de XML de showplan, el rechazo de DTD y los límites por plan, totales y de cantidad. |

Si una comprobación falla, el proceso termina con una excepción. La prueba de Rust `published_driver_has_all_authentication_providers` ejecuta este modo, y también lo hace `--check-package` de la app empaquetada, que después abre el ejemplo a través del cliente y comprueba que `SELECT COUNT(*) FROM main.Sales;` devuelve `60`.

## Pruebas de integración

Algunas pruebas están marcadas con `#[ignore]` porque usan recursos reales. Ejecútalas todas con `--include-ignored`, o un subconjunto con `--ignored` y un filtro por nombre.

### SQL Server

Apunta `SQLSTUDIO_TEST_SERVER` a un SQL Server **de pruebas** que acepte la autenticación integrada de Windows, como LocalDB:

::: code-group

```sh [bash]
SQLSTUDIO_TEST_SERVER='(localdb)\MSSQLLocalDB' cargo test --locked --all-targets -- --include-ignored
```

```powershell [PowerShell]
$env:SQLSTUDIO_TEST_SERVER = '(localdb)\MSSQLLocalDB'
cargo test --locked --all-targets -- --include-ignored
```

:::

Para ejecutar solo las pruebas de SQL Server:

```sh
cargo test --locked --all-targets -- --ignored sql_server
```

Las pruebas se conectan a `master` o `tempdb`, usan tablas temporales y procedimientos `#temp`, ejecutan y terminan transacciones, y cambian la base de datos de la sesión a `tempdb`. Solo confían en el certificado del servidor cuando el nombre del servidor empieza por `(localdb)\`. Cubren:

| Prueba | Comprueba |
| --- | --- |
| `sql_server_integrated` | Conexión, vistas previas, valores con tipo, `GO 3`, transacciones, `MERGE`, XML, cancelación, cambio de catálogo, y que las lecturas del agente rechazan todo lo que no sea un único `SELECT` |
| `sql_server_reports_error_lines_outside_procedures` | Líneas de error entre lotes y en selecciones, y ninguna línea dentro de procedimientos o de SQL dinámico |
| `sql_server_reports_and_ends_open_transactions` | `@@TRANCOUNT` después de cada ejecución, confirmación anidada, reversión tras una cancelación |
| `sql_server_format_never_runs_the_script` | Formatear SQL no deja ningún objeto creado |
| `sql_server_estimated_plan_executes_nothing` | `CREATE TABLE`, el SQL dinámico y `USE` no se ejecutan en modo plan |
| `sql_server_estimated_plan_refuses_scripts_that_turn_showplan_off` | Los rechazos con sus números de línea |
| `sql_server_showplan_is_off_after_good_and_failed_plans` | El modo plan siempre se desactiva, también tras un error o una cancelación |
| `sql_server_estimated_join_has_a_tree_with_costs` | El árbol del plan, los costos y las filas |
| `sql_server_actual_plan_returns_rows_and_counts` | Los planes reales y las estadísticas de E/S quedan fuera de los conjuntos de resultados |
| `sql_server_column_lookup_reads_system_views` | Búsquedas de columnas a través de `sys.all_columns` |

::: warning Usa un servidor desechable
Nunca apuntes `SQLSTUDIO_TEST_SERVER` a un servidor compartido o de producción. Aunque las pruebas solo crean objetos temporales, ejecutan transacciones, cancelan consultas y cambian de base de datos.
:::

### Almacén de credenciales

| Prueba | Qué hace |
| --- | --- |
| `native_round_trip_with_reloaded_profile` | Guarda, lee y borra en tu almacén de credenciales una contraseña de SQL para un servidor ficticio `.invalid` |
| `reopen_with_native_key_after_restart` | Cifra un archivo de chats con una clave del almacén, lo vuelve a abrir y borra la clave |
| `reopen_query_history_with_native_key_after_restart` | Lo mismo para el historial de consultas |

Cada prueba usa una entrada temporal única bajo el servicio `com.stescobedo92.sqlstudio` y la borra. En macOS y Linux, el llavero o el keyring pueden pedirte permiso.

### Git

`commit_and_push_only_the_selected_sql` crea dos repositorios locales temporales, confirma solo el archivo SQL seleccionado y lo publica en el otro. Usa tu identidad global de Git, así que `user.name` y `user.email` deben estar configurados.

## Prueba visual

La prueba visual maneja la ventana real a través de escenas programadas y guarda una captura de cada una:

```sh
cargo run --locked --features visual-test -- --check-ui
```

| Detalle | Comportamiento |
| --- | --- |
| Capturas | `target/frames/<scene>.png` |
| Perfiles | Un espacio aislado temporal: tu `connections.json` no se lee ni se modifica. |
| Preferencias | Las predeterminadas: inglés y tema claro. Tu `settings.json` no se lee. |
| IA | No se llama a ningún proveedor real. Las comprobaciones de cuenta indican que no hay sesión, y las respuestas son simuladas. |
| LocalDB | Cuando `SQLSTUDIO_TEST_SERVER` empieza por `(localdb)\`, también se conecta con autenticación de Windows desde el diálogo de conexión, comprueba **Nueva base de datos**, **Nueva consulta** sobre `tempdb`, desconectar, reconectar y volver a cargar los perfiles guardados, y después borra el perfil de prueba. |
| Inicio de sesión de SQL | Define `SQLSTUDIO_TEST_LOCAL_USER` y `SQLSTUDIO_TEST_LOCAL_PASSWORD` para probar también la autenticación de SQL Server. Úsalas solo con una cuenta SQL local desechable. |

Necesita un backend gráfico que admita copias de la superficie. En algunas GPU con Windows, el backend predeterminado no puede copiar la superficie de la ventana; elige Vulkan, que el renderizador de WarpUI lee de la variable de entorno de wgpu:

::: code-group

```sh [bash]
WGPU_BACKEND=vulkan cargo run --locked --features visual-test -- --check-ui
```

```powershell [PowerShell]
$env:WGPU_BACKEND = 'vulkan'
cargo run --locked --features visual-test -- --check-ui
```

:::

En Windows, ejecútala desde una consola de desarrollador de Visual Studio con los encabezados de C y libclang disponibles. La característica `visual-test` activa la característica `integration_tests` de WarpUI para esta compilación.

## Capturas de la documentación

Las imágenes de este sitio salen de la app real, generadas por una pasada de documentación de la prueba visual:

```sh
cargo run --locked --features visual-test -- --check-ui --docs-screenshots en
```

La pasada genera cada escena de la documentación en el idioma elegido (`en` o `es`) y escribe `target/docs-frames/<language>/<scene>.png`. Sus escenas usan el ejemplo SQLite, una sesión de LocalDB que solo crea tablas `#temp`, respuestas simuladas del asistente y un repositorio de Git temporal. Los perfiles se quedan en el espacio aislado de la prueba visual, y la lista de bases de datos solo muestra las de una instancia de LocalDB nueva, así que nada del equipo que toma las capturas aparece en ellas. Una app con ventana termina con código 0 en cualquier caso, así que una pasada fallida deja el motivo en `target/docs-frames/<language>.error.txt`.

[`docs/scripts/screenshots.py`](https://github.com/stescobedo92/SqlStudio/blob/master/docs/scripts/screenshots.py) ejecuta todo el proceso en Windows:

```powershell
python -I docs/scripts/screenshots.py            # inglés y español
python -I docs/scripts/screenshots.py --lang es  # un solo idioma
python -I docs/scripts/screenshots.py --skip-run # solo convierte las capturas existentes
```

Para cada idioma, ejecuta la pasada dentro del entorno de desarrollador de Visual Studio con `WGPU_BACKEND=vulkan` y `SQLSTUDIO_TEST_SERVER=(localdb)\MSSQLLocalDB`, comprueba que todas las escenas de su lista se generaron en esa ejecución, recorta las escenas que lo necesitan, guarda cada imagen como PNG optimizado sin pérdida, para que todos los colores sean los de la app, y escribe `docs/public/screenshots/<language>/<scene>.png`. Falla si todas las capturas juntas superan los 30 MiB. `--only escena1,escena2` escribe solo esas escenas y deja las demás imágenes como están.

| Requisito | Notas |
| --- | --- |
| Rust y el SDK de .NET | Como para cualquier compilación |
| Herramientas de C++ de Visual Studio con el componente LLVM x64 | El script encuentra `vcvars64.bat` y libclang con `vswhere`. Puedes sustituirlos con `VCVARS64` y `LIBCLANG_PATH`. |
| SQL Server Express LocalDB | Para las escenas que necesitan SQL Server |
| Git | Para las escenas del panel de Git |
| Pillow | Para la conversión, en el Python que ejecuta el script |

## Ver el sitio de documentación en local {#ver-el-sitio-de-documentacion-en-local}

El sitio es un proyecto de [VitePress](https://vitepress.dev/) en `docs/`:

```sh
cd docs
npm ci
npm run docs:dev
```

`docs:dev` sirve el sitio con recarga en vivo e imprime su dirección local. La ruta base del sitio es `/SqlStudio/`. `npm run docs:build` genera el sitio estático en `docs/.vitepress/dist`, y `npm run docs:preview` sirve esa compilación. Un flujo de GitHub Actions compila y publica el sitio en GitHub Pages con cada push a `master` que cambia `docs/`.

Las páginas en inglés están en `docs/<path>.md` y sus versiones en español en `docs/es/<path>.md`, con la misma ruta relativa, así que el cambio de idioma te lleva a la misma página.
