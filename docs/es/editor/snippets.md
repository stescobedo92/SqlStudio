---
title: Fragmentos
description: Inserta plantillas de T-SQL y SQLite con marcadores desde Ctrl+J, el autocompletado o la paleta de comandos, recorre los marcadores con Tab, y guarda, edita y elimina tus propios fragmentos.
---

# Fragmentos

Un fragmento es una plantilla de SQL con marcadores, como un `UPDATE` dentro de una transacción que comprueba cuántas filas cambiaron. Insertarlo solo pone texto en el editor. No se ejecuta nada hasta que pulsas **F5**, con todas las comprobaciones habituales, incluida la [protección de Producción](/es/run/production).

**Lo que aprenderás**

- Las tres formas de insertar un fragmento.
- Cómo rellenar sus marcadores con **Tab**.
- Qué contiene la biblioteca integrada, para SQL Server y para el ejemplo.
- Cómo guardar, editar y eliminar tus propios fragmentos, y dónde se guardan.

## Insertar un fragmento

### Desde el selector de fragmentos

1. Coloca el cursor donde debe ir el SQL, o selecciona el texto que quieres sustituir.
2. Pulsa **Ctrl+J** o elige **Editar → Insertar fragmento…**.
3. Escribe parte de un título o un prefijo, como `upd`, para filtrar la lista. **Arriba** y **Abajo** la recorren.
4. Pulsa **Intro** o haz clic en una fila.

![El selector de fragmentos en una conexión SQL Server, con los fragmentos integrados, sus descripciones y sus prefijos](/screenshots/es/snippets-picker.png)

Primero aparecen tus fragmentos, marcados como **mi fragmento**, y después los integrados, marcados como **fragmento**. Cada fila muestra el título, una descripción y el prefijo. **Esc** cierra el selector, **Ctrl+J** también, y **Ctrl+Shift+P** lo convierte en la [paleta de comandos](/es/editor/palette) completa.

### Desde el autocompletado

Escribe un prefijo donde puede empezar una sentencia, por ejemplo `upd`, y pulsa **Ctrl+Espacio**. Los fragmentos que coinciden se suman a la lista de sugerencias, marcados como **fragmento**, después de los nombres y las palabras clave que empiezan por las mismas letras, así que **Intro** justo después de `upd` sigue insertando `UPDATE`. Elige el fragmento con **Abajo** y pulsa **Intro** o **Tab**: el prefijo que escribiste se sustituye por el fragmento.

Los fragmentos solo aparecen donde puede ir cualquier palabra. Después de `FROM`, `JOIN`, `EXEC` o un `.`, la lista muestra objetos o columnas, y dentro de un `[` o `"` solo muestra nombres. Consulta [Autocompletado](/es/editor/autocomplete).

### Desde la paleta de comandos

**Ctrl+Shift+P** muestra todos los fragmentos junto con los comandos y los demás elementos. Elegir uno lo inserta, igual que el selector.

## Rellenar los marcadores

Tras la inserción queda seleccionado el primer marcador. Mientras el fragmento está activo, la barra de estado dice **Marcador 1/5 · Tab siguiente · Mayús+Tab anterior · Esc termina**.

| Tecla | Qué hace |
| --- | --- |
| Escribir | Sustituye el marcador seleccionado. El marcador crece mientras escribes. |
| **Tab** | Selecciona el marcador siguiente. Después del último, termina el fragmento con el cursor donde acaba el fragmento. |
| **Mayús+Tab** | Selecciona el marcador anterior |
| **Intro** en el último marcador | Termina el fragmento con el cursor donde acaba, sin una línea nueva. En cualquier otro marcador, **Intro** empieza una línea nueva como siempre. |
| **Esc** | Termina el fragmento y deja el texto y el cursor como están |

![Un fragmento UPDATE insertado en SQL Server: el marcador de la tabla contiene #Orders y está seleccionado el marcador de la columna](/screenshots/es/snippet-placeholders.png)

Otras reglas:

- La lista de sugerencias conserva la prioridad. Mientras está abierta, **Tab** e **Intro** insertan la sugerencia. Pulsa **Tab** otra vez para ir al marcador siguiente.
- Hacer clic en otro sitio, sacar el cursor del marcador, cambiar de pestaña o una edición que alcanza otro marcador también terminan el fragmento.
- Cuando el fragmento termina, **Tab** y **Mayús+Tab** vuelven a sangrar y quitar sangría como siempre. Consulta [Formato y edición de líneas](/es/editor/formatting).
- Las líneas posteriores a la primera toman la sangría de la línea donde insertas el fragmento.
- Un solo **Ctrl+Z** quita el fragmento completo.

## La biblioteca integrada

SQL Studio elige el dialecto según la conexión: T-SQL en SQL Server y Azure SQL, SQLite en el [ejemplo local](/es/guide/first-query). Los títulos y las descripciones siguen el idioma de la interfaz. El SQL es el mismo en los dos idiomas.

| Prefijo | Título | SQL Server y Azure SQL | Ejemplo local (SQLite) |
| --- | --- | --- | --- |
| `sel` | Seleccionar las primeras filas | `SELECT TOP (100) … WHERE … ORDER BY …` | `SELECT … WHERE … ORDER BY … LIMIT 100` |
| `ins` | Insertar una fila | `INSERT INTO … (…) VALUES (…)` | Lo mismo |
| `upd` | Actualizar filas en una transacción | `UPDATE` en una transacción que solo confirma si `@@ROWCOUNT` es correcto y, si no, revierte y lanza un error con `THROW` | `UPDATE` en una transacción y después `SELECT changes()`. Ejecutas tú `COMMIT;` o `ROLLBACK;`. |
| `del` | Eliminar filas en una transacción | El mismo patrón con `DELETE` | El mismo patrón con `DELETE` |
| `merge` | Combinar filas de un origen | `MERGE … WHEN MATCHED … WHEN NOT MATCHED BY TARGET …` | `INSERT … ON CONFLICT (…) DO UPDATE SET …` |
| `try` | Ejecutar sentencias con TRY/CATCH | `BEGIN TRY` con una transacción y un bloque `CATCH` que revierte y relanza con `THROW;` | No se ofrece: SQLite no tiene `TRY`/`CATCH` |
| `cte` | Expresión de tabla común | `WITH … AS (…) SELECT …` | Lo mismo |
| `page` | Paginar filas | `ORDER BY … OFFSET … ROWS FETCH NEXT … ROWS ONLY` | `ORDER BY … LIMIT … OFFSET …` |
| `table` | Crear una tabla | `CREATE TABLE` con una columna `IDENTITY` y una clave principal agrupada con nombre | `CREATE TABLE` con `INTEGER PRIMARY KEY` |
| `index` | Crear un índice | `CREATE NONCLUSTERED INDEX … INCLUDE (…)` | `CREATE INDEX` |
| `temp` | Crear una tabla temporal | `CREATE TABLE #…` | `CREATE TEMP TABLE` |
| `drop` | Eliminar una tabla si existe | `DROP TABLE IF EXISTS` | Lo mismo |

El fragmento `upd` en SQL Server, antes de rellenarlo:

```sql
BEGIN TRANSACTION;

UPDATE dbo.TableName
SET ColumnName = NewValue
WHERE Id = 0;

IF @@ROWCOUNT = 1
    COMMIT TRANSACTION;
ELSE
BEGIN
    ROLLBACK TRANSACTION;
    THROW 50000, N'Unexpected number of rows. Nothing was changed.', 1;
END;
```

Sustituye el `1` que sigue a `@@ROWCOUNT` por el número de filas que esperas cambiar. Si la cláusula `WHERE` coincide con otro número, el cambio se revierte y **Mensajes** muestra el error.

::: warning Revisa cada marcador
Los valores predeterminados de un fragmento, como `WHERE Id = 0`, son ejemplos, no valores seguros. Lee la sentencia completa antes de pulsar **F5**.
:::

## Guardar tus propios fragmentos

1. Selecciona el SQL en el editor.
2. Elige **Editar → Guardar selección como fragmento…**. El elemento está gris mientras no hay nada seleccionado.
3. Escribe un **Título**, pulsa **Tab** y escribe un **Prefijo**: de 1 a 32 letras, dígitos o guiones bajos.
4. Haz clic en **Guardar**. La barra de estado dice **Fragmento guardado.**

![El diálogo Guardar selección como fragmento con un título, un prefijo y la primera línea y el tamaño del SQL seleccionado](/screenshots/es/snippet-save.png)

El diálogo muestra la primera línea de la selección y su tamaño. Guardar solo almacena el texto: nunca lo ejecuta.

### Marcadores en tus fragmentos

Tu SQL se guarda tal como está seleccionado, así que puedes escribir marcadores en él antes de guardarlo:

| Escribe | Resultado |
| --- | --- |
| `${1:dbo.Orders}` | Marcador 1, con `dbo.Orders` |
| `${2}` o `$2` | Marcador 2, vacío |
| `$0` | Donde queda el cursor tras el último marcador |
| `\$` | Un `$` literal. Solo hace falta antes de un dígito o de `{`, como en `\$1`. |
| `\}` dentro de un valor predeterminado | Una `}` literal |

**Tab** recorre los marcadores por número: 1, 2, 3 y así sucesivamente. Un número usado dos veces da dos marcadores, que se recorren en el orden del texto.

### Cambiar, editar y eliminar

- **Cambiar el SQL:** inserta el fragmento, edítalo, selecciónalo y vuelve a guardarlo con el mismo prefijo. Un fragmento nuevo con el prefijo de uno tuyo lo sustituye.
- **Editar:** en el selector (**Ctrl+J**), haz clic en **Editar** en uno de tus fragmentos. **Editar fragmento** cambia su título y su prefijo. El SQL se mantiene.
- **Eliminar:** haz clic en **Eliminar** en uno de tus fragmentos y después en **Eliminar** en **¿Eliminar fragmento?**.

Tu prefijo puede coincidir con uno integrado. Aparecen los dos, el tuyo primero.

| Mensaje | Causa |
| --- | --- |
| **Selecciona el SQL que quieres guardar como fragmento.** | No hay nada seleccionado. |
| **Indica un valor.** | El título está vacío. |
| **Escribe un título de hasta 80 caracteres.** | El título es demasiado largo. |
| **Usa de 1 a 32 letras, dígitos o guiones bajos.** | El prefijo está vacío, es demasiado largo o tiene un espacio u otro signo. |
| **Un fragmento admite de 1 byte a 64 KiB de SQL.** | La selección está en blanco o supera 64 KiB. |
| **Puedes guardar hasta 200 fragmentos. Elimina uno antes.** | Ya tienes 200 fragmentos. Guardar con un prefijo existente sigue funcionando. |
| **Otro fragmento usa este prefijo.** | **Editar** dio a un fragmento el prefijo de otro de los tuyos. |

## Dónde se guardan tus fragmentos

Tus fragmentos se guardan en `snippets.json`, junto a `connections.json` en la carpeta local de configuración. Consulta [Archivos y almacenamiento](/es/reference/files#snippets-json). El archivo es JSON sin cifrar, así que no guardes contraseñas ni otros secretos en tus fragmentos. SQL Studio lo lee la primera vez que abres el selector, la paleta o la lista de sugerencias.

Si el archivo está dañado o supera los límites, SQL Studio conserva los fragmentos integrados, dice **No se pudo cargar snippets.json. Corrígelo o elimínalo para guardar fragmentos.** y nunca sobrescribe el archivo. Al guardar dice **Corrige o elimina antes snippets.json. SQL Studio nunca reemplaza un archivo que no puede leer.**

## Límites

| Qué | Límite |
| --- | --- |
| Tus fragmentos | 200 |
| SQL de un fragmento | 64 KiB |
| Título | 80 caracteres, una línea |
| Prefijo | De 1 a 32 letras, dígitos o guiones bajos |
| Marcadores que recorre **Tab** | 64 por fragmento. Los siguientes conservan su texto. |

## Siguientes pasos

- [Autocompletado](/es/editor/autocomplete)
- [Paleta de comandos](/es/editor/palette)
- [Transacciones](/es/run/transactions)
