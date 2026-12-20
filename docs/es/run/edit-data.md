---
title: Editar datos en la cuadrícula
description: Edita, añade y elimina filas de un resultado de SQL Server en la cuadrícula, revisa las instrucciones parametrizadas y aplícalas en una sola transacción con comprobaciones de concurrencia optimista, la confirmación de Producción y el historial de consultas.
---

# Editar datos en la cuadrícula

Cuando un resultado viene de una sola tabla con clave, puedes cambiar sus filas en la cuadrícula: editar celdas, poner `NULL`, añadir filas y eliminar filas. Nada llega al servidor hasta que eliges **Aplicar**. Entonces todos los cambios se ejecutan en una sola transacción, como instrucciones parametrizadas que deben cambiar exactamente una fila cada una.

**Lo que aprenderás**

- Qué resultados puedes editar y qué columnas quedan de solo lectura.
- Cómo editar, añadir, eliminar y revertir filas.
- Cómo revisar las instrucciones antes de que se ejecuten.
- Qué comprueba **Aplicar** y qué pasa cuando una fila cambió entretanto.
- Cómo funciona la edición con las conexiones de Producción, las transacciones abiertas y el historial de consultas.

## Qué resultados puedes editar {#which-results-you-can-edit}

SQL Studio ofrece editar un conjunto de resultados solo cuando se cumple todo esto:

- La conexión es de SQL Server o de Azure SQL. El ejemplo SQLite no se puede editar.
- Todas las columnas del conjunto vienen de **una** tabla base. Las combinaciones (joins), las uniones y los resultados que combinan tablas son de solo lectura. Pueden aparecer expresiones y agregados, pero sus columnas son de solo lectura.
- La tabla tiene una **clave primaria** o una **clave única sobre columnas NOT NULL**, y todas las columnas de la clave están en el resultado.
- La tabla está en la base de datos actual de la sesión, o es una tabla temporal de la sesión (`#work`). Las tablas de otras bases de datos y las tablas temporales globales (`##work`) son de solo lectura.
- El lote que lo produjo no empieza por `CREATE` ni por `ALTER`.

SQL Studio lo sabe por los metadatos de las columnas que SQL Server envía con las filas, y lo confirma con una lectura de las vistas de catálogo de la tabla, con SQL fijo y los nombres como parámetros. Las dos cosas ocurren como parte de tu ejecución; nada se ejecuta por su cuenta.

Por ejemplo, `SELECT Id, Name, City FROM #Customers ORDER BY Id;` se puede editar cuando `Id` es la clave; `SELECT Name, City FROM #Customers;` no, porque falta la clave, y `SELECT c.Name, o.Total FROM … JOIN …` tampoco.

Cuando un resultado se puede editar, la barra que hay sobre la cuadrícula muestra **Editar filas** a la derecha.

### Columnas de solo lectura {#read-only-columns}

Incluso en un resultado editable, estas celdas no se pueden editar. Selecciona una y pulsa **F2** para ver el motivo en la barra de estado.

| Celda | Por qué |
| --- | --- |
| Una columna de la clave en una fila cargada | La clave identifica la fila. Una fila nueva sí puede darle valor. |
| Las columnas de identidad, calculadas, `rowversion` y generadas (temporales) | Las llena SQL Server. |
| Una expresión, como `Total * 2 AS Twice` | No es una columna de la tabla. |
| `xml`, `text`, `ntext`, `image`, `sql_variant`, `hierarchyid`, `geography`, `geometry` y otros tipos CLR | SQL Studio no puede comparar ni enviar estos valores de forma segura. |
| Un valor que se acortó al cargarse (más de 8192 caracteres o 4096 bytes) | La cuadrícula no tiene el valor guardado. |
| Una celda de una fila marcada para eliminarse | Revierte antes la fila. |

## Editar paso a paso {#edit-step-by-step}

1. Ejecuta una consulta que devuelva filas de una sola tabla con clave, como:

   ```sql
   SELECT Id, Name, City
   FROM #Customers
   ORDER BY Id;
   ```

2. Haz clic en **Editar filas** sobre la cuadrícula, selecciona una celda y pulsa **F2**, o haz doble clic en una celda. La barra de edición sustituye a la barra del filtro.

   ![La cuadrícula durante la edición: un City y un Name cambiados en ámbar, una fila tachada en rojo para eliminarla, una fila nueva en verde al final y el editor de celda abierto en una cuarta celda](/screenshots/es/grid-edit.png)

3. Cambia las celdas:

   | Para | Haz esto |
   | --- | --- |
   | Editar la celda seleccionada | **F2**, **Intro**, doble clic, o simplemente empieza a escribir |
   | Guardar el valor | **Intro**, **Tab** (columna siguiente), **Arriba** o **Abajo**, o un clic en otro sitio |
   | Dejar la celda como estaba | **Esc** |
   | Poner `NULL` | **NULL** en la barra de edición, en una columna que lo admita |
   | Añadir una fila | **+ Fila** o **Insert** (también **Ctrl+Insert**). La fila aparece al final, marcada con **+**. Las columnas que no rellenes conservan su valor predeterminado y muestran `DEFAULT`. |
   | Marcar una fila para eliminarla, o quitar la marca | Selecciona una celda de la fila y pulsa **Supr**, o haz clic en el icono de la papelera. Una fila nueva, en cambio, se quita. |
   | Revertir | **Celda**, **Fila** o **Todo** (con el icono de deshacer) |

   Las celdas cambiadas se ven en ámbar, las filas nuevas en verde, y las filas marcadas para eliminarse en rojo y tachadas. Las filas cargadas nunca cambian: la cuadrícula dibuja tus valores pendientes encima de ellas.

4. Los valores se comprueban contra el tipo de la columna al guardarlos, y mientras editas la barra de estado muestra la columna, su tipo y si admite `NULL`:

   | Tipo | Escribe |
   | --- | --- |
   | `int`, `bigint`, `smallint`, `tinyint` | Un número entero dentro del rango del tipo |
   | `decimal`, `numeric`, `money` | Un número que no tenga más dígitos de los que admite la columna |
   | `float`, `real` | Un número como `1.5` o `2E-3` |
   | `bit` | `true`, `false`, `1` o `0` |
   | `date` | `2026-12-20` |
   | `datetime`, `datetime2`, `smalldatetime` | `2026-12-20 10:30` o `2026-12-20 10:30:15.25` |
   | `time` | `10:30:15` |
   | `datetimeoffset` | `2026-12-20 10:30:00 +01:00` |
   | `uniqueidentifier` | `3f2504e0-4f89-11d3-9a0c-0305e82c3301` |
   | `binary`, `varbinary` | `0x0A0B` |
   | `char`, `varchar`, `nchar`, `nvarchar` | Texto hasta la longitud de la columna, espacios incluidos |

   Un valor no válido mantiene abierto el editor de la celda, y la barra de estado explica qué cabe.

5. Haz clic en **Cambios** para revisar las instrucciones que ejecutará **Aplicar**.

   ![La vista Cambios: un DELETE, dos UPDATE y un INSERT, cada uno con su fila y una línea de comentario con los valores de sus parámetros](/screenshots/es/grid-pending-changes.png)

6. Haz clic en **Aplicar** o pulsa **Ctrl+Shift+Enter**. La barra de estado informa, por ejemplo, **4 cambios aplicados en una transacción.**

7. La cuadrícula sigue mostrando las filas como se cargaron, con los valores aplicados encima, y la barra de edición ofrece **Actualizar**. **Actualizar** vuelve a ejecutar la consulta que cargó la cuadrícula, con las mismas comprobaciones que cualquier ejecución. SQL Studio nunca la vuelve a ejecutar por su cuenta. Una consulta con [parámetros](/es/run/parameters) vuelve a pedir sus valores.

8. Haz clic en **Listo** para dejar de editar. Mientras haya cambios esperando a aplicarse, **Listo** te pide que antes los apliques o los reviertas.

## Las instrucciones que ejecuta Aplicar {#the-statements-apply-runs}

**Aplicar** envía los cambios al controlador como valores, nunca como SQL. El controlador vuelve a leer los metadatos de la tabla, comprueba cada cambio contra ellos y construye una instrucción por cambio:

```sql
DELETE FROM [#Customers] WHERE [Id] = @k1 AND [Name] = @o1 AND [City] = @o2;
UPDATE [#Customers] SET [City] = @v1 WHERE [Id] = @k1 AND [City] = @o1;
INSERT INTO [#Customers] ([Id], [Name], [City]) VALUES (@v1, @v2, @v3);
```

- Cada valor es un parámetro con el tipo de su columna: `nvarchar(60)`, `decimal(10, 2)`, `datetime2(7)`, etc. Los valores nunca se escriben en el texto SQL.
- Los nombres van entre corchetes con `]` duplicado, así que una columna llamada `a]b` se escribe `[a]]b]`.
- El orden es: primero las eliminaciones, después las actualizaciones y por último las inserciones.
- Un `UPDATE` cambia solo las columnas editadas y encuentra la fila por su clave y por los **valores originales de las columnas que cambia**, escritos como `IS NULL` cuando el original era `NULL`.
- Un `DELETE` encuentra la fila por su clave y por los valores originales de todas las columnas cuyo valor exacto tiene la cuadrícula.
- Cada instrucción debe afectar a **exactamente una fila**. SQL Studio lee el recuento con `@@ROWCOUNT` en el mismo comando de la instrucción, así que `SET NOCOUNT ON` no lo oculta.

### Cuando una fila cambió entretanto {#when-a-row-changed-meanwhile}

Si alguien cambió o eliminó una fila después de que se cargara, su instrucción no encuentra ninguna fila. SQL Studio entonces **revierte todos los cambios** que estaba aplicando, de modo que no se conserva ninguno, y te dice qué fila fue:

**La fila 3 cambió o se eliminó desde que se cargó, así que su UPDATE no encontró ninguna fila. No se aplicó nada.**

![La cuadrícula después de un conflicto: la fila 3 tiene un tono rojo, la barra de edición repite el mensaje y la barra de estado está en rojo](/screenshots/es/grid-edit-conflict.png)

Tus cambios pendientes se quedan como estaban. Revierte la fila, o no apliques nada: revierte todo con **Todo** y usa **Actualizar** para cargar los valores actuales. Una instrucción que encuentra más de una fila, una infracción de una restricción o un valor que la columna no admite también lo revierten todo y nombran la fila.

## Modelo de seguridad {#safety-model}

| Protección | Cómo se aplica a las ediciones de la cuadrícula |
| --- | --- |
| Acción explícita | Solo **Aplicar** o **Ctrl+Shift+Enter** escriben. Escribir en la cuadrícula no cambia nada en el servidor. |
| Una sola transacción | Todos los cambios se confirman juntos, o no se confirma ninguno. |
| Exactamente una fila | Cualquier instrucción que cambie cero filas o varias lo revierte todo. |
| Comprobaciones optimistas | Los valores originales en cada `WHERE`, con un tratamiento seguro de `NULL`. |
| Parámetros | Cada valor es un parámetro con tipo; los nombres van entre corchetes. |
| Metadatos recientes | El controlador vuelve a leer las columnas y la clave de la tabla antes de ejecutar nada, y rechaza una columna que ya no existe, que pasó a ser de solo lectura o que ya no es la clave que era. |
| Producción | En una conexión etiquetada como **Producción**, **Aplicar** siempre pregunta **¿Aplicar cambios en Producción?**, porque los cambios de la cuadrícula siempre escriben. Solo **Aplicar en Producción** los ejecuta; **Esc** e **Intro** nunca lo hacen. Consulta [Protección de Producción](/es/run/production). |
| Una operación por conexión | **Aplicar** no empieza mientras la conexión ejecuta otra cosa: indica **Espera a que termine la consulta en curso.** Mientras aplica, **Ejecutar**, las vistas previas y las consultas de columnas del autocompletado esperan a que termine. |
| Transacciones abiertas | Mientras la sesión tiene una transacción abierta (el distintivo **Transacción abierta**), **Aplicar** se rechaza: **Confirma o revierte primero la transacción abierta.** Los cambios de la cuadrícula nunca se unen a tu transacción; siempre se ejecutan en la suya propia, y el controlador vuelve a comprobar `@@TRANCOUNT` antes de empezar. |
| Historial de consultas | Cada vez que aplicas, se registra como una ejecución, en forma de script legible: un encabezado, cada instrucción y una línea de comentario con los valores de sus parámetros. El historial está cifrado. |
| Misma base de datos | Si la base de datos de la sesión cambió desde que se cargaron las filas, **Aplicar** se niega en lugar de escribir en otra tabla con el mismo nombre. |

Una edición pendiente también protege la cuadrícula a la que pertenece: mientras hay cambios esperando en una pestaña, **Ejecutar** en esa pestaña indica **Aplica o revierte primero los cambios de la cuadrícula.**, y una vista previa de la misma tabla se abre en una pestaña nueva.

::: warning Deciden tus permisos
SQL Studio escribe con tu inicio de sesión. Los permisos, los desencadenadores y las restricciones de SQL Server se aplican como en cualquier otra instrucción. Un desencadenador puede cambiar otras filas, y un desencadenador `INSTEAD OF` decide lo que ocurre realmente.
:::

## Limitaciones {#limitations}

- **Solo SQL Server.** El ejemplo SQLite no se puede editar.
- **Solo las filas cargadas.** Un resultado muestra como máximo 1000 filas; edita o pagina las tablas más grandes con SQL.
- **Hasta 5000 cambios cada vez que aplicas.**
- La comparación de la comprobación optimista sigue la intercalación de la columna: con una intercalación que no distingue mayúsculas, un cambio que solo altera las mayúsculas, o los espacios finales, de un valor de texto no se detecta como conflicto.
- Un lote que empieza por `CREATE` o `ALTER`, o un lote repetido con `GO n`, no ofrece la edición, porque SQL Studio solo lee las tablas base cuando puede hacerlo sin cambiar el lote.
- Ordenar y filtrar funcionan mientras editas. **Copiar**, **CSV** y **JSON** muestran las filas como se cargaron, sin los valores pendientes.
- Los valores predeterminados, los valores de identidad y las columnas calculadas de una fila nueva aparecen después de **Actualizar**.

## Siguientes pasos {#next-steps}

- [Resultados, JSON y mensajes](/es/run/results)
- [Transacciones](/es/run/transactions)
- [Protección de Producción](/es/run/production)
- [Atajos de teclado](/es/reference/shortcuts)
