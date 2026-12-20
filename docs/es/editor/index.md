---
title: Conceptos básicos del editor
description: Trabaja con pestañas y archivos, muévete y selecciona texto, deshaz y rehaz, ejecuta una selección o el script completo, divide T-SQL en lotes con GO y conoce los límites del editor.
---

# Conceptos básicos del editor

El editor es donde escribes SQL. Está pensado para scripts: entiende los lotes `GO`, ejecuta solo lo que seleccionas y admite hasta 4 MiB de texto por pestaña.

**Lo que aprenderás**

- Cómo se relacionan las pestañas con las conexiones y los archivos.
- Las teclas para moverte, seleccionar y deshacer.
- Cómo decide SQL Studio qué ejecutar.
- Cómo `GO` y `GO n` dividen un script de T-SQL en lotes.

## Pestañas y archivos

Cada conexión tiene sus propias pestañas, y todas las pestañas de una conexión usan la misma sesión. Consulta [La interfaz](/es/guide/interface#pestanas-de-consulta) para la tira de pestañas.

| Acción | Atajo | Notas |
| --- | --- | --- |
| Pestaña nueva | **Ctrl+N** | También **Nueva consulta** en la barra de herramientas o **+** tras la última pestaña. |
| Abrir un script | **Ctrl+O** | Abre un archivo UTF-8 de hasta 4 MiB en una pestaña nueva. Se quita la marca de orden de bytes UTF-8. |
| Guardar | **Ctrl+S** | Siempre abre un cuadro de diálogo y propone el nombre de la pestaña. Con un repositorio Git abierto, el diálogo empieza en la carpeta del repositorio. |
| Cerrar pestaña | **Ctrl+W** | Pregunta **Cerrar consulta** antes de descartar cambios sin guardar. |
| Pestaña siguiente | **Ctrl+Tab** | Recorre las pestañas de la conexión seleccionada. |

Un asterisco tras el nombre de una pestaña indica cambios sin guardar. SQL Studio guarda los saltos de línea como LF, así que un archivo abierto con finales CRLF se guarda con LF.

## Moverte y seleccionar

| Teclas | Acción |
| --- | --- |
| Flechas | Mueven el cursor. |
| **Inicio** / **Fin** | Principio o final de la línea. |
| **Ctrl+Inicio** / **Ctrl+Fin** | Principio o final del script. |
| **Re Pág** / **Av Pág** | Una pantalla arriba o abajo. |
| **Ctrl+Izquierda** / **Ctrl+Derecha** | Mueven por palabras. |
| **Mayús** con cualquiera de las anteriores | Amplía la selección. |
| **Ctrl+A** | Selecciona todo el script. |
| Doble clic | Selecciona una palabra. |
| **Ctrl+Retroceso** / **Ctrl+Supr** | Borran la palabra anterior o la siguiente. |
| Rueda del ratón / **Mayús** + rueda | Desplazamiento vertical u horizontal. |

Para los atajos de edición de líneas, como **Ctrl+/** y **Tab**, consulta [Formato y edición de líneas](/es/editor/formatting#atajos-de-edicion-de-lineas).

## Deshacer y rehacer

| Teclas | Acción |
| --- | --- |
| **Ctrl+Z** | Deshacer. |
| **Ctrl+Y** o **Ctrl+Mayús+Z** | Rehacer. |

El editor guarda hasta 200 pasos por pestaña. Algunos comandos que cambian muchos sitios a la vez cuentan como un solo paso, así que un **Ctrl+Z** lo deshace todo:

- **Reemplazar todo** en la [barra de búsqueda](/es/editor/find-replace).
- **Formatear SQL**. Consulta [Formato](/es/editor/formatting).
- **Ctrl+/**, **Tab** y **Mayús+Tab** sobre varias líneas.
- Aceptar una sugerencia del [autocompletado](/es/editor/autocomplete).

## Ejecutar la selección o el script completo

**F5**, **Ctrl+Enter**, el botón **Ejecutar** y **Consulta → Ejecutar** siguen una misma regla:

- Si hay texto seleccionado, solo se ejecuta la selección.
- Si no, se ejecuta el script completo.

Con este script, selecciona solo la línea 3 y pulsa **F5**:

```sql
SELECT COUNT(*) AS Orders FROM dbo.Orders;

SELECT TOP (5) * FROM dbo.Orders ORDER BY OrderDate DESC;

DELETE FROM dbo.Orders WHERE Status = 'Cancelled';
```

Solo se ejecuta la consulta `SELECT TOP (5)`. El `DELETE` se queda en el editor, intacto. Así resulta práctico tener instrucciones relacionadas en una misma pestaña y ejecutarlas de una en una.

Cuando una instrucción seleccionada falla en SQL Server, la línea del error se cuenta desde la primera línea de la selección, e **Ir a la línea** lleva el cursor a la línea correcta del script completo. Consulta [Ir a la línea de un error](/es/editor/find-replace#ir-a-la-linea-de-un-error-de-sql-server).

::: tip Script vacío
Si el editor o la selección solo contienen espacios, la barra de estado muestra **No hay SQL para ejecutar** y no se ejecuta nada.
:::

## Lotes con GO

En SQL Server, una línea que solo contiene `GO` separa lotes. SQL Studio divide ahí el script y envía cada lote al servidor en orden, en la misma sesión. `GO` es una orden del cliente: el servidor nunca la ve.

```sql
DROP VIEW IF EXISTS dbo.RecentOrders;
GO
CREATE VIEW dbo.RecentOrders AS
SELECT TOP (10) Id, OrderDate, Status
FROM dbo.Orders
ORDER BY OrderDate DESC;
GO
SELECT * FROM dbo.RecentOrders;
```

`CREATE VIEW` debe ser la primera instrucción de su lote; por eso el script necesita las líneas `GO`.

![Un script de preparación en T-SQL que crea y llena tablas temporales, dividido en lotes por líneas GO](/screenshots/es/editor-batches.png)

### Repetir un lote con GO n

`GO` seguido de un número entero positivo ejecuta el lote anterior esas veces:

```sql
DROP TABLE IF EXISTS #Numbers;
CREATE TABLE #Numbers (n int IDENTITY(1, 1), Created datetime2 DEFAULT SYSDATETIME());
GO
INSERT INTO #Numbers DEFAULT VALUES;
GO 3
SELECT n, Created FROM #Numbers;
```

La última consulta devuelve tres filas. La tabla temporal sobrevive entre lotes porque todos se ejecutan en la misma sesión.

### Qué cuenta como GO

| Línea | Significado |
| --- | --- |
| `GO` | Fin del lote. |
| `go` o `  GO` | Lo mismo. No importan las mayúsculas y se admiten espacios al principio. |
| `GO 3` | Ejecuta el lote anterior tres veces. |
| `GO 3 -- otra vez` o `GO /* nota */` | Se admiten comentarios después de `GO`. |
| `GO;` | **No válido.** |
| `GO 0`, `GO -2`, `GO 2 3`, `GO abc` | **No válido.** |
| `GO` dentro de una cadena, un identificador entre comillas o un comentario | No separa nada. Sigue siendo parte del SQL. |

Un `GO` no válido detiene la ejecución antes de enviar nada y muestra **GO incorrecto en la línea 4. Usa GO o GO seguido de un entero positivo.**, con el número de línea real.

El mismo analizador léxico que colorea el editor decide si un `GO` está dentro de una cadena o de un comentario, así que este script es un solo lote:

```sql
SELECT 'Line one
GO
Line three' AS Message;
```

### Lo que conviene saber de los lotes

- Las variables solo viven en su lote. Un `DECLARE` antes de un `GO` desaparece después.
- En SQL Server, cada lote, y cada repetición de `GO n`, puede durar hasta 60 segundos. El ejemplo no tiene límite de tiempo: pulsa **Esc** para detener una instrucción larga.
- El [ejemplo local](/es/guide/first-query) envía el script completo a SQLite de una vez y no lo divide en `GO`. Usa punto y coma allí.
- No se admiten las órdenes de SQLCMD, como `:r` y `:setvar`.

## Resaltado de sintaxis

El editor colorea palabras clave, funciones integradas, números, cadenas y comentarios, y muestra los números de línea en el margen. El resaltado es solo visual. Nunca rechaza ni cambia una instrucción, así que la sintaxis que el editor no conoce se ejecuta tal cual. Lo que acepta el servidor depende del motor, de su versión y de tus permisos.

## Límites

| Límite | Valor | Qué ocurre al alcanzarlo |
| --- | --- | --- |
| Texto por pestaña | 4 MiB | Escribir o pegar por encima del límite muestra **El editor admite hasta 4 MiB por archivo.** Abrir un archivo mayor muestra **El archivo supera los 4 MiB.** |
| Historial de deshacer | 200 pasos por pestaña | Se descartan los pasos más antiguos. |
| Tiempo por lote en SQL Server | 60 segundos | El lote falla con un error de tiempo de espera en **Mensajes**. |
| Tiempo por instrucción en el ejemplo | Ninguno | Se ejecuta hasta que termina o pulsas **Esc**. |

**Reemplazar todo** y **Formatear SQL** también rechazan un cambio que llevaría el script por encima de 4 MiB. Para ver todos los límites juntos, consulta [Límites](/es/reference/limits).

## Siguientes pasos

- [Buscar y reemplazar](/es/editor/find-replace)
- [Autocompletado](/es/editor/autocomplete)
- [Formato y edición de líneas](/es/editor/formatting)
- [Fragmentos](/es/editor/snippets)
- [Preguntar a la IA](/es/editor/ask-ai)
- [Paleta de comandos](/es/editor/palette)
- [Ejecutar consultas](/es/run/)
