---
title: Comparar esquemas
description: Compara dos bases de datos o dos esquemas de SQL Server, lee las diferencias por tipo de objeto con la diferencia de cada script y abre un script de sincronización que hace que el destino coincida con el origen, con las instrucciones destructivas comentadas hasta que las pidas.
---

# Comparar esquemas

**Conexión → Comparar esquemas…** compara el esquema de dos bases de datos de SQL Server, o de dos esquemas, y muestra lo que cambia: tablas con sus columnas, claves, índices, claves externas y restricciones CHECK, y vistas, funciones, procedimientos almacenados y desencadenadores. Después puede abrir un **script de sincronización** que haría que el destino coincida con el origen. SQL Studio nunca ejecuta ese script: se abre en una pestaña nueva de la conexión de destino, donde tú lo revisas y lo ejecutas.

**Lo que aprenderás**

- Cómo elegir los dos lados, incluidos dos esquemas de una misma base de datos.
- Cómo leer el árbol de resultados, la diferencia y el resumen.
- Qué contiene el script de sincronización, en qué orden y por qué algunas instrucciones quedan comentadas.

**Requisitos previos**

- Una o dos conexiones de SQL Server o Azure SQL Database. El ejemplo SQLite no tiene vistas de catálogo que comparar.
- Un inicio de sesión que pueda ver los objetos y sus definiciones, por ejemplo con `VIEW DEFINITION`. Los objetos que no puedes ver no se comparan.

## Compara dos esquemas

1. Elige **Conexión → Comparar esquemas…**. También lo encuentras en la [paleta de comandos](/es/editor/palette).
2. En **Origen** y **Destino**, elige una conexión, una base de datos y, si quieres, un esquema. Los dos lados empiezan con la conexión actual y su base de datos.
3. Elige **Comparar**.

![Comparar esquemas con el esquema de desarrollo como origen y el de prueba como destino](/screenshots/es/schema-compare.png)

Cada lado puede tener su propia conexión, servidor y base de datos. Para comparar dos esquemas de una misma base de datos, como `dev` y `test`, elige la misma base de datos en ambos lados y escribe un esquema en cada uno. Un solo nombre de esquema compara el esquema con ese nombre en ambos lados, y con los campos de esquema vacíos se comparan todos los esquemas.

| Quieres comparar | Origen | Destino |
| --- | --- | --- |
| Dos bases de datos de un servidor | Servidor · `Sales_Dev` | Servidor · `Sales_Test` |
| El mismo esquema en dos servidores | Servidor de desarrollo · `Sales` · `dbo` | Servidor de prueba · `Sales` · `dbo` |
| Dos esquemas de una base de datos | Servidor · `Sales` · `dev` | Servidor · `Sales` · `test` |

Si los esquemas tienen nombres distintos, los nombres del origen se asignan a los del destino. Una vista escrita como `dev.Orders` se compara, y se incluye en el script, como `test.Orders`, así que solo aparecen las diferencias reales. **Intercambiar** cambia el origen por el destino.

### Leer nunca cambia nada

SQL Studio lee cada lado con consultas fijas sobre las vistas de catálogo, como `sys.tables`, `sys.columns`, `sys.indexes` y `sys.sql_modules`. Los nombres de la base de datos y del esquema viajan como parámetros y nunca se escriben dentro del SQL. Cada lectura es un `SELECT` simple que no mantiene ninguna transacción.

Los lados se leen uno después del otro, y cada conexión queda ocupada solo mientras se lee su lado, como con cualquier otra petición. No se lee una conexión que está ejecutando algo o que tiene una transacción abierta: SQL Studio te pide que esperes, o que antes confirmes o reviertas. **Cancelar**, o **Esc**, detiene la lectura.

## Lee el resultado

El árbol de la izquierda agrupa los objetos por tipo: **Esquemas**, **Tablas**, **Vistas**, **Funciones**, **Procedimientos almacenados** y **Desencadenadores**. Cada objeto muestra su estado:

| Marca | Estado | El script de sincronización |
| --- | --- | --- |
| **+** | **Solo en origen** | Lo crea en el destino. |
| **−** | **Solo en destino** | Lo elimina, comentado salvo que incluyas las eliminaciones. |
| **≠** | **Diferente** | Lo cambia para que coincida con el origen. |
| **=** | **Idéntico** | No lo toca. Oculto salvo que marques **Mostrar objetos idénticos**. |

El resumen bajo el árbol cuenta cada estado.

Selecciona un objeto para ver sus diferencias a la derecha. Una tabla enumera primero sus cambios, como **Columna Name · cambia · nvarchar(200) NOT NULL → nvarchar(100) NOT NULL**, marcados como **pérdida de datos** cuando aplicarlos puede perder datos. Debajo, el script del objeto aparece como una diferencia: las líneas con **−** solo están en el script del destino y las líneas con **+** solo en el del origen.

![La diferencia de una vista cuya definición cambia entre los dos esquemas](/screenshots/es/schema-compare-diff.png)

**↑** y **↓** recorren los objetos, y la rueda del ratón desplaza el árbol o la diferencia.

### Qué cuenta como diferencia

| Objeto | Se compara |
| --- | --- |
| Columnas | Tipo con longitud, precisión y escala, si admite NULL, identidad, definición calculada y valor predeterminado. El orden de las columnas no se compara. |
| Claves principales y restricciones UNIQUE | Columnas, orden y agrupación |
| Índices | Columnas de clave y su orden, columnas incluidas, unicidad, filtro y tipo |
| Claves externas | Columnas, tabla y columnas de referencia, y acciones al eliminar y al actualizar |
| Restricciones CHECK | Definición |
| Vistas, funciones, procedimientos y desencadenadores | Definición, sin tener en cuenta los espacios ni las mayúsculas de las palabras clave |

Los nombres de restricciones que generó SQL Server, como `PK__Customers__3214EC07…`, cambian de una base de datos a otra, así que no se comparan: las restricciones se emparejan por lo que hacen. Los nombres que elegiste sí se comparan. En las definiciones, `CREATE`, `ALTER` y `CREATE OR ALTER` cuentan igual, y también `select` y `SELECT`; un identificador, una cadena o un comentario distintos son una diferencia. Los objetos del sistema quedan fuera.

## Abre el script de sincronización

Elige **Abrir script de sincronización**. El script se abre en una pestaña nueva de la conexión de destino, llamada `SincronizarEsquema.sql`. No se ejecuta nada.

![El script de sincronización en una pestaña nueva, con su encabezado y una eliminación comentada](/screenshots/es/schema-sync-script.png)

Su encabezado indica que no se ha ejecutado, dónde se aplica y que hagas una copia de seguridad de la base de destino antes de ejecutarlo en la conexión de destino. Después cambia a la base de destino con `USE` y modifica el destino en un orden que respeta las dependencias:

1. Se eliminan las vistas, funciones, procedimientos y desencadenadores que solo tiene el destino.
2. Se eliminan las claves externas, índices, restricciones CHECK, valores predeterminados y claves que cambian o desaparecen.
3. Se eliminan las tablas que solo tiene el destino.
4. Se agregan, cambian o eliminan columnas.
5. Se crean los esquemas y las tablas que faltan, con sus claves, valores predeterminados, restricciones CHECK e índices.
6. Se crean las claves, índices, restricciones CHECK y valores predeterminados nuevos o cambiados.
7. Se crean las claves externas, cuando ya existen todas las tablas y claves.
8. Se crean las vistas, funciones, procedimientos y desencadenadores con `CREATE OR ALTER`, cada uno después de los objetos que usa.
9. Se eliminan los esquemas que solo tiene el destino.

Un cambio de columna del que depende una clave, un índice, una restricción CHECK, un valor predeterminado o una clave externa elimina antes ese objeto y lo vuelve a crear después. Cada instrucción es su propio lote, separado por `GO`, y cada nombre va entre corchetes con `]` duplicado, como `[a]]b]`.

### Las eliminaciones y la pérdida de datos quedan comentadas

Las instrucciones que eliminan algo o pueden perder datos se escriben como comentarios, cada una con su motivo:

```sql
-- ADVERTENCIA: pérdida de datos. nvarchar(200) NOT NULL → nvarchar(100) NOT NULL puede truncar valores o fallar.
-- Comentado. Marca Incluir eliminaciones para generarlo.
-- ALTER TABLE [test].[Customers] ALTER COLUMN [Name] nvarchar(100) NOT NULL;
-- GO
```

| Instrucción | Por qué |
| --- | --- |
| `DROP TABLE` | Borra las filas de la tabla. **ADVERTENCIA: pérdida de datos.** |
| `DROP COLUMN` | Borra los valores de la columna. **ADVERTENCIA: pérdida de datos.** |
| Un `ALTER COLUMN` que reduce el tipo | Una longitud menor, menos dígitos u otro tipo pueden truncar valores o fallar. **ADVERTENCIA: pérdida de datos.** |
| `DROP VIEW`, `DROP PROCEDURE`, `DROP FUNCTION`, `DROP TRIGGER`, `DROP SCHEMA` y las eliminaciones de restricciones e índices que solo tiene el destino | Quita algo que el origen no tiene. |

Marca **Incluir eliminaciones y cambios con pérdida de datos** antes de **Abrir script de sincronización** para escribirlas como instrucciones. Los cambios con pérdida de datos conservan su línea de **ADVERTENCIA** en cualquier caso, y el encabezado los cuenta.

Algunos cambios se nombran en un comentario en lugar de incluirse en el script: una propiedad `IDENTITY` distinta, que exige reconstruir la tabla, un tipo de índice distinto de los agrupados o no agrupados de almacén de filas, como columnstore, XML o espacial, y una definición cifrada o que no es visible.

### Ejecútalo a propósito

El script es una pestaña normal del editor. Cuando lo ejecutas, pasa por el [análisis de T-SQL](/es/editor/analysis) y, en una conexión etiquetada como **Producción**, por la [protección de Producción](/es/run/production), como cualquier otro script.

1. Léelo de principio a fin. Quita el comentario solo de lo que quieras aplicar.
2. Haz una copia de seguridad de la base de destino.
3. Comprueba la conexión y la base de datos en la pestaña y en la barra de estado: el script es del destino.
4. Considera ejecutarlo dentro de una transacción y luego **Confirmar** o **Revertir** desde la insignia **Transacción abierta**. Consulta [Transacciones](/es/run/transactions).

::: warning Sincronizar un esquema no es una migración
El script cambia la estructura, no los datos. No copia filas, no convierte valores para un tipo nuevo ni cambia nombres: una columna renombrada aparece como una columna eliminada y otra agregada. Las columnas que se agregan como `NOT NULL` sin valor predeterminado fallan en una tabla con filas, y una columna que pasa a `NOT NULL` falla mientras contenga `NULL`. El script nombra estos casos en comentarios.
:::

## Límites

| Qué | Límite |
| --- | --- |
| Objetos por lado | Unas 5000 tablas, vistas, funciones, procedimientos y desencadenadores. Si hay más: **elige un esquema**. |
| Definiciones por lado | 32 MB de texto |
| Cada consulta al catálogo | 120 segundos |
| El script de sincronización | 4 MiB, el límite del editor |

En Azure SQL Database, compara la base de datos actual de la conexión: no puede leer otra base de datos por la misma conexión. No se comparan las opciones de tablas de grafo, de libro de contabilidad, temporales ni optimizadas para memoria, ni los permisos, usuarios, sinónimos, secuencias, tipos y propiedades extendidas.

## Solución de problemas

| Mensaje o problema | Qué significa |
| --- | --- |
| **Elige una conexión de SQL Server para ambos lados.** | Un lado no tiene conexión o solo está abierto el ejemplo. Conéctate antes a SQL Server. |
| **El origen y el destino son el mismo.** | Ambos lados son el mismo servidor, base de datos y esquema. |
| **Espera a que termine la operación en curso en …** | Esa conexión está ocupada. Espera o pulsa **Esc** en su pestaña. |
| **Primero confirma o revierte la transacción abierta en …** | Usa la insignia **Transacción abierta** de esa conexión. |
| **Este ámbito tiene … objetos.** | Elige un esquema por lado. |
| **No hay nada que cambiar: el destino ya coincide con el origen.** | Todos los objetos son idénticos. |
| Falta un objeto que esperabas | Tu inicio de sesión no puede verlo o es un objeto del sistema. |

## Siguientes pasos

- [Generar scripts de tablas y vistas](/es/explore/scripting) para crear el script de un objeto cada vez.
- [Protección de Producción](/es/run/production) y [Transacciones](/es/run/transactions) antes de ejecutar el script.
- [Seguridad y privacidad](/es/security#lo-que-nunca-se-ejecuta-solo) para lo que nunca se ejecuta solo.
