---
title: Informes del explorador
description: Qué muestra cada informe del Explorador de objetos, qué vista de catálogo o DMV lee y qué permisos de SQL Server necesita, desde los detalles de objetos y las solicitudes en curso hasta Query Store y los eventos extendidos.
---

# Informes del explorador

El Explorador de objetos trae informes de solo lectura sobre la base activa y su servidor: detalles de objetos, solicitudes en curso, diagramas y claves externas, recursos externos, Query Store, eventos extendidos, archivos y seguridad. Cada informe es un `SELECT` fijo y acotado sobre una vista de catálogo o una vista de administración dinámica (DMV). Se abre en su propia pestaña, así que puedes leer, copiar o adaptar el SQL.

**Requisitos previos**

- Una conexión a SQL Server o Azure SQL Database. El ejemplo SQLite solo ofrece **Detalles de objetos**.
- Los permisos que se indican para cada informe. Sin ellos, un informe puede devolver menos filas, ninguna fila o un error.

![Un informe del explorador abierto en su propia pestaña, con su SQL encima de los resultados](/screenshots/es/reports.png)

## Abre un informe

1. Expande la base activa en el Explorador de objetos.
2. Abre la carpeta que contiene el informe, por ejemplo **Query Store**.
3. Haz clic en el nombre del informe, por ejemplo **Consultas más lentas**.

SQL Studio abre una pestaña con el nombre del informe, escribe su SQL en el editor y lo ejecuta. Dos informes tienen además un icono en la barra y una entrada en el menú **Ver**: **Detalles de objetos** y **Monitor de actividad**.

Los informes son instantáneas. Para ver datos más recientes, vuelve a hacer clic en el informe (abre una pestaña nueva) o pulsa **F5** en su pestaña.

::: info Cómo se ejecutan los informes
Un informe se ejecuta en cuanto lo abres, en la única sesión de la conexión y cuando la conexión está libre. Abrirlo no cuenta como ejecución del editor, así que no queda en el [historial de consultas](/es/run/history). En cambio, pulsar **F5** en la pestaña de un informe es una ejecución normal del editor: se registra y pasa por la [Protección de Producción](/es/run/production) como cualquier script.
:::

## Dónde está cada informe

| Informe | Ubicación |
| --- | --- |
| **Detalles de objetos** | Icono de la barra, menú **Ver** |
| **Monitor de actividad** | Icono de la barra, menú **Ver** |
| **Diagramas guardados**, **Claves externas** | Carpeta **Diagramas de base de datos** |
| **Orígenes de datos externos**, **Tablas externas** | Carpeta **Recursos externos** |
| **Tipos definidos por el usuario** | **Programación → Tipos** |
| **Opciones de Query Store**, **Consultas más lentas** | Carpeta **Query Store** |
| **Sesiones de eventos** | Carpeta **Eventos extendidos** |
| **Eventos recientes en memoria**, **Destinos de sesiones activas** | Carpeta **XEvent Profiler** |
| **Archivos de datos**, **Esquemas de partición** | Carpeta **Almacenamiento** |
| **Usuarios**, **Roles**, **Esquemas**, **Permisos** | Carpeta **Seguridad** |

## Permisos de un vistazo

SQL Server aplica dos tipos de reglas:

- Las **vistas de catálogo**, como `sys.objects` y `sys.foreign_keys`, solo muestran los objetos de los que eres dueño o sobre los que tienes algún permiso. Microsoft lo llama [visibilidad de metadatos](https://learn.microsoft.com/sql/relational-databases/security/metadata-visibility-configuration). Por eso un informe sobre una vista de catálogo funciona para todo el mundo, pero puede listar menos filas.
- Las **DMV** necesitan permisos de estado. Según la documentación de Microsoft, una DMV de ámbito de servidor necesita `VIEW SERVER STATE` hasta SQL Server 2019 y `VIEW SERVER PERFORMANCE STATE` a partir de SQL Server 2022, y una de ámbito de base de datos necesita `VIEW DATABASE STATE` o, a partir de SQL Server 2022, `VIEW DATABASE PERFORMANCE STATE`.

| Informe | Lee | Permiso según la documentación de Microsoft |
| --- | --- | --- |
| **Detalles de objetos** | `sys.objects` | Visibilidad de metadatos |
| **Monitor de actividad** | `sys.dm_exec_requests` | `VIEW SERVER STATE` (2019 y anteriores) o `VIEW SERVER PERFORMANCE STATE` (2022 y posteriores) para ver otras sesiones |
| **Diagramas guardados** | `dbo.sysdiagrams` | `SELECT` sobre `dbo.sysdiagrams` |
| **Claves externas** | `sys.foreign_keys` | Visibilidad de metadatos |
| **Orígenes de datos externos** | `sys.external_data_sources` | Visibilidad de metadatos |
| **Tablas externas** | `sys.external_tables` | Visibilidad de metadatos |
| **Tipos definidos por el usuario** | `sys.types` | Visibilidad de metadatos |
| **Opciones de Query Store** | `sys.database_query_store_options` | `VIEW DATABASE STATE`, o `VIEW DATABASE PERFORMANCE STATE` (2022 y posteriores) |
| **Consultas más lentas** | Vistas `sys.query_store_*` | `VIEW DATABASE STATE`, o `VIEW DATABASE PERFORMANCE STATE` (2022 y posteriores) |
| **Sesiones de eventos** | `sys.server_event_sessions` (SQL Server), `sys.database_event_sessions` (Azure SQL Database) | `VIEW SERVER STATE` (2019 y anteriores) o `VIEW SERVER PERFORMANCE STATE` (2022 y posteriores); en Azure SQL Database, `VIEW DATABASE PERFORMANCE STATE` |
| **Eventos recientes en memoria**, **Destinos de sesiones activas** | `sys.dm_xe_sessions` y `sys.dm_xe_session_targets`, o las vistas `sys.dm_xe_database_*` en Azure SQL Database | `VIEW SERVER STATE` / `VIEW SERVER PERFORMANCE STATE`; en Azure SQL Database, `VIEW DATABASE PERFORMANCE STATE` |
| **Archivos de datos** | `sys.database_files` | Pertenencia a `public` |
| **Esquemas de partición** | `sys.partition_schemes` | Visibilidad de metadatos |
| **Usuarios**, **Roles** | `sys.database_principals` | Te ves a ti, los roles fijos y las entidades sobre las que tienes permiso |
| **Esquemas** | `sys.schemas` | Visibilidad de metadatos |
| **Permisos** | `sys.database_permissions` | Ves tus propios permisos; los de otros requieren `VIEW DEFINITION`, `ALTER ANY USER` o algún permiso sobre ese usuario |

Por ejemplo, para darle a un lector el permiso de estado de la base:

```sql
GRANT VIEW DATABASE STATE TO [report_reader];
```

## Detalles de objetos y actividad

### Detalles de objetos

Lista hasta 1000 objetos de usuario de la base activa, ordenados por esquema y nombre, con `schema`, `name`, `type_desc`, `create_date` y `modify_date`.

```sql
SELECT TOP (1000) SCHEMA_NAME(schema_id) AS [schema], name, type_desc, create_date, modify_date
FROM sys.objects WHERE is_ms_shipped=0 ORDER BY 1,2;
```

Te sirve para responder "¿qué cambió hace poco?". Ordena las filas cargadas haciendo clic dos veces en el encabezado `modify_date`. Consulta [Ordenar, filtrar y resumir](/es/run/results).

En el ejemplo SQLite, este informe lista las tablas y vistas del ejemplo con el `sql` que tienen guardado.

### Monitor de actividad

::: tip Un monitor que se actualiza solo
Para ver sesiones que se actualizan cada pocos segundos, sesiones inactivas que mantienen transacciones y cadenas de bloqueo dibujadas como un árbol, usa **Conexión → Monitor de actividad en vivo** (**Ctrl+Shift+A**). Consulta [Monitor de actividad en vivo](/es/explore/activity-monitor).
:::

Lista hasta 1000 solicitudes en curso en el servidor, salvo la que usa SQL Studio para preguntar, ordenadas por tiempo transcurrido:

| Columna | Significado |
| --- | --- |
| `session_id` | La sesión que ejecuta la solicitud. |
| `database` | La base en la que se ejecuta. |
| `status`, `command` | Qué está haciendo, por ejemplo `running` y `SELECT`. |
| `blocking_session_id` | La sesión que la bloquea, o 0. |
| `wait_type`, `wait_time` | Qué está esperando y cuánto tiempo, en milisegundos. |
| `cpu_time`, `total_elapsed_time` | Tiempo de CPU y tiempo transcurrido, en milisegundos. |
| `reads`, `writes` | Lecturas y escrituras hasta el momento. |

Una fila con `blocking_session_id` distinto de cero está esperando a otra sesión. Sin el permiso de estado del servidor solo ves tu propia sesión, que el informe excluye, así que el informe sale vacío.

::: info Azure SQL Database
Microsoft documenta que en Azure SQL Database no se puede conceder `VIEW SERVER STATE` y que ahí `sys.dm_exec_requests` se limita a tu propia conexión. Cuenta con que el **Monitor de actividad** salga vacío en Azure SQL Database.
:::

El **Monitor de actividad** no está disponible en el ejemplo SQLite.

## Diagramas y claves externas

### Diagramas guardados

Lista hasta 1000 diagramas de base de datos guardados con SQL Server Management Studio, con `diagram_id`, `name`, `principal_id` y `version`. Si `dbo.sysdiagrams` no existe o no puedes verla, el informe devuelve una sola fila: **No visible diagrams**. SQL Studio lista los diagramas, pero no los dibuja.

### Claves externas

Lista hasta 1000 claves externas con el `schema` y la `table` a las que pertenecen, el `name` de la clave y la `referenced_table`.

```sql
SELECT TOP (1000) OBJECT_SCHEMA_NAME(parent_object_id) AS [schema], OBJECT_NAME(parent_object_id) AS [table], name, OBJECT_NAME(referenced_object_id) AS referenced_table
FROM sys.foreign_keys ORDER BY 1,2,3;
```

Es la forma más rápida de ver cómo se relacionan las tablas antes de escribir un join. Para ver las columnas de cada clave, adáptalo así:

```sql
SELECT f.name AS foreign_key,
       OBJECT_SCHEMA_NAME(k.parent_object_id) + N'.' + OBJECT_NAME(k.parent_object_id) AS child_table,
       pc.name AS child_column,
       OBJECT_SCHEMA_NAME(k.referenced_object_id) + N'.' + OBJECT_NAME(k.referenced_object_id) AS parent_table,
       rc.name AS parent_column
FROM sys.foreign_key_columns AS k
JOIN sys.foreign_keys AS f ON f.object_id = k.constraint_object_id
JOIN sys.columns AS pc ON pc.object_id = k.parent_object_id AND pc.column_id = k.parent_column_id
JOIN sys.columns AS rc ON rc.object_id = k.referenced_object_id AND rc.column_id = k.referenced_column_id
ORDER BY child_table, foreign_key, k.constraint_column_id;
```

## Programación y recursos externos

| Informe | Columnas | Hasta |
| --- | --- | --- |
| **Tipos definidos por el usuario** | `schema`, `name`, `max_length`, `is_table_type` | 1000 filas |
| **Orígenes de datos externos** | `name`, `type_desc`, `location` | 1000 filas |
| **Tablas externas** | `schema`, `name`, `location` | 1000 filas |

Los informes de recursos externos solo devuelven filas en servidores y bases que usan orígenes de datos externos o tablas externas, como PolyBase o la virtualización de datos.

## Query Store

Query Store guarda dentro de cada base un historial de consultas, planes y estadísticas de ejecución. Viene activado de forma predeterminada en Azure SQL Database. En SQL Server, el dueño de la base puede activarlo:

```sql
ALTER DATABASE CURRENT SET QUERY_STORE = ON;
```

### Opciones de Query Store

Devuelve todas las columnas de `sys.database_query_store_options`, entre ellas `actual_state_desc` (por ejemplo `READ_WRITE` u `OFF`), el modo de captura y el tamaño de almacenamiento. Revisa este informe primero cuando **Consultas más lentas** salga vacío.

### Consultas más lentas

Lista las 50 entradas más lentas por duración media, con `query_id`, `last_execution_time`, `count_executions`, `average_ms` y `query_sql_text`.

```sql
SELECT TOP (50) q.query_id, s.last_execution_time, s.count_executions, s.avg_duration / 1000.0 AS average_ms, t.query_sql_text
FROM sys.query_store_runtime_stats s JOIN sys.query_store_plan p ON s.plan_id=p.plan_id
JOIN sys.query_store_query q ON p.query_id=q.query_id JOIN sys.query_store_query_text t ON q.query_text_id=t.query_text_id
ORDER BY s.avg_duration DESC;
```

Query Store guarda las estadísticas de ejecución por plan y por intervalo de tiempo, así que el mismo `query_id` puede aparecer en varias filas. Para optimizar una de estas consultas, copia su texto en una pestaña y revisa su [plan de ejecución](/es/performance/plans).

## Eventos extendidos

### Sesiones de eventos

Lista hasta 1000 sesiones de eventos extendidos definidas en el servidor (`sys.server_event_sessions`) o, en Azure SQL Database, las sesiones de ámbito de base de datos (`sys.database_event_sessions`), con todas las columnas de esa vista.

### Eventos recientes en memoria

Lee hasta 100 eventos recientes de los destinos `ring_buffer` de las sesiones que están en marcha, del más nuevo al más antiguo: el `name` de la sesión, `utc_time`, `event_name` y `details` (el evento en XML). Aquí solo aparecen eventos de sesiones en marcha que tengan un destino `ring_buffer`. En SQL Server, la sesión integrada `system_health` suele tener uno.

### Destinos de sesiones activas

Lista hasta 100 destinos de sesiones en marcha con `name`, `target_name`, `execution_count` y `target_data`.

### Pruébalo con tu propia sesión

En un servidor de pruebas donde tengas `ALTER ANY EVENT SESSION`, crea una sesión pequeña, ejecuta unas cuantas consultas y abre **Eventos recientes en memoria**:

```sql
CREATE EVENT SESSION [StudioDemo] ON SERVER
ADD EVENT sqlserver.sql_batch_completed
ADD TARGET package0.ring_buffer;

ALTER EVENT SESSION [StudioDemo] ON SERVER STATE = START;
```

Cuando termines, limpia:

```sql
ALTER EVENT SESSION [StudioDemo] ON SERVER STATE = STOP;
DROP EVENT SESSION [StudioDemo] ON SERVER;
```

En Azure SQL Database, usa `ON DATABASE` en lugar de `ON SERVER`.

::: warning Los datos de los eventos pueden ser sensibles
Los eventos pueden incluir texto de consultas y valores. Trata los resultados con el mismo cuidado que los datos que describen.
:::

## Almacenamiento

| Informe | Columnas |
| --- | --- |
| **Archivos de datos** | `name`, `type_desc` (`ROWS` o `LOG`), `state_desc` y `size_mb` (el tamaño del archivo en megabytes) |
| **Esquemas de partición** | `name`, `data_space_id`, `function_id` |

## Seguridad

| Informe | Columnas |
| --- | --- |
| **Usuarios** | `name`, `type_desc` y `default_schema_name` de usuarios SQL, usuarios y grupos de Windows, y usuarios y grupos externos (Microsoft Entra) |
| **Roles** | `name` e `is_fixed_role` de los roles de base de datos |
| **Esquemas** | `name` y `owner_name` |
| **Permisos** | `grantee`, `class_desc`, `state_desc` (por ejemplo `GRANT` o `DENY`) y `permission_name` |

Cada informe de seguridad devuelve hasta 1000 filas. Para comprobar lo que puedes hacer tú, compara **Permisos** con una pregunta directa al servidor:

```sql
SELECT permission_name
FROM fn_my_permissions(NULL, 'DATABASE')
ORDER BY permission_name;
```

## Solución de problemas

| Problema | Causa probable |
| --- | --- |
| `VIEW SERVER STATE permission was denied` o un error parecido | El informe lee una DMV. Pide el permiso de estado que se indica arriba. |
| El **Monitor de actividad** sale vacío | Solo se está ejecutando tu solicitud, te falta el permiso de estado del servidor o estás en Azure SQL Database. |
| **Consultas más lentas** sale vacío | Query Store está desactivado o todavía no tiene datos. Revisa **Opciones de Query Store**. |
| **Eventos recientes en memoria** sale vacío | Ninguna sesión en marcha tiene un destino `ring_buffer`, o te falta el permiso de estado del servidor. |
| Un informe de seguridad solo muestra tu usuario | No tienes permiso para ver otras entidades de seguridad. |
| Un informe aparece en gris o no hace nada | La conexión está ocupada. Espera o pulsa **Esc**. |

## Siguientes pasos

- [Genera scripts](/es/explore/scripting) de los objetos que encontraste en un informe.
- Revisa los [planes de ejecución](/es/performance/plans) de una consulta lenta de Query Store.
- Mide una consulta con las [estadísticas de E/S y tiempo](/es/performance/statistics).
