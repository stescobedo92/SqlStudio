---
title: Generar scripts de tablas y vistas
description: Genera scripts SELECT, CREATE, ALTER, DROP, INSERT, UPDATE y DELETE de tablas y vistas, envíalos a una pestaña nueva, al portapapeles o a un archivo, y revísalos antes de ejecutarlos.
---

# Generar scripts de tablas y vistas

**Generar script de tabla** y **Generar script de vista** crean SQL para una tabla o vista: un `SELECT` de sus columnas, su definición `CREATE` o una plantilla para un cambio. El script va a una pestaña nueva del editor, al portapapeles o a un archivo. SQL Studio nunca ejecuta un script generado: tú lo lees, lo editas y lo ejecutas.

**Requisitos previos**

- Una conexión que tenga la tabla o vista en su catálogo. Consulta [Explorador de objetos](/es/explore/).
- Para generar `CREATE`, `ALTER` (vistas) y `DROP AND CREATE` en SQL Server, tu inicio de sesión tiene que poder ver la definición del objeto, por ejemplo con `VIEW DEFINITION`.

## Genera un script

1. En el Explorador de objetos, haz clic derecho en una tabla o vista.
2. Elige **Generar script de tabla** (o **Generar script de vista** si es una vista).
3. Elige una acción, por ejemplo **CREATE**.
4. Elige adónde va el script:

| Destino | Resultado |
| --- | --- |
| **Nueva ventana de consulta** | Una pestaña nueva llamada `<objeto>-<acción>.sql`, por ejemplo `Customers-create.sql`. |
| **Portapapeles** | Se copia el script. La barra de estado muestra **Copiado al portapapeles**. |
| **Archivo…** | Una pestaña nueva con el script y, a continuación, el cuadro de guardar para que lo almacenes como archivo `.sql`. |

![El menú Generar script de tabla con sus acciones y destinos](/screenshots/es/script-as.png)

La conexión queda ocupada mientras SQL Studio lee los metadatos, y el script tiene un límite de 4 MiB.

## Las acciones

| Acción | Qué obtienes | Cómo se genera |
| --- | --- | --- |
| **SELECT TOP (1000)** | Un `SELECT` que nombra todas las columnas. | Lista de columnas del catálogo. |
| **CREATE** | La definición del objeto. | SQL Server Management Objects (SMO). |
| **ALTER** | Tablas: una plantilla que añade una columna. Vistas: la definición `ALTER VIEW` de la vista. | Plantilla (tablas), SMO (vistas). |
| **DROP** | `DROP TABLE` o `DROP VIEW`. | Texto fijo. |
| **DROP AND CREATE** | `DROP`, una línea `GO` y luego el script `CREATE`. | Texto fijo y SMO. |
| **INSERT** | Un `INSERT` con marcadores para las columnas que se pueden escribir. | Plantilla. |
| **UPDATE** | Un `UPDATE` que asigna todas las columnas escribibles, protegido con `WHERE 1 = 0`. | Plantilla. |
| **DELETE** | Un `DELETE` protegido con `WHERE 1 = 0`. | Plantilla. |

Todos los nombres van calificados con el esquema y entre corchetes, como `[dbo].[Customers]`, así que los nombres con espacios o palabras clave siguen siendo válidos.

### SELECT TOP (1000)

```sql
SELECT TOP (1000) [CustomerId],
       [Name],
       [City]
FROM [dbo].[Customers];
```

Es un buen punto de partida para una consulta: borra las columnas que no necesites y añade un `WHERE` o un `ORDER BY`.

### CREATE, ALTER (vistas) y DROP AND CREATE

SQL Studio le pide a SQL Server Management Objects que genere el script del objeto usando tu sesión abierta, así que las credenciales de Microsoft Entra nunca salen de la sesión. El script `CREATE` incluye:

- la definición calificada con el esquema,
- los índices,
- las claves, restricciones y valores predeterminados,
- los desencadenadores, y
- las propiedades extendidas.

No añade una línea `USE`, así que se ejecuta en la base que esté activa cuando lo lances. Las instrucciones se separan con `GO`.

```sql
CREATE TABLE [dbo].[Customers](
    [CustomerId] [int] IDENTITY(1,1) NOT NULL,
    [Name] [nvarchar](100) NOT NULL,
    [City] [nvarchar](60) NOT NULL,
 CONSTRAINT [PK_Customers] PRIMARY KEY CLUSTERED ([CustomerId] ASC)
) ON [PRIMARY]
GO
```

El texto exacto lo produce SMO según la versión de tu servidor, así que puede ser distinto de este ejemplo.

**ALTER** en una vista devuelve su definición actual como `ALTER VIEW`, lista para que la cambies. No se puede generar el script de una vista cifrada. **DROP AND CREATE** pone primero `DROP TABLE` o `DROP VIEW`, luego `GO` y luego el script `CREATE`.

::: danger DROP borra datos
**DROP** y **DROP AND CREATE** eliminan el objeto y, si es una tabla, todas sus filas. Revisa el servidor y la base en la barra de estado antes de ejecutarlos y ten una copia de seguridad.
:::

### ALTER en una tabla

El **ALTER** de una tabla es una plantilla que añade una columna:

```sql
ALTER TABLE [dbo].[Customers]
    ADD <column_name> <data_type> NULL;
```

Sustituye los dos marcadores antes de ejecutarla:

```sql
ALTER TABLE [dbo].[Customers]
    ADD [Email] nvarchar(256) NULL;
```

### INSERT

La plantilla **INSERT** enumera las columnas en las que puedes escribir y un marcador numerado para cada una. Se dejan fuera las columnas de identidad, calculadas, `rowversion` y generadas siempre (generated always), porque las rellena SQL Server. Si una tabla no tiene ninguna columna escribible, la plantilla es `INSERT INTO … DEFAULT VALUES;`.

```sql
INSERT INTO [dbo].[Customers]
    ([Name], [City])
VALUES
    (@value1, @value2);
```

`@value1` y `@value2` son variables, así que decláralas o cámbialas por literales:

```sql
DECLARE @value1 nvarchar(100) = N'Ana Torres',
        @value2 nvarchar(60) = N'Monterrey';

INSERT INTO [dbo].[Customers]
    ([Name], [City])
VALUES
    (@value1, @value2);
```

### UPDATE y DELETE: la protección WHERE 1 = 0

Las plantillas **UPDATE** y **DELETE** terminan con `WHERE 1 = 0`. Esa condición nunca se cumple, así que la plantilla, tal como se genera, no cambia nada. Tienes que sustituirla por la condición que realmente quieres.

```sql
UPDATE [dbo].[Customers]
SET [Name] = @value1,
    [City] = @value2
WHERE 1 = 0;
```

```sql
DELETE FROM [dbo].[Customers]
WHERE 1 = 0;
```

Un **UPDATE** necesita al menos una columna escribible. En una tabla que no tiene ninguna, SQL Studio indica que la acción no es compatible.

## Revisa antes de ejecutar

Un script generado es texto en el editor. Léelo de arriba abajo y ejecútalo a propósito. Sigue estos pasos, del cambio más sencillo a la forma más segura de aplicarlo.

1. **Sustituye todos los marcadores.** `<column_name>`, `<data_type>` y `@value1` no son válidos hasta que los sustituyas o los declares.
2. **Escribe la condición real.** Cambia `WHERE 1 = 0` por una condición que seleccione solo las filas que quieres y deja solo las columnas que vas a cambiar:

   ```sql
   UPDATE [dbo].[Customers]
   SET [City] = N'Puebla'
   WHERE [CustomerId] = 42;
   ```

3. **Cuenta primero.** Ejecuta la misma condición como un `SELECT` para ver cuántas filas coinciden:

   ```sql
   SELECT COUNT_BIG(*) AS RowsToChange
   FROM [dbo].[Customers]
   WHERE [CustomerId] = 42;
   ```

4. **Ejecútalo dentro de una transacción** y revisa el resultado antes de conservarlo:

   ```sql
   BEGIN TRANSACTION;

   UPDATE [dbo].[Customers]
   SET [City] = N'Puebla'
   WHERE [CustomerId] = 42;

   SELECT [CustomerId], [Name], [City]
   FROM [dbo].[Customers]
   WHERE [CustomerId] = 42;
   ```

   La barra de estado muestra entonces **Transacción abierta**. Haz clic para **Confirmar transacción** o **Revertir transacción**. Consulta [Transacciones](/es/run/transactions).

5. **Revisa el destino.** La barra de estado y la pestaña muestran el servidor, la base y el entorno. En una conexión etiquetada como **Producción**, un script que cambia datos pregunta **¿Ejecutar en Producción?** antes de ejecutarse. Consulta [Protección de Producción](/es/run/production).

::: warning Una plantilla no es una migración
Las plantillas cubren un objeto cada vez. No saben nada de las claves externas de otras tablas, del código de la aplicación ni de los datos que dependen del cambio. Tómalas como punto de partida.
:::

## El ejemplo SQLite

El ejemplo admite el mismo menú, con algunas diferencias:

| Acción | En el ejemplo |
| --- | --- |
| **SELECT LIMIT 1000** | Sustituye a **SELECT TOP (1000)** y termina con `LIMIT 1000`. |
| **CREATE** | La definición que SQLite guardó para la tabla o vista. |
| **ALTER** | Disponible para tablas (la misma plantilla). No aparece para vistas. |
| Nombres | Entre comillas dobles, como `"main"."Orders"`. |

```sql
SELECT "Id",
       "CustomerId",
       "ProductId",
       "Quantity",
       "OrderDate",
       "Status"
FROM "main"."Orders"
LIMIT 1000;
```

Los cambios en el ejemplo solo duran mientras dura la sesión. Al cerrarla se descartan.

## Solución de problemas

| Mensaje o problema | Qué significa |
| --- | --- |
| **Object not found or metadata unavailable.** | El objeto se eliminó o cambió de nombre, o no puedes verlo. Actualiza el catálogo y vuelve a intentarlo. |
| **The view definition is encrypted.** | La vista se creó `WITH ENCRYPTION`. SMO no puede generar el script de su cuerpo. |
| **Unsupported script action.** | La acción no aplica, por ejemplo **UPDATE** en una tabla sin columnas escribibles. |
| **El script supera 4 MiB.** | La definición es más grande de lo que admite el editor. |
| No pasa nada | La conexión está ocupada. Espera a que termine la consulta en curso o pulsa **Esc**. |
| `Must declare the scalar variable "@value1"` | Declara los marcadores o cámbialos por valores. |

## Siguientes pasos

- Lee los [Informes del explorador](/es/explore/reports) para revisar claves, permisos y Query Store.
- Descubre cómo protegen tus cambios las [transacciones](/es/run/transactions) y la [Protección de Producción](/es/run/production).
- Guarda tus scripts y confírmalos con [Git](/es/git).
