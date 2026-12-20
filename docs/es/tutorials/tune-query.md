---
title: Optimizar una consulta lenta
description: Tutorial avanzado. Crea una consulta lenta a propósito, con una conversión implícita y sin índice, lee sus planes estimado y real, mide la E/S, crea el índice que sugiere SQL Server, corrige una estimación errónea y pide al asistente que explique el plan.
---

# Optimizar una consulta lenta

<Badge type="danger" text="Avanzado" /> · 40 minutos

Cargas 200 000 filas en una tabla sin ningún índice útil, escribes una consulta que esconde una conversión implícita y luego la optimizas como lo harías en un servidor real: lees el plan estimado, activas el plan real y las estadísticas de E/S, detectas las advertencias, llevas a una pestaña nueva el índice faltante que sugiere SQL Server, lo revisas, lo creas y vuelves a medir. Al final le pides al asistente de IA que explique un plan y compruebas exactamente qué recibe.

| | |
| --- | --- |
| **Necesitas** | La conexión a LocalDB y la base de datos `SqlStudioPractice` de [Conectarse a LocalDB](/es/tutorials/localdb). Para el último paso, un proveedor de IA configurado como en [Ejecutar una tarea del Agente](/es/tutorials/agent-task). |
| **Tendrás** | Una consulta que pasó de recorrer unas 1240 páginas a una búsqueda en índice de unas pocas, y un método que puedes repetir con cualquier consulta. |
| **Motor** | SQL Server. El ejemplo SQLite no tiene planes de ejecución. |

::: info Tus números serán un poco distintos
Los recuentos de filas de este tutorial son exactos, porque los datos se generan de forma determinista. Los costos, las estimaciones y el número de páginas dependen de la versión de SQL Server y de sus estadísticas. Las cifras de aquí vienen de LocalDB de SQL Server 2025 y sirven como órdenes de magnitud.
:::

## Contexto: tres herramientas en SQL Studio

| Herramienta | Cómo | Qué se ejecuta | Dónde aparece |
| --- | --- | --- | --- |
| Plan estimado | **Consulta → Mostrar plan estimado** o **Ctrl+L** | Nada. SQL Server compila cada lote con `SET SHOWPLAN_XML` y devuelve el plan sin ejecutarlo. | Pestaña **Plan** |
| Plan real | **Consulta → Incluir plan real** o **Ctrl+M** y luego **F5** | El script, con normalidad, entre `SET STATISTICS XML ON` / `OFF` | Pestaña **Plan**, con los recuentos reales de filas |
| Estadísticas de E/S y tiempo | **Consulta → Estadísticas de E/S y tiempo** y luego **F5** | El script, entre `SET STATISTICS IO, TIME ON` / `OFF` | **Mensajes** |

**Incluir plan real** y **Estadísticas de E/S y tiempo** pertenecen a la pestaña: sus elementos de menú muestran una marca de verificación mientras están activos, y la barra de estado confirma cada cambio, por ejemplo **Plan real activado: las ejecuciones de esta pestaña devuelven su plan**.

## Paso 1: Crea la tabla de prueba

Elige `SqlStudioPractice` en el selector de base de datos, abre una pestaña nueva y ejecuta este script. Crea `dbo.TuneOrders` con una clave primaria agrupada y nada más, e inserta 200 000 filas. `CustomerCode` se guarda como `varchar`, y ahí está el origen del primer problema.

```sql
CREATE TABLE dbo.TuneOrders (
    OrderId      int IDENTITY(1,1) NOT NULL CONSTRAINT PK_TuneOrders PRIMARY KEY,
    CustomerCode varchar(20)   NOT NULL,
    CustomerId   int           NOT NULL,
    Status       varchar(20)   NOT NULL,
    OrderDate    date          NOT NULL,
    Total        decimal(10,2) NOT NULL
);
GO

WITH numbers AS (
    SELECT TOP (200000) ROW_NUMBER() OVER (ORDER BY (SELECT NULL)) AS i
    FROM sys.all_objects AS a
    CROSS JOIN sys.all_objects AS b
)
INSERT INTO dbo.TuneOrders (CustomerCode, CustomerId, Status, OrderDate, Total)
SELECT 'C' + RIGHT('0000' + CAST(i % 5000 AS varchar(10)), 5),
       i % 5000,
       CASE WHEN i % 100 = 0 THEN 'Pending' ELSE 'Delivered' END,
       DATEADD(day, -CAST(i % 730 AS int), CAST('20261218' AS date)),
       CAST((i % 997) * 1.25 AS decimal(10,2))
FROM numbers;
```

**Deberías ver** **Consulta completada · 200000 filas afectadas**. Cada uno de los 5000 códigos de cliente (`C00000` a `C04999`) tiene 40 pedidos, y exactamente 2000 pedidos (el 1 %) están en `Pending`.

::: tip Por qué tarda menos de un minuto
El cruce de `sys.all_objects` consigo misma solo produce números de fila; el script la lee y no escribe nada en objetos del sistema. Cada comando del editor tiene un tiempo de espera de 60 segundos, y esta inserción tarda alrededor de un segundo en LocalDB.
:::

## Paso 2: Escribe la consulta lenta

```sql
SELECT OrderId, OrderDate, Total
FROM dbo.TuneOrders
WHERE CustomerCode = N'C00042'
ORDER BY OrderDate;
```

El prefijo `N` convierte `N'C00042'` en un literal `nvarchar`. La columna es `varchar`, así que SQL Server tiene que convertir un lado para compararlos, y la precedencia de tipos de datos hace que convierta la **columna**. Es fácil que se escape en una revisión de código, y es exactamente lo que produce un ORM o un parámetro declarado como `nvarchar`.

## Paso 3: Lee el plan estimado

Pulsa **Ctrl+L**. **Deberías ver** **Plan estimado listo · no se ejecutó nada** en la barra de estado y la pestaña **Plan** abierta junto a **Mensajes**.

![La pestaña Plan con un plan estimado en filas de operadores con sangría, una de ellas resaltada con la advertencia Conversión implícita](/screenshots/es/plan-estimated.png)

La vista es un árbol de filas con sangría:

| Fila | Contenido |
| --- | --- |
| Instrucción | `SELECT · SELECT OrderId, OrderDate, Total FROM dbo.TuneOrders WHERE …`, sus filas estimadas y su costo estimado de subárbol |
| `Sort` | Ordena las filas por `OrderDate` |
| `Clustered Index Scan` | Lee `[dbo].[TuneOrders].[PK_TuneOrders]` de principio a fin, resaltado, con **!** y **Conversión implícita** en **Advertencias** |

Las columnas son **Operador**, **Objeto o índice**, **Filas est.** (para todas las ejecuciones), **Costo** (la parte propia del operador en el costo estimado de la instrucción), **Subárbol** (costo estimado del subárbol) y **Advertencias**. Pasa el ratón sobre una fila resaltada: la barra de estado nombra sus advertencias aunque el panel sea demasiado estrecho para mostrarlas.

SQL Studio marca una fila con **Conversión implícita** cuando uno de sus predicados contiene `CONVERT_IMPLICIT`. Aquí, cada uno de los 200 000 valores de `CustomerCode` se convierte a `nvarchar` antes de la comparación.

::: info No se ejecutó nada
En modo de plan, SQL Server compila cada instrucción y devuelve su plan sin ejecutarla. Por eso un plan estimado no necesita la confirmación de Producción y no se registra en el historial de consultas. SQL Studio analiza antes cada lote y rechaza un script que desactivaría por su cuenta el modo de plan, como uno que contenga `SET SHOWPLAN_XML OFF`.
:::

## Paso 4: Quita la conversión

Escribe el literal con el tipo de la columna:

```sql
SELECT OrderId, OrderDate, Total
FROM dbo.TuneOrders
WHERE CustomerCode = 'C00042'
ORDER BY OrderDate;
```

Vuelve a pulsar **Ctrl+L**. **Deberías ver** los mismos dos operadores, sin la advertencia **Conversión implícita**, y una nota nueva resaltada debajo de la instrucción:

```text
Índice faltante · impacto 98.7539%: CREATE NONCLUSTERED INDEX [IX_TuneOrders_CustomerCode] ON [SqlStudioPractice].[dbo].[TuneOrders] ([CustomerCode]);
```

con un botón **Insertar en pestaña** al final de la fila. El impacto exacto varía un poco de una ejecución a otra. Ahora que el predicado puede usar un índice, el optimizador puede calcular cuánto ayudaría un índice sobre `CustomerCode`: estima que la consulta costaría alrededor de un 99 % menos.

## Paso 5: Mide el plan real y la E/S

1. Pulsa **Ctrl+M**. La barra de estado dice **Plan real activado: las ejecuciones de esta pestaña devuelven su plan**, y **Consulta → Incluir plan real** muestra una marca de verificación.
2. Elige **Consulta → Estadísticas de E/S y tiempo**. La barra de estado dice **Estadísticas de E/S y tiempo activadas: aparecen en Mensajes**.
3. Pulsa **F5**.

**Deberías ver** 40 filas en **Resultados**. Abre la pestaña **Plan**: ahora tiene una columna **Filas reales**. El recorrido devolvió `40` filas reales frente a una estimación cercana a 40.

![El plan real con Filas est. y Filas reales una al lado de la otra](/screenshots/es/plan-actual.png)

Abre **Mensajes**. Entre los tiempos de análisis y compilación, busca el informe de E/S:

```text
Table 'TuneOrders'. Scan count 1, logical reads 1243, physical reads 0, …
 SQL Server Execution Times:
   CPU time = 15 ms,  elapsed time = 8 ms.
```

`logical reads 1243` significa que SQL Server leyó unas 1243 páginas de 8 KB desde la memoria para devolver 40 filas: la tabla entera.

::: info Una ejecución con plan real es una ejecución normal
Con **Incluir plan real** activado, **F5** ejecuta el script de verdad. Espera la confirmación de Producción cuando corresponde, se registra en el historial de consultas y lee `@@TRANCOUNT` al terminar. Los planes salen de los conjuntos de resultados y pasan a la pestaña **Plan**.
:::

## Paso 6: Inserta el índice sugerido y revísalo

En la pestaña **Plan**, haz clic en **Insertar en pestaña** en la fila del índice faltante. Se abre una pestaña con un nombre como **Indice7.sql** que contiene:

```sql
-- Índice sugerido por SQL Server. Impacto estimado: 98.7539%
CREATE NONCLUSTERED INDEX [IX_TuneOrders_CustomerCode]
ON [SqlStudioPractice].[dbo].[TuneOrders] ([CustomerCode]);
```

SQL Studio nunca ejecuta una sugerencia: solo la abre como texto, con cada nombre entre corchetes para que ningún nombre pueda cerrar la instrucción antes de tiempo. Revísala como cualquier cambio que no hayas escrito tú:

- **¿La clave es la correcta?** `CustomerCode` es la columna de la cláusula `WHERE`. Sí.
- **¿Cubre la consulta?** La consulta también devuelve `OrderDate` y `Total`. Si no están en el índice, SQL Server tiene que buscar cada fila en el índice agrupado. Con solo 40 filas sale barato, pero añadirlas como columnas incluidas hace que el índice cubra la consulta por completo.
- **¿Qué cuesta?** Cada inserción y cada actualización de esas columnas mantiene ahora un índice más. En una tabla de práctica, no pasa nada.

Edita la instrucción para incluir las dos columnas:

```sql
CREATE NONCLUSTERED INDEX [IX_TuneOrders_CustomerCode]
ON [SqlStudioPractice].[dbo].[TuneOrders] ([CustomerCode])
INCLUDE ([OrderDate], [Total]);
```

Pulsa **F5** para crearlo. **Deberías ver** **Consulta completada · 0 filas afectadas**.

::: warning Trata las sugerencias como pistas
Las sugerencias de índices faltantes salen de la visión del optimizador sobre una sola consulta. Ignoran otras consultas, los índices existentes con una clave parecida y el costo de mantener el índice. Compáralas con toda la carga de trabajo antes de crearlas en un servidor compartido.
:::

## Paso 7: Vuelve a medir

Vuelve a la pestaña de la consulta (el plan real y las estadísticas siguen activados) y ejecuta otra vez la consulta del paso 4.

**Deberías ver**:

- en **Plan**, un `Index Seek` sobre `[dbo].[TuneOrders].[IX_TuneOrders_CustomerCode]` debajo del `Sort`, sin la nota de índice faltante;
- en **Mensajes**, `Table 'TuneOrders'. Scan count 1, logical reads 3` o un número igual de pequeño.

De unas 1240 páginas a 3. Ahora ejecuta una vez más la consulta original con `N'C00042'`:

**Deberías ver** un `Index Scan` del índice nuevo, todavía marcado con **Conversión implícita**, una nota de instrucción como `Seek Plan: CONVERT_IMPLICIT(nvarchar(20),[SqlStudioPractice].[dbo].[TuneOrders].[CustomerCode],0)=[@1]` y unas 795 lecturas lógicas. El índice existe, pero la conversión impide la búsqueda. Corregir el tipo de datos importaba tanto como el índice.

## Paso 8: Detecta una estimación errónea

Las estadísticas guían las estimaciones del optimizador. Una variable local le oculta su valor al optimizador en el momento de compilar. Ejecuta esto con el plan real todavía activado:

```sql
DECLARE @status varchar(20) = 'Pending';

SELECT OrderId, OrderDate, Total
FROM dbo.TuneOrders
WHERE Status = @status;
```

**Deberías ver** 1000 filas en **Resultados** con **(límite)** en la barra de estado: la consulta devolvió 2000 filas y la cuadrícula conserva las primeras 1000 de cada conjunto de resultados. En **Plan**, la fila `Clustered Index Scan` aparece resaltada con:

```text
Estimación errónea (est. 100000, real 2000)
```

SQL Studio marca una estimación que se aleja del recuento real de filas en un factor de 10 o más. Una fila de nota bajo la instrucción muestra además `Parámetros: @status en ejecución 'Pending'`: en un plan real, SQL Server informa del valor de la variable en tiempo de ejecución. Sin el valor, SQL Server supuso que cada uno de los dos estados distintos cubre la mitad de la tabla. En una consulta más grande, una estimación 50 veces demasiado alta puede elegir el tipo de combinación equivocado o reservar muchísima más memoria de la necesaria.

Una forma de arreglarlo es dejar que SQL Server vea el valor al compilar:

```sql
DECLARE @status varchar(20) = 'Pending';

SELECT OrderId, OrderDate, Total
FROM dbo.TuneOrders
WHERE Status = @status
OPTION (RECOMPILE);
```

**Deberías ver** una estimación cercana a 2000 y ninguna advertencia de estimación errónea. Con una estimación realista, puede que SQL Server sugiera además un índice sobre `Status`.

## Paso 9: Guarda o copia el plan

Haz clic en una fila de un plan para seleccionarlo y luego:

| Botón | Resultado |
| --- | --- |
| **Copiar XML** o **Ctrl+C** | El XML de showplan del plan seleccionado, en el portapapeles |
| **Guardar .sqlplan** | Un diálogo para guardar `PlanDeEjecucion.sqlplan`, que SQL Server Management Studio abre de forma gráfica |

## Paso 10: Explica el plan con el asistente

Este paso necesita un proveedor de IA. Consulta [Configurar el asistente](/es/ai/) o los primeros pasos de [Ejecutar una tarea del Agente](/es/tutorials/agent-task).

1. Con el plan de la estimación errónea del paso 8 en la pestaña **Plan**, haz clic en **Explicar**.
2. Se abre el panel del chat de IA con **Explica este plan de ejecución y sugiere mejoras** en el cuadro de mensaje y una línea de adjunto, **Plan de ejecución · *pestaña* · N KiB**. Debajo dice: **Conteos reales y parámetros: solo si compartes resultados.**

![El chat de IA con el plan adjunto y la pregunta de Explicar lista para enviar](/screenshots/es/plan-explain.png)

3. Todavía no se ha enviado nada. Edita la pregunta si quieres, o haz clic en la línea del adjunto para quitar el plan.
4. Haz clic en **Enviar**. Con una base de datos conectada, se abre la autorización de la tarea **¿Autorizar esta tarea?** Selecciona **Preguntar · consultar esquema** y haz clic en **Usar esquema**.

**Deberías ver** la respuesta en el chat. Cualquier SQL que sugiera es un bloque de código con **Ejecutar**, que pasa por su propia revisión antes de que se ejecute nada.

::: details Qué recibe el proveedor con el plan
SQL Studio envía un **resumen en texto** del plan, nunca el XML. El resumen tiene un máximo de 16 KiB y se marca cuando se recorta. Contiene:

- el texto de la instrucción,
- los operadores con los nombres de sus objetos e índices,
- las filas y los costos estimados,
- advertencias como conversiones implícitas y volcados,
- las sugerencias de índices faltantes.

Los recuentos reales de filas y los valores de los parámetros, tanto los de compilación como los de ejecución, se quedan fuera. Solo se añaden si eliges **Agente · permitir consultas de solo lectura** y marcas **Enviar 5 filas × 6 columnas por resultado, conteos y parámetros del plan** en la autorización. El proveedor también recibe tu pregunta, la conversación reciente y el dialecto SQL. Consulta [Controlar el acceso a tus datos](/es/ai/privacy).
:::

## Limpieza

Desactiva **Incluir plan real** (**Ctrl+M**) y **Estadísticas de E/S y tiempo** en la pestaña, y elimina la tabla:

```sql
DROP TABLE IF EXISTS dbo.TuneOrders;
```

Al eliminar la tabla también se elimina su índice.

## Errores comunes

| Síntoma | Causa y solución |
| --- | --- |
| La pestaña **Plan** dice que los planes de ejecución requieren SQL Server | La pestaña pertenece al ejemplo SQLite. Usa una conexión a SQL Server. |
| **Plan estimado rechazado · línea N** | El script cambia `SHOWPLAN_XML`, `SHOWPLAN_ALL`, `SHOWPLAN_TEXT`, `STATISTICS XML`, `STATISTICS PROFILE`, `NOEXEC`, `PARSEONLY` o `FMTONLY`. Quita esa instrucción: SQL Studio activa el modo de plan por sí mismo. |
| El plan estimado de una instrucción posterior falla con `Invalid object name` | El script crea la tabla en una instrucción anterior. En modo de plan no se ejecuta nada, así que la tabla aún no existe. Créala primero y luego pide el plan. |
| No aparece la columna **Filas reales** | **Incluir plan real** está desactivado en esta pestaña. Pulsa **Ctrl+M** y vuelve a ejecutar. |
| No hay líneas de E/S en **Mensajes** | **Consulta → Estadísticas de E/S y tiempo** está desactivado en esta pestaña. |
| No aparece la nota de índice faltante | SQL Server solo sugiere índices en los planes que optimiza por completo. Las consultas muy simples pueden recibir un plan trivial sin sugerencias. |
| **plan demasiado grande para mostrarlo** | Un solo plan supera los 8 MiB, o los planes de una ejecución suman más de 32 MiB. Pide el plan de una parte más pequeña del script. |

## Siguientes pasos

- [Planes de ejecución](/es/performance/plans) documenta cada columna, advertencia y límite de la pestaña **Plan**.
- [Estadísticas de E/S y tiempo](/es/performance/statistics) explica la salida de **Mensajes**.
- [Explicar un plan](/es/performance/explain) cubre en detalle el flujo con el asistente.
