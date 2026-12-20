---
title: Crear un informe con el ejemplo
description: Un tutorial para principiantes con el ejemplo SQLite integrado. Explora las tablas, construye un informe de ingresos por ciudad de SELECT a JOIN y luego ordena, filtra, suma y exporta los resultados.
---

# Crear un informe con el ejemplo

<Badge type="tip" text="Principiante" /> · 20 minutos

En este tutorial construyes un pequeño informe de ventas, cláusula a cláusula, sobre la base de datos que viene con SQL Studio. Después usas la cuadrícula de resultados para ordenar, filtrar, sumar un rango de celdas y exportar el informe.

| | |
| --- | --- |
| **Necesitas** | SQL Studio instalado. Ni servidor, ni cuenta, ni conexión de red. |
| **Tendrás** | Un informe de ingresos por ciudad escrito de dos formas (desde una vista y desde las tablas base), guardado como archivo `.sql`, más una copia de su resultado en CSV y en JSON. |
| **Motor** | SQLite, mediante la conexión **Ejemplo local (SQLite)**. |

::: info Sobre el ejemplo
**Ejemplo local (SQLite)** crea una base de datos en memoria con 60 ventas ficticias cada vez que se conecta. Al cerrar la sesión del ejemplo se descartan todos los cambios, así que puedes experimentar con libertad. Si eliminaste la conexión del ejemplo, elige **Conexión → Abrir ejemplo local** para recuperarla.
:::

## La base de datos de ejemplo

El ejemplo tiene tres tablas y una vista. Todos los objetos están en el esquema `main`.

| Objeto | Tipo | Columnas |
| --- | --- | --- |
| `Customers` | Tabla, 10 filas | `Id` (clave primaria), `Name`, `City` |
| `Products` | Tabla, 5 filas | `Id` (clave primaria), `Product`, `Price` |
| `Orders` | Tabla, 60 filas | `Id` (clave primaria), `CustomerId` → `Customers.Id`, `ProductId` → `Products.Id`, `Quantity`, `OrderDate`, `Status` |
| `Sales` | Vista | `OrderID`, `Customer`, `City`, `Product`, `OrderDate`, `Status`, `Total` |

`Sales` une las tres tablas por ti. `Total` es `ROUND(Quantity * Price, 2)`. Cada pedido tiene uno de tres estados: `Delivered` (30 pedidos), `Shipped` (15) o `Pending` (15).

## Paso 1: Abre el ejemplo

1. Inicia SQL Studio. En el primer arranque, el Explorador de objetos de la izquierda muestra **Ejemplo local (SQLite)**, y SQL Studio se conecta a él en segundo plano.
2. Cuando el ejemplo se conecta, la pestaña **Sales.sql** ejecuta sola su consulta inicial. Esto solo ocurre con el ejemplo: en un servidor real, la primera consulta espera a que pulses **F5**.

![SQL Studio con la conexión Ejemplo local, la pestaña Sales.sql y 60 filas en la cuadrícula de resultados](/screenshots/es/sample-query.png)

**Deberías ver** una cuadrícula con las columnas `OrderID`, `Customer`, `City`, `Product`, `OrderDate`, `Status` y `Total`, y **60 filas** en el extremo derecho de la barra de estado. El pedido más reciente, `1084`, aparece arriba.

::: tip Comprueba la conexión activa
La barra de estado y la barra de herramientas siempre indican la conexión y la base de datos en la que se ejecuta una pestaña. Para el ejemplo, la barra de herramientas muestra **Ejemplo local · SQLite** y el selector de base de datos muestra `main`.
:::

## Paso 2: Explora las tablas

1. En el Explorador de objetos, expande **Ejemplo local (SQLite)**, luego **Bases de datos** y después `main`. Verás **Tablas (3)** y **Vistas (1)**.
2. Expande **Tablas (3)** y haz clic en `main.Customers`. SQL Studio abre una pestaña **Customers.sql** con una vista previa generada y la ejecuta:

   ```sql
   SELECT *
   FROM "main"."Customers"
   LIMIT 100;
   ```

   **Deberías ver** 10 clientes, desde *Ana Torres* en Monterrey hasta *Raúl Flores* en Tijuana.

3. Haz clic en la flecha junto a `main.Orders` en lugar de en su nombre. El árbol muestra sus columnas con sus tipos y marca la clave primaria. No se ejecuta nada.
4. Haz clic derecho en `main.Products` y elige **Propiedades** para abrir una consulta de metadatos de solo lectura, o **Generar script de tabla → SELECT LIMIT 1000 → Nueva ventana de consulta** para obtener un `SELECT` que puedes editar.

::: info Tamaño de la vista previa
Una vista previa devuelve 100 filas por defecto. Elige **Consulta → Vista previa de 20 filas**, **Vista previa de 100 filas** o **Vista previa de 1000 filas** para cambiarlo. El ajuste se recuerda entre sesiones.
:::

## Paso 3: Abre una pestaña de consulta

Pulsa **Ctrl+N** (**⌘N** en macOS) o haz clic en **Nueva consulta** en la barra de herramientas. Se abre una pestaña nueva y vacía en la conexión del ejemplo. En cada paso siguiente reemplazas el texto de esta pestaña y lo ejecutas con **F5** o **Ctrl+Enter**.

::: tip Ejecuta solo una parte del script
**F5** y **Ctrl+Enter** ejecutan la selección si la hay y, si no, todo el script. Deja los pasos anteriores en la pestaña y selecciona solo la instrucción que quieras ejecutar.
:::

## Paso 4: Selecciona las columnas que necesitas con SELECT

```sql
SELECT OrderID, Customer, City, Product, OrderDate, Status, Total
FROM Sales;
```

**Deberías ver** 60 filas. La barra de estado muestra **Consulta ejecutada correctamente**, el tiempo transcurrido en milisegundos y **60 filas**.

## Paso 5: Quédate con los pedidos entregados con WHERE

Un informe de ingresos solo debería contar los pedidos entregados.

```sql
SELECT OrderID, Customer, City, Total
FROM Sales
WHERE Status = 'Delivered';
```

**Deberías ver** 30 filas.

::: warning Error frecuente: comillas dobles
En SQLite, `"Delivered"` entre comillas dobles es un identificador, no una cadena. Escribe los literales de cadena con comillas simples: `'Delivered'`.
:::

## Paso 6: Resume por ciudad con GROUP BY

```sql
SELECT City,
       COUNT(*)             AS Orders,
       ROUND(SUM(Total), 2) AS Revenue
FROM Sales
WHERE Status = 'Delivered'
GROUP BY City;
```

**Deberías ver** 5 filas, una por cada ciudad con pedidos entregados, cada una con 6 pedidos. El orden de las filas todavía no está garantizado.

::: warning Error frecuente: una columna fuera de GROUP BY
Cada columna de la lista del `SELECT` debe estar en el `GROUP BY` o dentro de una función de agregado como `COUNT` o `SUM`. Si añades `Customer` a la lista sin agrupar por ella, obtienes un valor sin sentido por ciudad.
:::

## Paso 7: Ordena las ciudades con ORDER BY

```sql
SELECT City,
       COUNT(*)             AS Orders,
       ROUND(SUM(Total), 2) AS Revenue
FROM Sales
WHERE Status = 'Delivered'
GROUP BY City
ORDER BY Revenue DESC, City;
```

**Deberías ver** este resultado:

| City | Orders | Revenue |
| --- | --- | --- |
| Querétaro | 6 | 82788 |
| Tijuana | 6 | 33588 |
| Mérida | 6 | 16200 |
| Guadalajara | 6 | 15594 |
| León | 6 | 6598.8 |

La segunda clave de orden, `City`, decide cuando dos ciudades tienen los mismos ingresos. Sin la cláusula `WHERE`, varias ciudades empatan.

## Paso 8: Construye el mismo informe desde las tablas base con JOIN

La vista `Sales` oculta los joins. Escríbelos tú para ver de dónde sale cada valor: la ciudad está en `Customers`, el precio en `Products` y la cantidad y el estado en `Orders`.

```sql
SELECT c.City,
       COUNT(*)                            AS Orders,
       ROUND(SUM(o.Quantity * p.Price), 2) AS Revenue
FROM Orders AS o
JOIN Customers AS c ON c.Id = o.CustomerId
JOIN Products  AS p ON p.Id = o.ProductId
WHERE o.Status = 'Delivered'
GROUP BY c.City
ORDER BY Revenue DESC, c.City;
```

**Deberías ver** exactamente las mismas cinco filas que en el paso 7.

::: tip El autocompletado también funciona aquí
Escribe `c.` después de `FROM Orders AS o JOIN Customers AS c` y SQL Studio muestra las columnas de `Customers`. Consulta [Escribir joins con autocompletado](/es/tutorials/joins-autocomplete).
:::

## Paso 9: Compara ambas versiones como dos conjuntos de resultados

Pon las dos consultas en la pestaña, una detrás de otra, y pulsa **F5** sin nada seleccionado. Cada instrucción que devuelve filas se convierte en su propio conjunto de resultados.

**Deberías ver** **1/2** junto al encabezado **Resultados**. Usa las flechas que hay a su lado para pasar de un conjunto a otro y comprobar que coinciden.

![El encabezado Resultados con las flechas para moverse entre conjuntos de resultados](/screenshots/es/results-sets.png)

Guarda la pestaña con **Ctrl+S** (**Archivo → Guardar como…**) como `revenue-by-city.sql`.

## Paso 10: Ordena y filtra la cuadrícula

Vuelve a la consulta de 60 filas del paso 4 y ejecútala de nuevo. La cuadrícula tiene una barra encima.

1. Haz clic una vez en el encabezado de la columna **Total**: las filas se ordenan de forma ascendente. Otro clic: descendente. Un tercer clic recupera el orden de carga.
2. Haz clic en **Filtrar filas cargadas** y escribe `monterrey`. La coincidencia ignora mayúsculas y minúsculas y busca en todas las columnas.

**Deberías ver** **6 de 60 filas cargadas** junto al cuadro de filtro.

![La cuadrícula de resultados ordenada por Total de forma descendente, con texto en Filtrar filas cargadas y el número de filas que coinciden](/screenshots/es/grid-sort-filter.png)

3. Pulsa **Esc** para borrar el filtro.

::: info Ordenar nunca vuelve a consultar
Ordenar, filtrar y sumar trabajan sobre las filas ya cargadas, como máximo 1000 por conjunto de resultados, y nunca envían nada a la base de datos. Los números se ordenan por valor, el texto ignora mayúsculas y minúsculas y `NULL` siempre va al final. Cada conjunto de resultados conserva su propio orden y filtro hasta la siguiente ejecución.
:::

## Paso 11: Suma un rango de celdas

Vuelve a ejecutar el informe del paso 7. En la cuadrícula:

1. Haz clic en la primera celda de **Revenue** (`82788`).
2. Mantén pulsada **Mayús** y haz clic en la última celda de **Revenue** (`6598.8`). También puedes usar **Mayús** con las flechas.

**Deberías ver** **Recuento 5 · Suma 154768.8 · Prom. 30953.76 · Mín. 6598.8 · Máx. 82788** en la barra que hay sobre la cuadrícula. La suma y el promedio se calculan de forma exacta sobre el texto decimal, no con coma flotante.

![Un rango de celdas numéricas seleccionado y los totales Recuento, Suma, Prom., Mín. y Máx. en la barra sobre la cuadrícula](/screenshots/es/grid-summary.png)

## Paso 12: Copia y exporta

Con el resultado del paso 7 en la cuadrícula:

| Acción | Qué obtienes |
| --- | --- |
| **Ctrl+C** en una celda | El valor exacto de esa celda. |
| **Ctrl+C** en un rango | El rango con los nombres de columna, separado por tabulaciones, listo para pegar en una hoja de cálculo. |
| **Copiar** en la barra de resultados | Toda la tabla actual, respetando el orden y el filtro actuales. |
| **CSV** en la barra de resultados | Un cuadro de diálogo para guardar `Resultados.csv` con todas las filas cargadas, entre comillas. |
| Pestaña **JSON** y después **Copiar JSON** | Las filas cargadas como un arreglo de objetos. |

Abre la pestaña **JSON** para ver el informe en JSON. Los números siguen siendo números y el texto sigue entre comillas.

![La vista JSON de un conjunto de resultados con el botón Copiar JSON](/screenshots/es/json-view.png)

::: info Seguro para hojas de cálculo
**Copiar** y **CSV** escriben `NULL` para los valores nulos y ponen un apóstrofo delante del texto que parece una fórmula, como `=SUM(A1)`, para que la hoja de cálculo muestre el texto y nunca lo evalúe.
:::

## Errores frecuentes

| Síntoma | Causa y solución |
| --- | --- |
| **No hay SQL para ejecutar** en la barra de estado | La pestaña está vacía o la selección solo contiene espacios. Selecciona la instrucción o quita la selección. |
| `SQLite Error 1: 'no such column: "Delivered" - should this be a string literal in single-quotes?'` en **Mensajes** | El valor se escribió con comillas dobles. Usa `'Delivered'`. El mensaje viene de SQLite y aparece en inglés. |
| Solo se ejecutó una parte del script | Había una selección activa. **F5** ejecuta solo la selección. |
| Una vista previa sustituyó tu consulta | Al hacer clic en una tabla se abre o reutiliza una pestaña de vista previa con el nombre de la tabla, nunca tu propia pestaña. Vuelve a tu pestaña en la barra de pestañas. |
| Tus cambios desaparecieron al reconectar | El ejemplo vive en memoria. Al cerrar su sesión se descartan los cambios. |
| `SQLite Error 1: 'near "GO": syntax error'` | El ejemplo envía todo el script a SQLite, que no tiene `GO`. Los separadores de lote funcionan en SQL Server: consulta [Lotes y transacciones](/es/tutorials/batches-transactions). |

## Siguientes pasos

- [Conectarse a LocalDB](/es/tutorials/localdb) para hacer el mismo tipo de informe en SQL Server.
- [Resultados, JSON y mensajes](/es/run/results) describe todos los controles del panel de resultados.
- [Historial de consultas](/es/run/history) vuelve a encontrar las consultas que ejecutaste en este tutorial: pulsa **Ctrl+Shift+H**.
