---
title: Monitor de actividad en vivo
description: Observa cómo se actualizan cada pocos segundos las sesiones y solicitudes de un servidor, sigue las cadenas de bloqueo desde el bloqueador principal, lista las consultas principales de Query Store y termina una sesión de forma segura, con los permisos que necesita cada parte.
---

# Monitor de actividad en vivo

El **Monitor de actividad en vivo** muestra lo que hace un servidor en este momento: quién está conectado, qué ejecuta cada sesión, qué espera y quién bloquea a quién. Se actualiza cada pocos segundos mientras su pestaña está en pantalla.

**Lo que aprenderás**

- Cómo abrir el monitor y controlar su actualización.
- Cómo leer las sesiones, las cadenas de bloqueo y las consultas principales.
- Cómo copiar o abrir el SQL de una sesión, y cómo terminar una sesión de forma segura.
- Qué permisos necesita cada parte y qué no hace nunca el monitor.

**Requisitos previos**

- Una conexión a SQL Server o Azure SQL Database. El ejemplo SQLite no tiene sesiones que observar.
- Para ver otras sesiones: `VIEW SERVER STATE` en SQL Server 2019 y anteriores, `VIEW SERVER PERFORMANCE STATE` (o `VIEW SERVER STATE`) en SQL Server 2022 y posteriores, o `VIEW DATABASE STATE` en Azure SQL Database. Consulta [Permisos](#permissions).

::: tip ¿Informe o monitor?
El informe **Monitor de actividad** del menú **Ver** ejecuta una sola instantánea de las solicitudes en curso en una pestaña del editor. El **Monitor de actividad en vivo** se actualiza solo, incluye las sesiones inactivas que mantienen transacciones y dibuja las cadenas de bloqueo. Consulta [Informes del explorador](/es/explore/reports).
:::

## Abrir el monitor

Pulsa **Ctrl+Shift+A** o elige **Conexión → Monitor de actividad en vivo**. Se abre una pestaña llamada **Monitor de actividad** en la conexión actual. Si la conexión ya tiene una, SQL Studio pasa a ella.

![El monitor de actividad en vivo con las sesiones, su inicio de sesión, equipo, programa, base de datos, estado, espera y SQL](/screenshots/es/activity-monitor.png)

::: info Sobre estas imágenes
Las sesiones de estas imágenes son inventadas para la documentación. Los inicios de sesión como `app_reporting` y los equipos como `app-server-01` no son reales.
:::

## Controlar la actualización

| Control | Qué hace |
| --- | --- |
| **Cada 2 s**, **5 s**, **10 s** | Cada cuánto se actualiza el monitor. 5 segundos de forma predeterminada. |
| **Pausar** / **Reanudar** | Detiene o reanuda la actualización automática. Las filas siguen en pantalla. |
| **Actualizar** (o **F5**) | Actualiza ahora y reanuda un monitor en pausa. |

La parte derecha de la barra indica cuándo se actualizaron las filas por última vez, o por qué no:

- **En pausa**: pausaste el monitor.
- **En pausa mientras se ejecuta una consulta**: la conexión está ejecutando otra cosa. Consulta [Una operación por conexión](#one-operation-per-connection).

El monitor solo se actualiza mientras su pestaña está en pantalla. En otra pestaña, en otra conexión o detrás de un diálogo, espera.

## Sesiones

**Sesiones** lista las sesiones del servidor, salvo la propia sesión de SQL Studio en esta conexión, que nunca aparece. Incluye las sesiones del sistema que intervienen en un bloqueo. Las sesiones bloqueadas aparecen primero, sombreadas.

| Columna | Significado |
| --- | --- |
| **Sesión** | El identificador de la sesión. |
| **Inicio de sesión**, **Equipo**, **Programa** | Quién se conectó, desde qué equipo y con qué aplicación. El cliente informa los nombres de equipo y programa, así que pueden no ser exactos. |
| **Base de datos** | La base de datos que usa la solicitud o la sesión. |
| **Estado** | `running`, `runnable`, `suspended` (en espera) o `sleeping` (conectada, sin solicitud). |
| **Comando** | Lo que hace la solicitud, como `SELECT` o `UPDATE`. |
| **Espera** | El tipo de espera y cuánto lleva esperando la solicitud, como `LCK_M_U · 48.2 s`. |
| **Bloqueada por** | La sesión que bloquea a esta. |
| **CPU**, **Lecturas**, **Transcurrido** | El tiempo de CPU en milisegundos, las lecturas lógicas y el tiempo transcurrido de la solicitud en curso. |
| **SQL** | La primera línea del lote que envió el cliente, o de la instrucción en curso de una llamada a un procedimiento. Una sesión inactiva muestra su último lote. |

Cuando el panel es estrecho, **Equipo**, **Programa**, **Comando**, **CPU**, **Lecturas** y **Transcurrido** se ocultan primero.

## Cadenas de bloqueo

**Bloqueos** muestra solo las sesiones que intervienen en un bloqueo, como un árbol. Cada cadena empieza por su **bloqueador principal**, marcado con un candado, y lista las sesiones que esperan detrás de él, un nivel por salto. **En espera** cuenta las sesiones que esperan detrás de cada una, directa o indirectamente. La cadena con más sesiones en espera aparece primero.

![La vista Bloqueos: un bloqueador principal con las sesiones que esperan detrás de él](/screenshots/es/activity-blocking.png)

Un bloqueador principal suele ser una sesión **inactiva** (`sleeping`) con una transacción abierta: una aplicación que empezó una transacción y nunca la confirmó. Su columna **SQL** muestra el último lote que envió.

Casos especiales:

- Un bloqueador que la lista no muestra, como la propia sesión de SQL Studio o una sesión que tu inicio de sesión no puede ver, sigue encabezando su cadena, con el nombre **La propia sesión de SQL Studio** o **No listada**.
- Las sesiones que se bloquean entre sí en un ciclo se muestran una sola vez, marcadas con **ciclo**, empezando por el identificador de sesión más bajo.
- Una consulta paralela que se indica a sí misma como bloqueadora no forma una cadena.

## Consultas principales

**Consultas principales** lista las 50 consultas con más **CPU**, **Duración** o **Lecturas** lógicas totales en Query Store durante las últimas 24 horas, en la base de datos actual. Elige el orden con los botones de la barra.

| Columna | Significado |
| --- | --- |
| **Consulta** | El identificador de la consulta en Query Store. |
| **Ejecuciones** | Cuántas veces se ejecutó. |
| **CPU (ms)**, **Duración (ms)**, **Lecturas lógicas** | Totales de todos sus planes y ejecuciones. |
| **Última ejecución (UTC)** | Cuándo se ejecutó por última vez. |
| **SQL** | La primera línea de su texto. |

Query Store debe estar activado en la base de datos. Cuando está desactivado, el monitor lo indica: actívalo con `ALTER DATABASE … SET QUERY_STORE = ON`.

## Copiar o abrir el SQL de una sesión

Selecciona una fila y después:

- **Copiar SQL**, o **Ctrl+C**, copia su texto SQL completo.
- **Abrir SQL en pestaña nueva** lo inserta en una pestaña de consulta nueva. **SQL Studio nunca lo ejecuta.** Revísalo y ejecútalo tú si es lo que quieres.

Usa las flechas, **Re Pág**, **Av Pág**, **Inicio** y **Fin** para moverte por la lista.

## Terminar una sesión

Terminar una sesión detiene su instrucción en curso y revierte su transacción abierta. Úsalo con una sesión que bloquea a otras y que sabes que se puede detener.

1. Selecciona la sesión en **Sesiones** o en **Bloqueos**.
2. Elige **Terminar sesión…**.
3. Revisa la confirmación. Indica el identificador de la sesión, el inicio de sesión, el equipo, el programa, la base de datos, el estado y las transacciones abiertas.
4. Elige **Terminar sesión** o **Cancelar**.

![La confirmación antes de terminar una sesión, con su inicio de sesión, equipo, programa y base de datos](/screenshots/es/activity-kill-confirm.png)

En una conexión de **Producción**, SQL Studio vuelve a preguntar, con el distintivo de Producción, el servidor y la base de datos, antes de enviar nada:

![La segunda confirmación en una conexión de Producción](/screenshots/es/activity-kill-production.png)

SQL Studio se niega a terminar:

- **Su propia sesión.** *Es la propia sesión de SQL Studio.*
- **Las sesiones del sistema**: identificador de sesión 50 o menor, o que no son un proceso de usuario. *Las sesiones del sistema no se terminan desde SQL Studio.*

### Cómo termina SQL Studio una sesión de forma segura

`KILL` no admite variables, así que su instrucción se construye con el identificador de la sesión. SQL Studio la construye solo a partir de un número entero:

1. La aplicación envía el identificador de la sesión como un número JSON, junto con el inicio de sesión y la hora de inicio de sesión que te mostró.
2. El controlador solo acepta un número JSON que contenga un entero de 51 a 32767. Un texto, una fracción o un exponente se rechazan con *Elige una sesión que terminar: un número entero de 51 a 32767.*
3. Antes de `KILL`, el controlador comprueba en el servidor, con parámetros, que la sesión no sea la suya, que sea un proceso de usuario y que siga teniendo el mismo inicio de sesión y la misma hora de inicio de sesión. Un identificador de sesión que una conexión nueva reutilizó desde que lo viste se rechaza con *La sesión N pertenece ahora a otra conexión.*
4. Solo entonces ejecuta `KILL N;`.

## Una operación por conexión {#one-operation-per-connection}

Una conexión ejecuta una operación a la vez. Las actualizaciones del monitor son consultas breves de solo lectura en la propia sesión de la conexión:

- Mientras la conexión ejecuta una consulta, un plan, una exportación o un comando de transacción, el monitor omite su actualización e indica **En pausa mientras se ejecuta una consulta**.
- Si ejecutas una consulta mientras hay una actualización en curso, la actualización cede el paso: SQL Studio la cancela e inicia tu consulta de inmediato. La protección de Producción se sigue aplicando a tu consulta.
- El monitor no inicia ninguna transacción. Sus consultas son instrucciones `SELECT` sueltas.

Para un monitor que siga actualizándose durante una consulta larga, abre una segunda conexión al mismo servidor y abre el monitor ahí.

## Permisos {#permissions}

| Parte | Necesita |
| --- | --- |
| Otras sesiones en **Sesiones** y **Bloqueos** | `VIEW SERVER STATE` (SQL Server 2019 y anteriores), `VIEW SERVER PERFORMANCE STATE` o `VIEW SERVER STATE` (SQL Server 2022 y posteriores), `VIEW DATABASE STATE` (Azure SQL Database) |
| **Consultas principales** | `VIEW DATABASE STATE` en la base de datos |
| **Terminar sesión…** | `ALTER ANY CONNECTION` en SQL Server, `KILL DATABASE CONNECTION` en Azure SQL Database |

Sin el permiso para ver otras sesiones, SQL Server muestra solo las tuyas, que el monitor oculta. El monitor comprueba primero el permiso e indica *Solo se ven tus propias sesiones: este inicio de sesión no tiene VIEW SERVER STATE (VIEW DATABASE STATE en Azure SQL Database).* En Azure SQL Database, el monitor abarca las conexiones a la base de datos actual.

## Qué lee el monitor

Cada consulta es SQL fijo, de solo lectura y con parámetros. Las sesiones vienen de `sys.dm_exec_sessions`, `sys.dm_exec_requests`, `sys.dm_exec_sql_text` y `sys.dm_exec_input_buffer`, como máximo 500 sesiones y los primeros 65.536 caracteres del SQL de cada una. Las consultas principales vienen de las vistas de Query Store `sys.query_store_runtime_stats`, `sys.query_store_plan`, `sys.query_store_query` y `sys.query_store_query_text`. Nada de lo que muestra el monitor se guarda.

## Solución de problemas

| Lo que ves | Qué significa |
| --- | --- |
| *El monitor de actividad requiere SQL Server.* | El ejemplo SQLite no tiene sesiones. Conéctate a un servidor. |
| Una lista **Sesiones** vacía | No hay otras sesiones, o no tienes permiso para verlas. Busca el aviso de permisos. |
| **En pausa mientras se ejecuta una consulta** | La conexión ejecuta otra cosa. El monitor se reanuda solo. |
| *La sesión N terminó o este inicio de sesión no puede verla.* | La sesión terminó antes del `KILL`, o el inicio de sesión no puede verla. |
| *La sesión N pertenece ahora a otra conexión.* | El identificador se reutilizó. Actualiza y vuelve a comprobar. |
| Un error de permisos en **Terminar sesión…** | Al inicio de sesión le falta `ALTER ANY CONNECTION` o `KILL DATABASE CONNECTION`. |

## Siguientes pasos

- [Informes del explorador](/es/explore/reports)
- [Transacciones](/es/run/transactions)
- [Modelo de seguridad y privacidad](/es/security)
