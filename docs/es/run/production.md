---
title: La protección de Producción
description: Cómo comprueba SQL Studio los scripts en conexiones de Producción, las reglas exactas de lo que cuenta como solo lectura, el diálogo de confirmación, qué cubre la protección y por qué no es una barrera de seguridad.
---

# La protección de Producción

En una conexión etiquetada como **Producción**, SQL Studio lee cada script antes de ejecutarlo. Si puede demostrar que el script solo lee, lo ejecuta al momento. Si no, una confirmación indica el servidor y la base de datos, y solo **Ejecutar en Producción** lo ejecuta.

**Lo que aprenderás**

- Cuándo actúa la protección y cómo decide.
- Las reglas exactas de lo que cuenta como solo lectura.
- Qué scripts se ejecutan al momento y cuáles preguntan, con ejemplos.
- Qué cubre la protección, qué no y por qué no es una barrera de permisos.

::: info Requisito previo
Etiqueta antes la conexión como **Producción**. Consulta [Entornos](/es/connect/environments). Las conexiones sin etiqueta, de Desarrollo y de Pruebas, y el ejemplo local, nunca preguntan.
:::

## Cómo funciona la comprobación

Cuando pulsas **F5** o **Ctrl+Enter**, o eliges **Ejecutar**, en una conexión de Producción:

1. SQL Studio divide la selección o el script en lotes por las líneas `GO`.
2. Un proceso analizador aparte lee cada lote con el analizador de T-SQL de Microsoft, con los identificadores entre comillas activados. El analizador no tiene conexión a ninguna base de datos y no se envía nada al servidor.
3. Si todas las instrucciones de todos los lotes están en la lista de solo lectura de abajo, el script se ejecuta al momento.
4. Si no, incluido el caso en que un lote tiene un error de sintaxis o el analizador no puede iniciarse, SQL Studio muestra la confirmación.

La comprobación es estricta a propósito: solo dice "solo lectura" cuando puede demostrarlo. Ante la duda, pregunta.

Cuando el script usa `@variables` que nunca declara, primero va el [diálogo de parámetros](/es/run/parameters) y después la comprobación. La comprobación solo lee el texto SQL, así que un parámetro nunca hace que un script sea de solo lectura, y la ejecución confirmada recibe exactamente los valores que diste.

## Qué cuenta como solo lectura

Un script se ejecuta sin preguntar solo cuando **todas** sus instrucciones son de estos tipos:

| Instrucción | Ejemplos |
| --- | --- |
| `SELECT` sin `INTO`, incluidas expresiones de tabla comunes y `UNION` | `SELECT * FROM dbo.Orders;` · `WITH c AS (SELECT 1 AS n) SELECT n FROM c;` |
| `DECLARE` de variables o de variables de tabla | `DECLARE @n int = 5;` · `DECLARE @t TABLE (id int);` |
| Asignación a una variable | `SET @n = @n + 1;` · `SET @n += 1;` |
| `PRINT` | `PRINT @n;` |
| Una opción de sesión ON/OFF, salvo las cuatro de abajo | `SET NOCOUNT ON;` |
| `SET STATISTICS …` | `SET STATISTICS IO ON;` |
| `SET TRANSACTION ISOLATION LEVEL …` | `SET TRANSACTION ISOLATION LEVEL READ UNCOMMITTED;` |

Estas opciones ON/OFF siempre preguntan, porque inician transacciones o cambian escrituras posteriores: `IMPLICIT_TRANSACTIONS`, `ANSI_DEFAULTS`, `REMOTE_PROC_TRANSACTIONS` y `DISABLE_DEF_CNST_CHK`.

Incluso una instrucción permitida pregunta cuando contiene, en cualquier parte:

| Dentro de la instrucción | Por qué |
| --- | --- |
| `SELECT … INTO` | Crea y llena una tabla. |
| `OPENROWSET`, incluido `OPENROWSET(BULK …)` | Accede a un origen remoto o masivo. |
| `OPENQUERY` u `OPENDATASOURCE` | Accede a un origen remoto. |
| Un servidor vinculado, como en `linked.db.dbo.t` | Accede a otro servidor. |
| `NEXT VALUE FOR` | Avanza una secuencia, lo que es un cambio. |
| `EXEC` o `EXECUTE` | Ejecuta código que la comprobación no puede ver. |
| Un `SELECT` sobre el `OUTPUT` de un `INSERT`, `UPDATE`, `DELETE` o `MERGE` | El DML componible cambia datos. |

Un lote de más de 4 MiB, o uno que contiene un carácter NUL, también pregunta. Un script vacío, o con solo comentarios, se ejecuta al momento.

## Ejemplos

### Se ejecutan al momento

```sql
SELECT TOP (100) OrderId, Status, Total
FROM Sales.Orders
ORDER BY OrderId DESC;
```

```sql
WITH Recent AS (
    SELECT CustomerId, COUNT(*) AS Orders
    FROM Sales.Orders
    WHERE OrderDate >= DATEADD(day, -30, SYSDATETIME())
    GROUP BY CustomerId
)
SELECT c.Name, r.Orders
FROM Recent AS r
JOIN Sales.Customers AS c ON c.Id = r.CustomerId;
```

```sql
SET NOCOUNT ON;
DECLARE @n int = (SELECT COUNT(*) FROM Sales.Orders);
SET @n += 1;
PRINT @n;
```

```sql
DECLARE @t TABLE (id int);
SELECT id FROM @t;
SET STATISTICS IO ON;
```

```sql
SET TRANSACTION ISOLATION LEVEL READ UNCOMMITTED;
SELECT * FROM Sales.Orders WITH (NOLOCK);
```

### Preguntan antes

| Script | Motivo |
| --- | --- |
| `UPDATE Sales.Orders SET Status = N'Shipped' WHERE OrderId = 7;` | Escribe datos. |
| `DELETE FROM Sales.Orders;` · `TRUNCATE TABLE Sales.Orders;` · `MERGE …` | Escriben datos. |
| `SELECT 1; DROP TABLE dbo.t;` | Una instrucción del script no es una lectura. |
| `SELECT 1 AS n INTO #t;` | `SELECT … INTO` crea una tabla. |
| `INSERT INTO @t SELECT 1;` | Es una inserción, aunque sea en una variable de tabla. |
| `EXEC dbo.ReportSales;` | Un procedimiento podría hacer cualquier cosa. |
| `BEGIN TRAN;` | Inicia una transacción. |
| `SET IMPLICIT_TRANSACTIONS ON;` · `SET ANSI_DEFAULTS ON;` | Opciones que inician transacciones. |
| `SET CONTEXT_INFO 0x01;` | No es una opción ON/OFF de la lista. |
| `IF 1 = 1 SELECT 1;` | El control de flujo no está en la lista, aunque rodee un `SELECT`. |
| `DECLARE c CURSOR FOR SELECT 1;` | Un cursor no es una declaración de variable. |
| `USE master;` | Cambia la base de datos de la sesión. |
| `WAITFOR DELAY '00:00:01';` | No está en la lista. |
| `SELECT NEXT VALUE FOR dbo.OrderNumbers;` | Avanza una secuencia. |
| `SELECT * FROM OPENQUERY(linked, 'SELECT 1');` | Origen remoto. |
| `SELECT * FROM linked.db.dbo.t;` | Servidor vinculado. |
| `SELEC 1;` | Error de sintaxis: la comprobación no puede demostrar nada. |

::: tip Ejecuta solo las lecturas
En un script que mezcla lecturas y escrituras, selecciona solo las instrucciones `SELECT` y pulsa **F5**. La protección comprueba solo la selección, así que una lectura seleccionada se ejecuta al momento.
:::

## La confirmación

![El diálogo ¿Ejecutar en Producción? con el distintivo PRODUCCIÓN, el servidor y la base de datos, y los botones Cancelar y Ejecutar en Producción](/screenshots/es/production-confirm.png)

El diálogo **¿Ejecutar en Producción?** muestra:

- El distintivo **PRODUCCIÓN** con el servidor y la base de datos donde se ejecutaría el script.
- **SQL Studio no pudo confirmar que este script solo lee.**
- **Revisa el servidor y la base de datos antes de ejecutarlo.**
- **Cancelar** y, en rojo, **Ejecutar en Producción**.

| Tecla o botón | Efecto |
| --- | --- |
| **Ejecutar en Producción** | Ejecuta el script. |
| **Cancelar** o **Esc** | Cierra el diálogo. No se ejecuta nada. |
| **Intro** | No hace nada, así que una pulsación refleja nunca ejecuta el script. |

Al confirmar, SQL Studio ejecuta exactamente los lotes que comprobó, nunca el texto actual del editor, así que los cambios que hagas después de pulsar **F5** no se cuelan en la ejecución. Una ejecución confirmada se registra en el [historial de consultas](/es/run/history) como cualquier otra; una cancelada, no.

## UPDATE o DELETE sin WHERE {#update-or-delete-without-where}

Una segunda comprobación actúa antes de cada ejecución del editor en una conexión de SQL Server o Azure SQL, **sea cual sea su etiqueta de entorno**. También protege los datos en las conexiones de Desarrollo y de Pruebas.

Cuando pulsas **F5** o **Ctrl+Enter**, o eliges **Ejecutar**, el proceso del [análisis de T-SQL](/es/editor/analysis) lee exactamente los lotes que se van a ejecutar: la selección o todo el script. Ese proceso solo analiza y no tiene conexión a ninguna base de datos. Si un lote contiene un `UPDATE` o un `DELETE` sin `WHERE` (regla [SQL001](/es/editor/analysis#sql001-update-or-delete-without-where)), SQL Studio pregunta **¿Ejecutar sin WHERE?** antes de ejecutar nada:

![El diálogo ¿Ejecutar sin WHERE? con el nombre de la conexión y, debajo, cada instrucción con su línea, como Este DELETE no tiene WHERE y cambia todas las filas de [#Customers], con los botones Cancelar y Ejecutar de todos modos](/screenshots/es/no-where-confirm.png)

- Cada instrucción aparece con su línea: **Línea 3 · Este DELETE no tiene WHERE y cambia todas las filas de [#Customers].** Se listan hasta tres y después **+N más**.
- **Ejecutar de todos modos** continúa. **Cancelar** y **Esc** detienen la ejecución y no se ejecuta nada. **Intro** no hace nada.

Cuando el análisis no puede leer el script, no puede demostrar que no haya una instrucción así, de modo que pregunta **¿Ejecutar sin comprobar?** con el motivo: un lote con un error de sintaxis, o un proceso de análisis que no se inició o no respondió.

Lo que cuenta como filtrado sigue la regla: una cláusula `WHERE`, `WHERE CURRENT OF`, `TOP (n)`, una variable de tabla, una expresión de tabla común o una combinación interna en `FROM`. Consulta los ejemplos de [SQL001](/es/editor/analysis#sql001-update-or-delete-without-where). Un `UPDATE` o `DELETE` dentro del cuerpo de `CREATE PROCEDURE`, `CREATE FUNCTION` o `CREATE TRIGGER` no pregunta, porque crear el módulo no cambia ninguna fila; el editor lo sigue marcando. Desactivar SQL001 en el panel **Problemas** oculta sus marcas, pero nunca desactiva esta comprobación.

### Un solo flujo con la protección de Producción {#one-flow-with-the-production-guard}

Las dos comprobaciones miran los mismos lotes, en este orden:

1. SQL Studio divide la selección o el script en lotes por las líneas `GO`.
2. La comprobación de `WHERE` los lee. Si no encuentra nada, o si eliges **Ejecutar de todos modos**, los mismos lotes continúan.
3. En una conexión de **Producción**, la protección clasifica esos lotes y pregunta **¿Ejecutar en Producción?** salvo que solo lean. Un `UPDATE` o un `DELETE` nunca solo lee, así que en Producción un script así hace las dos preguntas: primero sobre el `WHERE` que falta y después sobre Producción.
4. La ejecución usa exactamente los lotes que vieron las dos comprobaciones, nunca el texto que tenga el editor cuando respondes.

Cada comprobación se aplica siempre que la ejecución fuera a empezar, también cuando interrumpe una consulta de columnas del autocompletado y empieza justo después. El ejemplo SQLite no tiene ninguna de las dos comprobaciones: sus scripts usan sintaxis SQLite y sus datos en memoria se vuelven a crear en cada conexión.

## Qué cubre la protección

| Cubierto | No cubierto, y por qué |
| --- | --- |
| **F5**, **Ctrl+Enter**, **Ejecutar** y **Consulta → Ejecutar** | **Mostrar plan estimado** (Ctrl+L): el servidor compila el script sin ejecutarlo. |
| Ejecuciones con **Incluir plan real** o **Estadísticas de E/S y tiempo** activados | Las vistas previas y los informes del Explorador de objetos: SQL Studio genera consultas fijas de solo lectura. |
| Una ejecución que empieza mientras hay una consulta de columnas del autocompletado | **Confirmar transacción** y **Revertir transacción** del distintivo de transacción: son decisiones explícitas en su propio diálogo. |
| **Actualizar** después de editar filas en la cuadrícula: vuelve a ejecutar la consulta con las dos comprobaciones | |
| **Aplicar** de los [cambios de la cuadrícula](/es/run/edit-data): siempre pregunta **¿Aplicar cambios en Producción?**, porque los cambios de la cuadrícula siempre escriben | |
| | Abrir una entrada del historial de consultas o un script generado: insertar texto nunca lo ejecuta. |
| | El chat de IA: tiene su propia revisión antes de ejecutar cualquier SQL. Consulta [Asistente de IA](/es/ai/). |

## Una protección, no una barrera de seguridad

::: danger Peligro
La protección de Producción te protege de tus propios errores. No es una barrera de permisos y no convierte una conexión en solo lectura.
:::

- No cambia lo que permite el servidor. Si tu inicio de sesión puede escribir, un script confirmado escribe, y otras herramientas pueden escribir sin preguntar.
- Una lectura puede seguir siendo costosa: un recorrido grande o una consulta con sugerencias de bloqueo puede cargar el servidor o bloquear otras sesiones.
- Una lectura puede seguir devolviendo datos sensibles.
- Las etiquetas viven en tu perfil local. Otro equipo, o un perfil sin la etiqueta, no pregunta.

Para una protección real, conéctate con un inicio de sesión que solo tenga los permisos que necesitas, por ejemplo un usuario de solo lectura para tareas de investigación, y mantén la etiqueta **Producción** como segunda línea de defensa.

## Solución de problemas

| Pregunta | Respuesta |
| --- | --- |
| ¿Por qué preguntó un `SELECT` sencillo? | Busca otra instrucción en el script, un error de sintaxis, `SELECT … INTO`, `EXEC`, un servidor vinculado u `OPENQUERY`. La sintaxis de otro dialecto, como `LIMIT`, es un error de sintaxis en T-SQL. |
| ¿Por qué preguntó `IF EXISTS (…) SELECT …`? | El control de flujo no está en la lista de solo lectura. Ejecuta el `SELECT` por separado. |
| ¿Puedo desactivar la protección en una conexión? | Cambia su etiqueta con **clic derecho → Entorno**. La protección solo se aplica a **Producción**. |
| ¿El plan estimado pregunta? | No. Compila el script sin ejecutarlo. Consulta [Planes de ejecución](/es/performance/plans). |

## Siguientes pasos

- [Entornos](/es/connect/environments)
- [Transacciones](/es/run/transactions)
- Tutorial: [Trabajar con seguridad en Producción](/es/tutorials/production)
