---
title: Formato y edición de líneas
description: Da formato a T-SQL con Formatear SQL (Ctrl+Shift+F) sin cambiar un solo token, y edita líneas con Ctrl+/, Tab, Mayús+Tab, Intro y movimientos por palabra.
---

# Formato y edición de líneas

**Formatear SQL** organiza el T-SQL con palabras clave en mayúsculas, sangría de cuatro espacios y cada cláusula en su propia línea. Es prudente por diseño: solo pueden cambiar los espacios en blanco y las mayúsculas de las palabras clave. Todos los identificadores, literales y números se quedan exactamente como los escribiste, y un lote que no se puede organizar con esa regla se queda como está.

**Lo que aprenderás**

- Qué cambia Formatear SQL y qué no cambia nunca.
- Cómo trata los lotes `GO`, los comentarios y los errores de sintaxis.
- Los atajos de edición de líneas: **Ctrl+/**, **Tab**, **Mayús+Tab**, **Intro** y los movimientos por palabra.

## Dar formato a un script

1. Selecciona la parte que quieres formatear, o no selecciones nada para formatear el script completo.
2. Pulsa **Ctrl+Shift+F** o elige **Editar → Formatear SQL**.

La barra de estado muestra **Formateando…** mientras trabaja el analizador y después el resultado, como **SQL formateado**. Un solo **Ctrl+Z** deshace todo el formato.

![Una consulta de T-SQL sin formato, con palabras clave en minúsculas y cláusulas amontonadas](/screenshots/es/format-before.png)

![La misma consulta después de Formatear SQL, con palabras clave en mayúsculas, un elemento de selección por línea y cada cláusula en su línea, mientras count y sum conservan sus minúsculas](/screenshots/es/format-after.png)

### Ejemplo

Antes:

```sql
select a, b c, N'ñ' n, n'x' from [dbo].[t] t join dbo.u on t.id=u.id where x != 1.50 order by a desc
```

Después de **Formatear SQL**:

```sql
SELECT a,
       b c,
       N'ñ' n,
       n'x'
FROM [dbo].[t] t
     JOIN
     dbo.u
     ON t.id = u.id
WHERE x != 1.50
ORDER BY a DESC
```

Fíjate en lo que no cambió: el prefijo `n` en minúscula de `n'x'`, los corchetes de `[dbo].[t]`, el alias sin `AS` y `1.50` con su cero final.

## Qué cambia y qué no cambia nunca

| Cambia | No cambia nunca |
| --- | --- |
| Las palabras clave pasan a mayúsculas: `select` → `SELECT` | Los identificadores, entre comillas o no: `[dbo].[t]`, `myTable` |
| La sangría usa cuatro espacios | Los literales de cadena y su prefijo `N`, tal como los escribiste: `N'ñ'`, `n'x'` |
| Cada cláusula empieza una línea: `FROM`, `WHERE`, `GROUP BY`, `HAVING`, `ORDER BY`, `JOIN`, `OFFSET`, `OUTPUT` | Los números tal como se escribieron: `1.50` sigue siendo `1.50` |
| Las listas de selección, los predicados de `WHERE` y los elementos de `SET` van uno por línea | Las variables: `@CustomerId` |
| Espacios alrededor de los operadores: `t.id=u.id` → `t.id = u.id` | Las mayúsculas de los tipos de datos: `CAST(x as int)` conserva `int` |
| Líneas en blanco entre instrucciones | Las mayúsculas de los nombres de función: `count(*)` y `sum(o.Total)` siguen en minúsculas |
| | La forma de las palabras clave: `TRAN` sigue siendo `TRAN` y `EXEC` sigue siendo `EXEC` |
| | Los puntos y coma: se quedan los que escribiste y no se añade ninguno |
| | Las líneas `GO`, exactamente como se escribieron |

Más ejemplos, todos generados por el propio formateador:

::: code-group

```sql [Antes]
begin tran; delete from t where id = 1; commit
```

```sql [Después]
BEGIN TRAN;

DELETE FROM t
WHERE id = 1;

COMMIT
```

:::

::: code-group

```sql [Antes]
;with c as (select 1 n) select n from c
```

```sql [Después]
;WITH c
AS (SELECT 1 n)
SELECT n
FROM c
```

:::

::: code-group

```sql [Antes]
select CAST(x as int) from t
```

```sql [Después]
SELECT CAST (x AS int)
FROM t
```

:::

## Cómo funciona

1. SQL Studio divide la selección o el script en las líneas `GO`. Las líneas `GO` y los espacios alrededor de cada lote se quedan exactamente como estaban.
2. Un proceso analizador aparte lee cada lote con el analizador de T-SQL. Nunca se conecta a una base de datos y nunca ejecuta nada.
3. El analizador organiza el lote y SQL Studio compara el resultado con tu texto token a token. El resultado debe contener los mismos tokens en el mismo orden, salvo los espacios y las mayúsculas de las palabras clave.
4. Si la comparación pasa, se sustituye el lote. Si no, el lote se queda exactamente como estaba.
5. Por último, SQL Studio comprueba que el script sigue dividiéndose en los mismos lotes con los mismos contadores `GO n`. Si no, no cambia nada y la barra de estado indica **El formato cambiaría los lotes. El script queda como está.**

## Lotes que se quedan como estaban

El analizador de T-SQL descarta los comentarios al organizar un lote, así que un lote con cualquier comentario nunca se reformatea. Lo mismo vale para un lote cuyo formato necesitaría cualquier cambio distinto de los espacios y las mayúsculas de las palabras clave. La barra de estado cuenta ambos casos:

```sql
select 1
  go 3 -- again

 select 2 -- note
GO
select 3
```

Después de **Formatear SQL**:

```sql
SELECT 1
  go 3 -- again

 select 2 -- note
GO
SELECT 3
```

La barra de estado indica **SQL formateado · 1 lote con comentarios queda como estaba**. La línea `GO 3` conserva su comentario porque las líneas `GO` nunca se tocan. El lote del medio conserva su comentario y su `select` en minúsculas.

Un ejemplo del otro caso: el analizador reescribiría `total = 1` como `1 AS total`, lo que mueve tokens, así que este lote se queda como estaba:

```sql
select total = 1 from t
```

La barra de estado indica entonces **1 lote queda como estaba para conservar sus tokens**.

::: tip Formatear alrededor de los comentarios
Para formatear un script con comentarios, pasa los comentarios a su propio lote o quítalos, formatea y vuelve a ponerlos. O selecciona solo las instrucciones sin comentarios y formatea la selección.
:::

## Mensajes que puedes ver

| Barra de estado | Significado |
| --- | --- |
| **SQL formateado** | Cambió al menos un lote. |
| **No hay nada que cambiar** | El script ya tenía este formato. |
| **Error de sintaxis · línea 4: …** | Un lote no se puede analizar. El script no cambia. La línea se cuenta desde el principio del editor. |
| **GO incorrecto en la línea 7. Usa GO o GO seguido de un entero positivo.** | Corrige primero la línea `GO`. |
| **No hay SQL para formatear** | La selección o el script están vacíos. |
| **El script cambió mientras se formateaba. Vuelve a intentarlo.** | Editaste la pestaña antes de que llegara el resultado. |
| **El editor admite hasta 4 MiB por archivo.** | El script formateado superaría el límite del editor. |
| **Formatear SQL lee T-SQL. El ejemplo usa sintaxis SQLite y su script queda como está.** | Formatear SQL no está disponible en el ejemplo local. |

## Atajos de edición de líneas

Estos atajos funcionan igual en conexiones de SQL Server y en el ejemplo.

| Teclas | Acción |
| --- | --- |
| **Ctrl+/** | Comenta o descomenta con `-- ` la línea actual o cada línea seleccionada. |
| **Tab** | Inserta cuatro espacios. Con una selección de varias líneas, aplica sangría de cuatro espacios a cada línea seleccionada. |
| **Mayús+Tab** | Quita hasta cuatro espacios o un tabulador de la línea actual o de cada línea seleccionada. |
| **Intro** | Empieza una línea nueva con la misma sangría que la actual. |
| **Ctrl+Izquierda** / **Ctrl+Derecha** | Mueven por palabras. Añade **Mayús** para seleccionar. |
| **Ctrl+Retroceso** / **Ctrl+Supr** | Borran la palabra anterior o la siguiente. |

Cada uno de ellos es un solo paso de deshacer.

### Comentar líneas con Ctrl+/

Selecciona estas líneas y pulsa **Ctrl+/**:

```sql
    SELECT Id,
        Name
    FROM dbo.Customers;
```

SQL Studio añade `-- ` a la altura de la línea con menos sangría, así el bloque sigue alineado:

```sql
    -- SELECT Id,
    --     Name
    -- FROM dbo.Customers;
```

Pulsa **Ctrl+/** otra vez para quitar los comentarios. Las reglas:

- Las líneas en blanco no se tocan.
- Si todas las líneas que no están en blanco empiezan ya por `--`, el atajo quita `--` y un espacio a continuación.
- Si solo algunas líneas están comentadas, primero comenta todas, así que al pulsarlo otra vez vuelves al original.
- Sin selección, alterna la línea actual y mantiene el cursor sobre el mismo carácter.

### Sangría

Selecciona varias líneas y pulsa **Tab** para añadirles cuatro espacios de sangría, o **Mayús+Tab** para quitársela. Las líneas vacías no reciben espacios al final. Sin selección, **Tab** inserta cuatro espacios en el cursor y **Mayús+Tab** quita sangría a la línea actual.

### Movimientos por palabra

**Ctrl+Izquierda** y **Ctrl+Derecha** se detienen al principio y al final de las palabras. Las letras, los dígitos y los guiones bajos forman palabras, también las letras con tilde, así que `b_c` y `ñandú` son una sola palabra. Las secuencias de signos como `.` o `,` cuentan como paradas propias.

## Siguientes pasos

- [Conceptos básicos del editor](/es/editor/)
- [Buscar y reemplazar](/es/editor/find-replace)
- [Ejecutar consultas](/es/run/)
