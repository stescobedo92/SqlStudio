---
title: Buscar y reemplazar
description: Busca en el script actual distinguiendo mayúsculas y palabras completas, reemplaza una coincidencia o todas en un solo paso de deshacer, ve a una línea y salta a la línea de un error de SQL Server.
---

# Buscar y reemplazar

La barra de búsqueda busca en el script de la pestaña actual. Resalta todas las coincidencias, te indica dónde estás y reemplaza una coincidencia o todas. **Ir a la línea** y el enlace de error de **Mensajes** llevan el cursor a un número de línea.

**Lo que aprenderás**

- Cómo buscar con **Aa** (coincidir mayúsculas y minúsculas) y **ab** (palabra completa).
- Cómo funcionan **Reemplazar** y **Reemplazar todo**, y cómo deshacerlos.
- Cómo saltar a una línea, incluida la línea de un error de SQL Server, y cuándo SQL Studio no ofrece enlace.

## Buscar texto

1. Pulsa **Ctrl+F** o elige **Editar → Buscar…**.
2. Escribe lo que buscas.

![La barra de búsqueda sobre la parte superior derecha del editor, buscando Monterrey con sus tres coincidencias resaltadas en el script](/screenshots/es/find-bar.png)

Mientras escribes, la barra resalta todas las coincidencias del script y selecciona la primera a partir del cursor. El contador muestra tu posición, como **3 de 12**. Cuando la selección no está sobre una coincidencia, muestra el total, como **12 resultados**. **Sin resultados** aparece en rojo cuando nada coincide.

| Teclas o botón | Acción |
| --- | --- |
| **Intro** o **F3** | Coincidencia siguiente |
| **Mayús+Intro** o **Mayús+F3** | Coincidencia anterior |
| Flechas de la barra | Coincidencia anterior o siguiente |
| **Esc** o **×** | Cierra la barra y vuelve al editor |

La búsqueda da la vuelta: tras la última coincidencia sigue desde el principio, y antes de la primera sigue desde el final.

::: tip Buscar la selección
Selecciona una palabra o un trozo de una línea antes de pulsar **Ctrl+F**. El texto seleccionado se convierte en la búsqueda. Funciona con selecciones de una sola línea de hasta 4096 bytes.
:::

## Mayúsculas y palabra completa

De forma predeterminada la búsqueda no distingue mayúsculas, tampoco en letras con tilde, así que `año` encuentra `Año`, `año` y `AÑO`, y `café` encuentra `CAFÉ`. Dos botones la afinan:

| Botón | Cuando está activado |
| --- | --- |
| **Aa** | Distingue mayúsculas y minúsculas: `Orders` ya no encuentra `orders`. |
| **ab** | Solo coincide con palabras completas. Una coincidencia no puede tocar una letra, un dígito o un guion bajo a ningún lado. |

La palabra completa ayuda con nombres cortos. En este script, buscar `o` con **ab** activado encuentra el alias y sus tres usos, no la o de `dbo` ni la de `Orders`:

```sql
SELECT o.Id, o.Status
FROM dbo.Orders AS o
WHERE o.Status = N'Open';
```

## Reemplazar

1. Pulsa **Ctrl+H** o elige **Editar → Reemplazar…**. La barra añade un campo **Reemplazar**.
2. Escribe el texto que buscas en el primer campo y el reemplazo en el segundo. **Tab** pasa de uno a otro.
3. Elige uno de los botones:

| Botón | Acción |
| --- | --- |
| **Reemplazar** | Reemplaza la coincidencia seleccionada y pasa a la siguiente. Si la selección aún no es una coincidencia, primero selecciona la siguiente, para que la revises antes de volver a pulsar. |
| **Reemplazar todo** | Reemplaza a la vez todas las coincidencias del script. |

![La barra de búsqueda con el campo de reemplazo y los botones Reemplazar y Reemplazar todo](/screenshots/es/replace-bar.png)

**Reemplazar todo** indica el número en la barra de estado, como **3 reemplazos**, y es un solo paso de deshacer: un **Ctrl+Z** devuelve el script completo.

### Ejemplo: renombrar un alias

A partir del script anterior, renombra el alias `o` a `ord`:

1. Pulsa **Ctrl+H**.
2. Escribe `o` en el campo de búsqueda y activa **Aa** y **ab**.
3. Escribe `ord` en el campo de reemplazo.
4. Elige **Reemplazar todo**. La barra de estado muestra **4 reemplazos**.

```sql
SELECT ord.Id, ord.Status
FROM dbo.Orders AS ord
WHERE ord.Status = N'Open';
```

Con **ab** desactivado, el mismo reemplazo cambiaría también la `o` dentro de otras palabras. Revisa siempre el contador antes de **Reemplazar todo**.

::: warning Atención
**Reemplazar todo** también cambia coincidencias dentro de cadenas y comentarios. El `Open` de `N'Open'` también cambiaría si coincidiera. Usa **Reemplazar** para revisar las coincidencias una a una cuando eso importe.
:::

## Ir a una línea

1. Pulsa **Ctrl+G** o elige **Editar → Ir a la línea…**.
2. El diálogo **Ir a la línea** indica la pestaña y su rango de líneas, como `Consulta1.sql · 1–42`.
3. Escribe un **Número de línea** y elige **Ir**, o pulsa **Intro**.

![El diálogo Ir a la línea con el nombre de la pestaña, el rango de líneas y un campo para el número de línea](/screenshots/es/go-to-line.png)

Un número fuera del script lleva a su primera o última línea, así que `0` va a la línea 1 y `99999` a la última. Cualquier cosa que no sea un número no hace nada.

## Ir a la línea de un error de SQL Server

Cuando SQL Server informa de un error, **Mensajes** lo muestra y, cuando SQL Studio puede situarlo en tu script, ofrece **Ir a la línea** con el número de línea. Elígelo para llevar el cursor a esa línea del editor.

![La pestaña Mensajes con un error de SQL Server y el botón Ir a la línea](/screenshots/es/error-go-to-line.png)

Ejecuta este script en SQL Server:

```sql
SELECT name
FROM sys.databases;

SELECT nam
FROM sys.databases;
```

El error nombra la columna no válida `nam`. **Ir a la línea 4** lleva el cursor al segundo `SELECT`.

El enlace tiene en cuenta los lotes y las selecciones:

- **Lotes:** en un script dividido con `GO`, SQL Server cuenta las líneas dentro de cada lote. SQL Studio suma la línea donde empieza el lote, así que el enlace apunta a la línea correcta del script completo.
- **Selecciones:** cuando ejecutas una selección, la línea se cuenta desde la primera línea de la selección, y el enlace apunta a la línea correspondiente del script completo.

```sql
PRINT 'Batch 1';
GO
PRINT 'Batch 2';
SELECT 1/0 AS Boom;
```

SQL Server informa de la división por cero en la línea 2 del segundo lote. SQL Studio ofrece **Ir a la línea 4**.

### Cuándo no hay enlace

Algunos errores cuentan las líneas de un texto distinto de tu script. Para ellos, SQL Studio no ofrece enlace en lugar de apuntar a una línea equivocada:

| El error viene de | Por qué no hay enlace |
| --- | --- |
| Dentro de un procedimiento almacenado, una función o un desencadenador | SQL Server cuenta las líneas de la definición del propio módulo. El mensaje nombra el módulo y esa línea. |
| SQL dinámico ejecutado con `EXEC (…)` o `sp_executesql` | SQL Server cuenta las líneas del texto dinámico. Si el lote que falla contiene cualquiera de las dos formas, SQL Studio no ofrece enlace para sus errores. |
| El ejemplo local con SQLite | SQLite no informa de números de línea. |
| Una ejecución cancelada | No hay nada a lo que apuntar. |

Por ejemplo, al ejecutar este script, el error sale de dentro de `dbo.AddNote`, así que **Mensajes** nombra el procedimiento y su línea, pero no muestra el botón:

```sql
CREATE OR ALTER PROCEDURE dbo.AddNote @Body nvarchar(200)
AS
BEGIN
    INSERT INTO dbo.Notes (Body) VALUES (@Body);
END;
GO
EXEC dbo.AddNote @Body = NULL;  -- Body es NOT NULL
```

Y aquí SQL Server cuenta las líneas de la cadena, así que tampoco hay enlace:

```sql
DECLARE @sql nvarchar(max) = N'SELECT 1;
SELECT nam FROM sys.databases;';
EXEC sp_executesql @sql;
```

Para encontrar un error así, abre el módulo o el SQL dinámico y usa **Ctrl+G** con la línea del mensaje.

## Atajos

| Atajo | Acción |
| --- | --- |
| **Ctrl+F** | Buscar |
| **Ctrl+H** | Buscar y reemplazar |
| **Intro** o **F3** | Coincidencia siguiente |
| **Mayús+Intro** o **Mayús+F3** | Coincidencia anterior |
| **Tab** | Pasa entre los campos de búsqueda y reemplazo |
| **Esc** | Cierra la barra de búsqueda |
| **Ctrl+G** | Ir a una línea |

## Siguientes pasos

- [Autocompletado](/es/editor/autocomplete)
- [Formato y edición de líneas](/es/editor/formatting)
- [Ejecutar consultas](/es/run/)
