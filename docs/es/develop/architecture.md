---
title: Arquitectura
description: Cómo está construido SQL Studio. Una interfaz en Rust sobre WarpUI habla con procesos del controlador en .NET 10 mediante JSON delimitado por líneas en tuberías privadas, con una sesión por conexión, un worker de análisis aparte para Formatear SQL y la protección de Producción, y ScriptDom, SqlClient y SMO del lado del controlador.
---

# Arquitectura

SQL Studio son dos programas que trabajan juntos:

- **El cliente**, `sql-studio`, escrito en Rust sobre [WarpUI](https://github.com/warpdotdev/warp/tree/6d363ca25408de4fd165809ec2acb0e23fea8960/crates/warpui). Dibuja la ventana, es dueño de todo el estado que ves, guarda los perfiles y los historiales, y decide qué se puede ejecutar.
- **El controlador**, `SqlBridge`, escrito en C# para .NET 10. Habla con la base de datos mediante [Microsoft.Data.SqlClient](https://learn.microsoft.com/sql/connect/ado-net/introduction-microsoft-data-sqlclient-namespace) o Microsoft.Data.Sqlite, analiza T-SQL con ScriptDom, genera scripts de objetos con SQL Server Management Objects y llama a los proveedores de IA.

El cliente arranca los procesos del controlador como hijos e intercambia con cada uno un objeto JSON por línea por la entrada y la salida estándar. No hay puertos de red, ni secretos en la línea de comandos, ni archivos compartidos.

## Objetivos de diseño

- **El cliente decide; el controlador ejecuta.** El consentimiento, los límites y la elección de qué se ejecuta viven en el cliente. El controlador rechaza las peticiones que no encajan en sus reglas fijas, como una lectura del agente que no sea un único `SELECT` verificado.
- **Una sesión por conexión.** Cada conexión tiene exactamente una sesión de base de datos en su propio proceso, así que las pestañas comparten la base de datos, las tablas temporales y el estado de la transacción, y solo se ejecuta una operación por conexión a la vez.
- **Analizar antes de actuar.** Formatear SQL, la protección de Producción y el plan estimado analizan T-SQL con el mismo analizador que usan las herramientas de SQL Server, en procesos que no pueden ejecutar nada cuando solo necesitan analizar.
- **Todo acotado.** Los resultados, los mensajes, los planes, los historiales y el contexto de la IA tienen límites fijos, así que una respuesta enorme nunca puede congelar la ventana. Consulta [Límites](/es/reference/limits).

## Procesos

```text
┌──────────────────────────────── sql-studio (Rust, WarpUI) ───────────────────────────────┐
│  Ventana, editor, cuadrícula, Explorador de objetos y paneles de chat de IA y de Git     │
│  Perfiles (connections.json), preferencias, historiales cifrados, almacén de credenciales│
│                                                                                          │
│   Bridge            Bridge            Bridge                Bridge                       │
└────┬──────────────────┬─────────────────┬─────────────────────┬──────────────────────────┘
     │ líneas JSON       │ líneas JSON     │ líneas JSON         │ líneas JSON
     │ stdin / stdout    │                 │                     │
┌────▼───────────┐ ┌─────▼──────────┐ ┌────▼────────────┐ ┌──────▼──────────────┐   ┌──────┐
│ SqlBridge      │ │ SqlBridge      │ │ SqlBridge       │ │ SqlBridge           │   │ git  │
│ conexión 1     │ │ conexión 2     │ │ worker de       │ │ worker del          │   │ (CLI)│
│ SqlClient ─────┼─► SQL Server     │ │ análisis, sin BD│ │ asistente, sin BD   │   └──────┘
│ consultas,     │ │ o Sqlite       │ │ Formatear SQL,  │ │ comprobar sesiones, │
│ planes, agente │ │ (el ejemplo)   │ │ Producción      │ │ chat sin BD         │
└────────────────┘ └────────────────┘ └─────────────────┘ └─────────┬───────────┘
                                                                    │ HTTPS o un cliente local
                                                          Ollama · OpenAI · Anthropic
                                                          Codex CLI · Claude Code
```

| Proceso | Cuándo arranca | Para qué se usa |
| --- | --- | --- |
| Un controlador de **sesión** por conexión | Al abrir la conexión. Al iniciar la app, las conexiones guardadas se reabren en segundo plano, como máximo tres a la vez y un solo inicio de sesión de Microsoft a la vez. | `connect`, `query`, `catalog`, `members`, `columns`, `script`, `create`, `plan`, `transaction`, `agentquery` y las tareas de base de datos de la IA (`task`), que necesitan la sesión |
| Un **worker de análisis** | La primera vez que hace falta; después se conserva | `classify` para la protección de Producción, `format` para **Formatear SQL** y `variables` para el diálogo de parámetros. Nunca se conecta a una base de datos, así que nada de lo que analiza puede ejecutarse. |
| **Workers del asistente** | Por cada comprobación de sesión, petición de chat que no sea una tarea de base de datos o petición de **Preguntar a la IA** | Comprobaciones `account` de los clientes oficiales, `chat` con un proveedor cuando no hay una tarea de base de datos de por medio, y `rewrite` para **Ctrl+K**, que usa los mismos proveedores con instrucciones fijas de reescritura. Es una operación distinta del `edit` de la cuadrícula, que solo acepta una sesión con base de datos. Un worker nunca se conecta a una base de datos. |
| `git` | Por cada operación de Git, con argumentos fijos y sin shell | El panel de Git. Consulta [Trabajar con Git](/es/git). |

En Windows y Linux, el cliente ejecuta `dotnet driver/SqlBridge.dll` desde la carpeta del ejecutable, así que necesitas el runtime de .NET 10 instalado. En macOS, el paquete de la app lleva un `Contents/Resources/driver/SqlBridge` autocontenido con su propio runtime de .NET, y al abrir la app desde Finder solo se usa esa copia.

## El protocolo

Cada petición es una sola línea de JSON. El cliente envuelve la petición en un sobre con los ajustes que le aplican:

```json
{"language":"en","progress":true,"limitSimple":true,"actualPlan":false,"statistics":false,"ownerPid":12345,
 "op":"query","batches":[{"text":"SELECT 1;","count":1,"line":1}]}
```

| Campo del sobre | Significado |
| --- | --- |
| `language` | `en` o `es`. El controlador escribe sus propios mensajes en ese idioma. |
| `progress` | Enviar respuestas parciales: las primeras filas de una consulta o los eventos en vivo de una petición de IA. |
| `limitSimple` | **Consulta → Limitar SELECT \* simple** |
| `actualPlan`, `statistics` | **Incluir plan real** y **Estadísticas de E/S y tiempo** de la pestaña. Solo las ejecuciones del editor los llevan. |
| `ownerPid` | El ID de proceso del cliente, para que el inicio de sesión de Microsoft en Windows pueda colgar su diálogo de la ventana de SQL Studio. |

Cada lote lleva su texto, su número de repeticiones de `GO` y la línea del editor donde empieza, para que el controlador pueda indicar las líneas de error en coordenadas del editor.

### Peticiones

Los tipos de petición se definen en `Request` dentro de [`src/db.rs`](https://github.com/stescobedo92/SqlStudio/blob/master/src/db.rs) y los lee el record `Request` de [`driver/Program.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Program.cs).

| `op` | Campos | Qué hace el controlador |
| --- | --- | --- |
| `connect` | `auth`, `server`, `database`, `user`, `password`, `trust` | Abre la sesión: SqlClient para `windows`, `sql`, `entra` y `azure`, o una base SQLite en memoria cargada con el ejemplo para `demo`. Devuelve las bases de datos y los objetos. |
| `query` | `batches` | Ejecuta cada lote `count` veces, en orden, y se detiene en el primer error. Devuelve los conjuntos de resultados, los mensajes, las filas afectadas, la línea del error y `@@TRANCOUNT`. |
| `agentquery` | `provider`, `database`, `batches`, `write` | Ejecuta un bloque SQL autorizado en el chat de IA, en solo lectura salvo que se haya autorizado `write` para ese bloque. |
| `catalog` | `database` | Cambia de base de datos si hace falta y lista las bases y los objetos. |
| `members` | `schema`, `name` | Columnas, claves, índices y restricciones de un objeto, para el árbol. |
| `columns` | `schema`, `name` | Nombres y tipos de columnas para el autocompletado, con SQL fijo y parámetros. |
| `script` | `schema`, `name`, `action` | Genera un script con SMO (`select`, `create`, `alter`, `drop`, `recreate`, `insert`, `update`, `delete`). Nunca lo ejecuta. |
| `create` | `database` | `CREATE DATABASE` con el nombre entre corchetes, a través de `master` en Azure SQL Database. |
| `classify` | `batches` | Analiza y devuelve `readOnly` para la protección de Producción. Nunca ejecuta nada. |
| `format` | `batches` | Analiza y da formato a cada lote, o explica por qué queda como estaba. Nunca ejecuta nada. |
| `plan` | `batches` | El plan estimado: rechaza los scripts que tocan opciones de plan y después compila cada lote con `SET SHOWPLAN_XML ON`. |
| `transaction` | `action` | `commit` o `rollback` con SQL fijo, para la insignia **Transacción abierta**. |
| `account` | `provider`, `action` | Comprueba o inicia la sesión a través de Codex CLI o Claude Code. |
| `chat` | `agent`, `provider`, `model`, `key`, `messages`, `context` | Una petición de chat al proveedor, sin acceso a la base de datos. |
| `task` | `database`, `schema`, `name`, `action`, `agent`, `share`, `provider`, `model`, `key`, `messages`, `context` | Una tarea de base de datos de la IA sobre la sesión: inspección del esquema, validación y, en las tareas del Agente, lecturas autorizadas. |
| `cancel` | | Cancela la petición en curso. |

### Respuestas

El controlador responde a cada petición con una única línea JSON final, del tipo `Reply`. Mientras se ejecuta una consulta, puede enviar antes respuestas **parciales** (`"partial": true`) con las primeras filas, a las 16 filas o a los 150 ms, o con la actividad en vivo de la IA. El cliente las muestra y sigue leyendo hasta la respuesta final.

| Campo | Contenido |
| --- | --- |
| `connected`, `database`, `azure` | Estado de la sesión tras la petición |
| `databases`, `objects` | Listas del catálogo |
| `sets` | Conjuntos de resultados: `columns`, `rows` (cadenas o `null`), un marcador de tipo por celda (`n`, `b`, `s`) y `truncated` |
| `messages` | Salida de `PRINT` y mensajes del servidor, hasta 250 |
| `error`, `errorLine`, `cancelled` | El texto del error, la línea del editor de un error de SQL Server fuera de procedimientos y si se canceló |
| `affected`, `elapsed` | Filas afectadas y milisegundos |
| `transactions` | `@@TRANCOUNT` leído después de `query`, `agentquery`, `transaction` y un `plan` estimado |
| `readOnly` | La respuesta a `classify` |
| `formatted` | Una entrada por lote para `format`: el texto nuevo, o por qué se omitió (`comments` o `tokens`) |
| `plans` | Planes ya leídos para `plan` y para las ejecuciones con `actualPlan` |
| `script`, `answer`, `account`, `activity`, `steps` | Scripts generados y resultados de la IA |

Antes de responder, el controlador sustituye en los mensajes de error la contraseña de SQL y cualquier clave de API por `••••`, y describe los errores sin trazas de pila ni cadenas de conexión.

### Cancelación

El controlador lee las peticiones en un bucle. Una línea `cancel` se atiende de inmediato, incluso mientras se ejecuta una petición; cualquier otra petición espera a que termine la anterior. El cliente escribe `cancel` sin esperar la respuesta y, si llega un segundo **Esc** mientras se cancela, suelta el proceso, lo que cierra la sesión.

## Modelo de sesión

```text
conexión (perfil) ──tiene──► un proceso SqlBridge ──tiene──► una DbConnection
       │                                                           │
       ├── pestaña 1 ─┐                                            ├── base de datos activa
       ├── pestaña 2 ─┼── comparten ───────────────────────────────┼── tablas #temp
       └── pestaña 3 ─┘                                            ├── opciones SET
                                                                   └── transacción abierta
```

- El cliente marca una conexión como **ocupada** mientras se ejecuta una petición y rechaza o aplaza las demás. La búsqueda de columnas del autocompletado es la excepción: una ejecución la cancela y arranca en cuanto la búsqueda termina.
- Después de cada `query`, `agentquery` y `transaction`, el controlador lee `@@TRANCOUNT` con un comando fijo aparte. El cliente muestra la insignia **Transacción abierta** y pregunta antes de desconectar, eliminar la conexión o salir.
- Una ejecución con plan real o con estadísticas envuelve los lotes en sentencias `SET` fijas. Si el controlador no puede volver a desactivar una opción, cierra la sesión en lugar de dejarla en ese modo, y el cliente recibe `connected: false`.
- En una conexión de Producción, una ejecución del editor pasa primero por el worker de análisis como `classify`. Solo un script que demuestra ser de solo lectura se ejecuta de inmediato; cualquier otro espera a **Ejecutar en Producción**, y se envían exactamente los lotes comprobados.
- Una ejecución del editor cuyo SQL nombra una `@variable` pasa primero por el worker de análisis como `variables` (el ejemplo SQLite se lee en el cliente). Cuando el diálogo confirma los valores, viajan en el campo `parameters` de la petición `query`, cada uno con su tipo y las posiciones de los lotes que lo usan, y el controlador los enlaza a esos comandos. Nunca forman parte del texto de un lote.

## ScriptDom en el controlador

El controlador usa `Microsoft.SqlServer.TransactSql.ScriptDom` con `TSql170Parser` para cinco trabajos:

| Trabajo | Archivo | Cómo |
| --- | --- | --- |
| Protección de Producción | [`driver/Guard.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Guard.cs) | Recorre cada instrucción y solo acepta lecturas simples. Cualquier error de análisis significa «preguntar». |
| Formatear SQL | [`driver/Format.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Format.cs) | Regenera cada lote con `Sql170ScriptGenerator` y solo lo conserva si sus tokens no cambian, salvo los espacios y las mayúsculas de las palabras clave. Los lotes con comentarios quedan como estaban. |
| Comprobación del plan estimado | [`driver/Plans.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Plans.cs) | Rechaza los scripts que cambian `SHOWPLAN_*`, `STATISTICS XML`, `STATISTICS PROFILE`, `NOEXEC`, `PARSEONLY` o `FMTONLY`, incluso dentro de un bloque o del cuerpo de un procedimiento. |
| Lecturas del agente | [`driver/AgentQuery.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/AgentQuery.cs) (`ReadQuery`) | Acepta una única lectura que solo nombre objetos inspeccionados, expresiones de tabla comunes declaradas antes y funciones permitidas. |
| Parámetros de consulta | [`driver/Variables.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Variables.cs) | Enumera las variables que cada lote usa sin declararlas, sin contar declaraciones, cuerpos de procedimientos, variables de tabla ni nombres de parámetros de `EXEC`, y sugiere tipos a partir de las columnas que crea el script y de los literales. [`driver/Parameters.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Parameters.cs) comprueba y enlaza los valores. |

Un SQL muy anidado puede necesitar más pila de la que tiene un hilo del grupo de subprocesos, así que el análisis se ejecuta en un hilo dedicado con una pila grande.

## Mapa del código

| Componente | Implementación |
| --- | --- |
| Ventana y diseño | [Punto de entrada de WarpUI](https://github.com/stescobedo92/SqlStudio/blob/master/src/main.rs) y [medidas de los paneles](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/mod.rs) |
| Menús y diálogos de conexión | [Barra de herramientas](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/chrome.rs), [diálogos](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/popup.rs) y [enrutado de la entrada](https://github.com/stescobedo92/SqlStudio/blob/master/src/actions.rs) |
| Gestión de sesiones | [Perfiles guardados](https://github.com/stescobedo92/SqlStudio/blob/master/src/profiles.rs), [ciclo de vida de la sesión](https://github.com/stescobedo92/SqlStudio/blob/master/src/studio/connections.rs), [comprobaciones de Producción y transacciones](https://github.com/stescobedo92/SqlStudio/blob/master/src/studio/safety.rs) con [el analizador de la protección](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Guard.cs) y [protocolo del controlador](https://github.com/stescobedo92/SqlStudio/blob/master/src/db.rs) |
| Explorador de objetos | [Filas visibles del árbol](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/explorer.rs), [informes del catálogo](https://github.com/stescobedo92/SqlStudio/blob/master/src/catalog.rs) y [generación de scripts](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Scripting.cs) |
| Git e IA | [Repositorio](https://github.com/stescobedo92/SqlStudio/blob/master/src/repository.rs), [paneles](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/side.rs), [acciones](https://github.com/stescobedo92/SqlStudio/blob/master/src/workbench.rs) y [peticiones a proveedores](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Assistant.cs) |
| Editor | [Edición de texto y división en lotes](https://github.com/stescobedo92/SqlStudio/blob/master/src/editor.rs), [buscar y reemplazar](https://github.com/stescobedo92/SqlStudio/blob/master/src/studio/find.rs), [Formatear SQL](https://github.com/stescobedo92/SqlStudio/blob/master/src/studio/format.rs) con [su analizador](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Format.cs), [pestañas de consulta](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/query.rs) y [autocompletado](https://github.com/stescobedo92/SqlStudio/blob/master/src/completion.rs) |
| Resultados | [Cuadrícula](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/results.rs), [vista JSON](https://github.com/stescobedo92/SqlStudio/blob/master/src/json_view.rs) y [exportación CSV](https://github.com/stescobedo92/SqlStudio/blob/master/src/actions/files.rs) |
| Planes de ejecución | [Filas del plan, advertencias y el resumen para el asistente](https://github.com/stescobedo92/SqlStudio/blob/master/src/plan.rs), [comandos de planes](https://github.com/stescobedo92/SqlStudio/blob/master/src/studio/plan.rs) y [las comprobaciones de planes y el lector de XML del controlador](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Plans.cs) |

Otros módulos que conviene conocer:

| Archivo | Función |
| --- | --- |
| `src/lib.rs` | El crate de biblioteca que comparten la app y sus pruebas: `completion`, `db`, `editor`, `fonts`, `grid`, `history`, `plan`, `preferences`, `profiles` |
| `src/studio.rs` | `Studio`, la vista raíz: conexiones, pestañas, ejecuciones y sus resultados |
| `src/history.rs`, `src/history/queries.rs` | Los archivos cifrados del historial de chats y de consultas |
| `src/queries.rs`, `src/ui/history.rs` | El diálogo **Consulta → Historial…** |
| `src/suggest.rs`, `src/ui/completion.rs` | La lista de sugerencias y las búsquedas de columnas |
| `src/grid.rs` | Orden, filtro y totales exactos de las filas cargadas |
| `src/chat.rs`, `src/ui/transcript.rs`, `src/workbench/` | La conversación con la IA, sus revisiones y el progreso en vivo |
| `src/visual.rs` | La prueba visual opcional, tras la característica `visual-test` |
| `driver/Program.cs` | El bucle del protocolo y la sesión: conectar, ejecutar, leer celdas, catálogo |
| `driver/Scripting.cs` | Miembros, columnas y generación de scripts con SMO |
| `driver/Subscriptions.cs`, `driver/ChatStream.cs` | Clientes de Codex CLI y Claude Code, y respuestas en streaming |
| `driver/DatabaseTask.cs`, `TaskProtocol.cs`, `TaskQuery.cs`, `AgentSchema.cs`, `AgentQuery.cs` | Tareas de base de datos de la IA: herramientas de esquema, validación y lecturas autorizadas |
| `driver/TaskChecks.cs` | Comprobaciones de regresión sin conexión que ejecuta `--check-auth` |
| `driver/Sample.cs` | El ejemplo SQLite: `Customers`, `Products`, `Orders` y la vista `Sales` |

## Dependencias

| Lado | Dependencias principales |
| --- | --- |
| Rust | `warpui` (revisión de Git fijada), `serde` y `serde_json`, `keyring` (almacenes de Windows, Apple y Secret Service), `chacha20poly1305`, `sha2`, `directories`, `chrono`, `pulldown-cmark`, `unicode-bidi`, `tempfile` |
| .NET | `Microsoft.Data.SqlClient` y su extensión de Azure, `Microsoft.Data.Sqlite`, `Microsoft.SqlServer.TransactSql.ScriptDom`, `Microsoft.SqlServer.SqlManagementObjects` |

`Cargo.lock` y `driver/packages.lock.json` fijan todas las versiones, y el controlador solo restaura paquetes desde nuget.org. Consulta [Compilar desde el código](/es/develop/build).
