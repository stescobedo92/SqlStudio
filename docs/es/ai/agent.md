---
title: Tareas del Agente
description: Deja que el asistente consulte tu esquema y ejecute consultas de solo lectura verificadas en una tarea que autorizas, sigue su Actividad, entiende sus límites y su validador, y permite un cambio en un único bloque revisado.
---

# Tareas del Agente

En el modo **Agente**, el asistente hace el trabajo en lugar de limitarse a escribir SQL. En una tarea que autorizas, busca en tu esquema, consulta las tablas y sus claves foráneas reales, escribe instrucciones `SELECT`, hace que SQL Studio las verifique y las ejecute, las corrige cuando fallan y responde a partir de los resultados. Cada consulta que ejecuta es una lectura que SQL Studio comprobó antes. Los cambios en los datos siempre necesitan una revisión aparte del SQL exacto.

**Requisitos previos**

- Una conexión a SQL Server, Azure SQL Database o el ejemplo SQLite. Las tareas del agente se ejecutan en la conexión de la pestaña.
- Un proveedor configurado y listo. Consulta [Configurar el asistente](/es/ai/).
- Una cuenta de base de datos con solo los permisos que necesitas. Los permisos propios de SQL Server se aplican a cada consulta.

## Ejecuta una tarea

1. Abre la tabla o la vista con la que quieres trabajar, o cualquier pestaña de consulta. Comprueba la base de datos que aparece junto a **Agente**, arriba del chat. Para compartir SQL, marca **Adjuntar pestaña** o selecciona algo de SQL para **Adjuntar selección**.
2. Selecciona **Agente** y describe la tarea, por ejemplo: *Muestra los cinco primeros pedidos y clientes en cuadrículas separadas y luego únelos usando la clave foránea real.* Pulsa **Enviar**.
3. Se abre **¿Autorizar esta tarea?**. Revísala (consulta [La autorización de la tarea](#the-task-approval)) y elige **Permitir lecturas**.
4. Sigue el trabajo en **Actividad**. Cada lectura que termina bien tiene su propia cuadrícula en **Resultados**, y en el chat aparece una vista previa corta. El editor conserva tu script.

![Una tarea del agente con la Actividad desplegada, las vistas previas de las lecturas y la respuesta final](/screenshots/es/ai-agent-task.png)

## La autorización de la tarea {#the-task-approval}

![El diálogo ¿Autorizar esta tarea? con los dos modos y la opción de compartir](/screenshots/es/ai-approval.png)

**¿Autorizar esta tarea?** muestra qué va a tocar la tarea y qué puede hacer:

| Parte | Qué revisar |
| --- | --- |
| Primera línea | La base de datos y el servidor (o **SQLite** en el ejemplo). |
| Segunda línea | El proveedor, el modelo y la pestaña. |
| **Preguntar · consultar esquema** | *Busca tablas y claves. Valida SQL sin consultar filas.* El botón pasa a ser **Usar esquema**. |
| **Agente · permitir consultas de solo lectura** | *Consulta el esquema y ejecuta hasta ocho SELECT verificados.* El botón pasa a ser **Permitir lecturas**. |
| **Enviar hasta 5 filas × 6 columnas por resultado para análisis** | Desactivada por defecto. Deja que el modelo vea una vista previa pequeña de cada resultado. Con un plan adjunto, cubre también los conteos de filas y los parámetros del plan. |
| Notas | *Sin compartir, el modelo ve esquema, diagnósticos y conteos aproximados.* y *Hasta 12 llamadas en 10 min. Los cambios requieren otro permiso.* |

**Permitir lecturas** da permiso solo para esta tarea. El siguiente mensaje vuelve a preguntar. La autorización también pertenece a esta pestaña, esta conexión y esta base de datos: si cualquiera de ellas cambia antes de que empiece la tarea, no se ejecuta nada.

::: info Quién decide
El modelo solo puede *pedirle* a SQL Studio que busque, describa o lea. Nunca tiene credenciales de la base de datos, no puede autorizar nada y no puede convertir una lectura en una escritura. SQL Studio realiza cada paso en tu conexión y rechaza todo lo que queda fuera de las reglas que siguen.
:::

## Qué puede hacer el agente

| Paso | Qué hace | Límites |
| --- | --- | --- |
| **Buscar** | Encuentra tablas y vistas cuyo nombre, o el de alguna de sus columnas, contiene un término. | Hasta 40 coincidencias por búsqueda. |
| **Describir** | Lee las columnas de tablas o vistas, con sus tipos de datos, las columnas de la clave primaria y las claves foráneas declaradas y activas en ambos sentidos. | Hasta 4 nombres por petición y 16 objetos por tarea. |
| **Leer** | Ejecuta un `SELECT` verificado. | Hasta 8 intentos de lectura por tarea. |

Cuando empieza la tarea, SQL Studio lee la lista de tablas y vistas de la base de datos actual. Luego consulta enseguida hasta cuatro objetos: primero la tabla o vista de la vista previa de esta pestaña y después los objetos que se nombran en tu mensaje, en la conversación reciente o en el adjunto.

## Qué puede referenciar o llamar una lectura del agente {#what-an-agent-read-may-reference-or-call}

SQL Studio comprueba cada lectura en tu equipo antes de que la vea el servidor. En SQL Server analiza la instrucción con el analizador de T-SQL y solo la acepta si cumple esto:

| Regla | Detalles |
| --- | --- |
| Una sola instrucción | Exactamente un `SELECT`, sin `INTO`. Una petición con varios `SELECT` se divide en lecturas separadas cuando cada una cumple las reglas por sí sola. |
| `WITH` de solo lectura | Se permiten expresiones de tabla comunes. Una CTE solo puede referenciarse después de declararse en la misma consulta. |
| Solo objetos consultados | Cada tabla o vista debe ir calificada con su esquema, existir en la base de datos actual y haber sido consultada. SQL Studio la consulta automáticamente cuando hace falta, hasta 16 por consulta. |
| Orígenes de tabla simples | Tablas, vistas, combinaciones y tablas derivadas. Nada de funciones con valores de tabla, `OPENROWSET`, `OPENQUERY`, `OPENDATASOURCE`, orígenes masivos, otras bases de datos ni servidores vinculados. |
| Sin sugerencias ni efectos secundarios | Nada de sugerencias de tabla o de consulta, variables, `NEXT VALUE FOR` ni llamadas a métodos. |
| Solo funciones de la lista | De agregado (`COUNT`, `COUNT_BIG`, `SUM`, `AVG`, `MIN`, `MAX`, `STRING_AGG` …), de ventana y clasificación (`ROW_NUMBER`, `RANK`, `LAG`, `LEAD` …), de texto (`LEN`, `SUBSTRING`, `REPLACE`, `CONCAT`, `FORMAT` …), de fecha (`GETDATE`, `DATEADD`, `DATEDIFF`, `EOMONTH`, `DATETRUNC` …), matemáticas (`ABS`, `ROUND`, `POWER` …), de conversión (`CAST`, `CONVERT`, `TRY_CAST`, `PARSE` …), lógicas (`ISNULL`, `COALESCE`, `IIF`, `CHOOSE` …) y JSON (`JSON_VALUE`, `JSON_QUERY`, `ISJSON` …), además de `NEWID`, `CHECKSUM` y `HASHBYTES`. |

Las funciones que devuelven metadatos o datos de seguridad o de la sesión, como `DB_NAME`, `OBJECT_DEFINITION`, `CURRENT_USER` o `LOGINPROPERTY`, y las llamadas que envían valores a modelos o servicios externos se rechazan **por su nombre**, para que el modelo pueda sustituirlas.

Después, SQL Server enlaza la instrucción con `sp_describe_first_result_set`, que comprueba cada nombre de tabla y de columna **sin ejecutarla**. Solo entonces SQL Studio ejecuta la lectura. Cada lectura puede tardar hasta 90 segundos.

En el ejemplo SQLite, SQLite prepara la instrucción y SQL Studio solo la acepta si lee tablas de `main`, es una única instrucción de solo lectura y no llama a funciones de archivos ni de extensiones.

### Cuando se rechaza una lectura

Una lectura rechazada devuelve al modelo un diagnóstico corto, nunca el texto del mensaje del servidor. Estos diagnósticos son textos fijos en inglés, así que también los verás en inglés en **Actividad**:

| Diagnóstico | Significado |
| --- | --- |
| `SQL Server 207`, `209` o `4104` | Columna o alias desconocido o ambiguo. Se le indica al modelo que consulte las columnas y claves exactas. |
| `SQL Server 208` | Objeto no encontrado. Se le indica al modelo que busque un nombre visible calificado con su esquema. |
| `SQL Server 229` | Permiso denegado. Se le indica al modelo que se detenga y explique el acceso que falta. |
| Una función rechazada | `DB_NAME is not available in agent reads…`, con las familias permitidas. |

Si una lectura falla *mientras* devuelve filas (por ejemplo, un error de conversión en un valor), el modelo recibe un mensaje genérico salvo que hayas elegido compartir resultados, porque un error así puede depender de tus datos. Repetir una consulta que ya se intentó se bloquea y no cuenta como intento.

## Límites de una tarea

| Límite | Valor |
| --- | --- |
| Llamadas al modelo | 12 por tarea. La última se reserva para la respuesta final: cuando la tarea llega a su límite de llamadas o de lecturas, el modelo tiene que terminar y cualquier otra petición se bloquea. |
| Intentos de lectura | 8 por tarea, incluidas las lecturas que no pasan la validación. |
| Tiempo | 10 minutos por tarea. |
| Objetos consultados | 16 por tarea. |

Cada llamada al modelo, incluidos los reintentos, puede contar para tu plan o tu cuota de API.

## Actividad

**Actividad**, arriba de cada respuesta, enumera lo que pasó de verdad. Mientras la tarea se ejecuta está desplegada. Después, haz clic en ella para desplegarla o plegarla. Las etapas son:

| Etapa | Significado |
| --- | --- |
| **Verificando sesión** | SQL Studio confirma que el cliente de suscripción tiene la sesión iniciada. |
| **Consultar catálogo** | Lee la lista de tablas y vistas. |
| **Buscar tablas y columnas**, **Coincidencias** | Una búsqueda y lo que encontró. |
| **Consultar columnas**, **Columnas**, **Claves foráneas** | Se describió un objeto. |
| **Llamada al modelo** | Una llamada al modelo, como `3/12 · ‹modelo›`. |
| **Validar SQL** | Se está comprobando una lectura. |
| **Ejecutar SQL** | El SQL exacto que se ejecutó. |
| **Filas devueltas** | Cuántas filas devolvió (`+` cuando se cortó en el límite de visualización). |
| **Corregir consulta** | Se rechazó una lectura y el modelo recibió un diagnóstico. |
| **Acción bloqueada** | Una petición quedó fuera de las reglas o de los límites. |
| **Reintentando respuesta** | La respuesta del proveedor se cortó y SQL Studio volvió a pedirla. |
| **Preparando respuesta** | La llamada final reservada al modelo. |
| **Tarea incompleta** | La tarea se detuvo antes de responder, con el motivo. |

La parte inferior del panel muestra la etapa actual y el tiempo transcurrido.

### Reintentos

Si el proveedor corta una respuesta, o una respuesta termina dentro de un bloque de código sin cerrar, SQL Studio descarta la respuesta entera sin ejecutar nada de ella y pide un paso más corto y completo. Lo hace hasta dos veces por tarea. Las lecturas terminadas y sus cuadrículas se conservan. Si la respuesta se corta una tercera vez, la tarea termina con *La respuesta de IA se interrumpió. Se descartó el SQL incompleto.*

### La respuesta final

La respuesta es el texto del modelo. Si se ejecutó SQL que la respuesta no cita, SQL Studio añade una sección **SQL ejecutado** con él. Si el modelo intentó lecturas pero no se ejecutó ninguna, la respuesta empieza con **No se ejecutó ninguna consulta. Revisa la actividad.** Si la tarea alcanza un límite antes de responder, la respuesta lo dice (*Se alcanzó el límite de la tarea.*), con el número de lecturas completadas (*Lecturas completadas · N.*) y *Revisa la actividad antes de continuar.*

### Detener

Pulsa **Detener** en el chat para cancelar una tarea en curso. La tarea termina con **Tarea detenida.** Las lecturas que ya terminaron conservan sus cuadrículas.

## Qué aprende el modelo de una lectura

Sin compartir, el modelo recibe el SQL que se ejecutó, los nombres de las columnas y un conteo aproximado de filas: ninguna, una, varias o el límite de visualización. Nunca recibe los valores de las filas ni el conteo exacto. Una consulta de conteo devuelve una fila, así que el modelo solo sabe que hay una fila; el número en sí aparece en SQL Studio.

Con **Enviar hasta 5 filas × 6 columnas por resultado para análisis**, recibe además el número exacto de filas y hasta cinco filas y seis columnas de cada resultado, con los valores de más de 96 caracteres acortados. Consulta [Privacidad](/es/ai/privacy).

## Corregir con agente {#fix-with-agent}

Cuando falla una consulta `SELECT` o `WITH` que ejecutaste desde el chat, aparece **Corregir con agente** en la parte inferior del panel (el cuadro de mensaje tiene que estar vacío). Rellena el cuadro con *Consulta las columnas y relaciones reales. Corrige esta consulta fallida y ejecuta el SELECT corregido para responder mi pregunta.* seguido del SQL que falló, y abre **¿Autorizar esta tarea?** con **Agente · permitir consultas de solo lectura** seleccionado. Autorízala para que el agente consulte el esquema, corrija la consulta y la ejecute.

## Permitir cambios solo en este bloque {#allow-changes-for-this-block-only}

Una tarea solo puede leer. Cuando necesites un cambio, pídelo: el asistente te muestra el SQL en un bloque normal para que lo revises a mano. Para ejecutarlo:

1. Haz clic en **Ejecutar** en el bloque. Se abre **¿Autorizar esta consulta?**.
2. En el modo Agente, la revisión tiene **Permitir cambios solo en este bloque**. Márcala. El nivel de acceso cambia de **Solo lectura** a **Lectura y escritura**, en rojo.
3. Lee el SQL entero, desplázate hasta el final y haz clic en **Permitir una vez**.

El permiso cubre este bloque, una vez. El bloque se ejecuta tal como está escrito, lote a lote, en la sesión actual. En el ejemplo SQLite, `ATTACH`, `DETACH`, `PRAGMA` y `load_extension` siguen rechazados aunque se permitan cambios. La autorización de la tarea nunca permite escrituras, y una escritura nunca puede pedirse como lectura.

::: danger Revisa los cambios como tus propios scripts
Un bloque con cambios se ejecuta sin la [Protección de Producción](/es/run/production): esta revisión es la confirmación. Comprueba el servidor y la base de datos arriba del diálogo, usa una transacción si puedes y ten una copia de seguridad. Consulta [Transacciones](/es/run/transactions).
:::

## Ejemplos, de lo simple a lo complejo

### 1. Una tabla (ejemplo)

En el ejemplo SQLite, pide *Muestra los cinco primeros pedidos.* Una lectura típica:

```sql
SELECT * FROM main.Orders ORDER BY Id LIMIT 5;
```

Actividad muestra **Consultar catálogo**, **Consultar columnas** de `main.Orders`, una **Llamada al modelo**, **Validar SQL**, **Ejecutar SQL** y **Filas devueltas** `5`.

### 2. Un conteo que tú ves pero el modelo no

Pregunta *¿Cuántos pedidos están pendientes?* sin compartir:

```sql
SELECT COUNT(*) AS total FROM main.Orders WHERE Status = 'Pending';
```

La cuadrícula muestra el número. El modelo solo sabe que el resultado tiene una fila, así que su respuesta te remite a la cuadrícula. Autoriza la tarea con la opción de compartir si quieres que el modelo diga el número.

### 3. Dos tablas y una combinación por la clave foránea real (ejemplo)

Pide *Muestra los cinco primeros pedidos y clientes en cuadrículas separadas y luego únelos usando la clave foránea real.* El agente consulta `main.Orders` y `main.Customers`. **Claves foráneas** muestra la clave declarada, `main.Orders.CustomerId -> main.Customers.Id`. Después ejecuta tres lecturas, cada una con su propia cuadrícula:

```sql
SELECT * FROM main.Orders ORDER BY Id LIMIT 5;
```

```sql
SELECT * FROM main.Customers ORDER BY Id LIMIT 5;
```

```sql
SELECT o.Id AS OrderId, o.OrderDate, c.Name AS Customer
FROM main.Orders AS o
JOIN main.Customers AS c ON c.Id = o.CustomerId
ORDER BY o.Id
LIMIT 5;
```

Usa las flechas junto a **Resultados** para pasar de una cuadrícula a otra.

### 4. Una corrección (SQL Server)

En la base de práctica de [Planes de ejecución](/es/performance/plans#a-practice-database), pide *Lista los cinco pedidos más recientes con el nombre del cliente.* Si el modelo primero adivina una columna que no existe, como `o.Date`, Actividad muestra **Corregir consulta** con `SQL Server 207. Unknown or ambiguous column or alias…` y después una lectura corregida:

```sql
SELECT TOP (5) o.OrderId, o.OrderDate, c.Name
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
ORDER BY o.OrderDate DESC, o.OrderId DESC;
```

### 5. Un análisis con valores compartidos (SQL Server)

Pregunta *¿Qué cinco clientes gastaron más en noviembre de 2026 y qué parte de los ingresos del mes representan?* Autoriza con **Enviar hasta 5 filas × 6 columnas por resultado para análisis** para que el modelo pueda leer los totales:

```sql
SELECT TOP (5) c.CustomerId, c.Name, SUM(o.Total) AS Spent
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
WHERE o.OrderDate >= '2026-11-01' AND o.OrderDate < '2026-12-01'
GROUP BY c.CustomerId, c.Name
ORDER BY Spent DESC;
```

```sql
SELECT SUM(Total) AS MonthRevenue
FROM dbo.Orders
WHERE OrderDate >= '2026-11-01' AND OrderDate < '2026-12-01';
```

## Solución de problemas

| Mensaje o problema | Qué hacer |
| --- | --- |
| **Espera a que termine la consulta.** | La conexión está ocupada. Una tarea necesita la conexión libre, y las demás consultas esperan mientras se ejecuta. |
| **Tarea detenida.** | Pulsaste **Detener**, cambió la base de datos o se cerró la sesión. |
| *Se alcanzó el límite de la tarea.* | La tarea gastó sus llamadas o sus lecturas. Haz una pregunta más acotada o sigue en un mensaje nuevo. |
| *Se agotó el tiempo de la tarea.* | La tarea duró 10 minutos. Divídela. |
| *El asistente no pudo terminar. Revisa el acceso, el modelo y la conexión.* | Algo falló después de algunas lecturas. Revisa **Actividad**. |
| Las lecturas fallan una y otra vez con `208` | Los objetos están en otro esquema o en otra base de datos, o no puedes verlos. |
| `229` | Tu cuenta no tiene `SELECT` sobre un objeto. |
| **No se ejecutó ninguna consulta. Revisa la actividad.** | Se rechazaron todas las lecturas. Revisa los pasos **Corregir consulta** y **Acción bloqueada**. |

## Siguientes pasos

- Lee exactamente qué recibe cada proveedor en [Privacidad](/es/ai/privacy).
- Escribe SQL con ayuda del esquema en el [Modo Preguntar](/es/ai/ask).
- Sigue el tutorial [Ejecutar una tarea del Agente](/es/tutorials/agent-task).
