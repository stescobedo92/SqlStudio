---
title: Tu primera consulta
description: Aprende SQL Studio con el ejemplo SQLite integrado, desde un SELECT de una tabla hasta joins, varios conjuntos de resultados y los mensajes.
---

# Tu primera consulta

El ejemplo local es una base de datos SQLite en memoria con 60 ventas ficticias. No necesita servidor, así que es la forma más rápida de aprender cómo SQL Studio ejecuta un script y muestra sus resultados. Todas las consultas de esta página funcionan tal cual en el ejemplo.

**Lo que aprenderás**

- Qué contiene el ejemplo.
- Cómo ejecutar el script completo o solo la parte seleccionada.
- Cómo filtrar, ordenar, agrupar y combinar tablas.
- Cómo muestra SQL Studio varios conjuntos de resultados y cómo leer **Mensajes**.

## 1. Abre el ejemplo

Inicia SQL Studio. El Explorador de objetos muestra **Ejemplo local (SQLite)** con sus carpetas **Tablas** y **Vistas** abiertas. La primera pestaña, `Sales.sql`, contiene esta consulta, y SQL Studio la ejecuta en cuanto se conecta el ejemplo:

```sql
-- Recent sales by customer
SELECT OrderID, Customer, City, Product,
       OrderDate, Status, Total
FROM Sales
ORDER BY OrderID DESC;
```

![El ejemplo local en SQL Studio: la pestaña Sales.sql con la consulta de ventas recientes y 60 filas en la cuadrícula](/screenshots/es/overview.png)

La barra de estado, abajo, muestra el resultado, el tiempo en milisegundos y el número de filas: **60 filas**.

::: tip Falta el ejemplo
Si eliminaste la conexión de ejemplo, elige **Conexión → Abrir ejemplo local** para recuperarla.
:::

## 2. Conoce los datos

El ejemplo tiene tres tablas y una vista. Los nombres de tablas y columnas están en inglés.

| Objeto | Columnas | Filas |
| --- | --- | --- |
| `Customers` (tabla de clientes) | `Id`, `Name`, `City` | 10 |
| `Products` (tabla de productos) | `Id`, `Product`, `Price` | 5 |
| `Orders` (tabla de pedidos) | `Id`, `CustomerId`, `ProductId`, `Quantity`, `OrderDate`, `Status` | 60 |
| `Sales` (vista de ventas) | `OrderID`, `Customer`, `City`, `Product`, `OrderDate`, `Status`, `Total` | 60 |

`Orders.CustomerId` hace referencia a `Customers.Id` y `Orders.ProductId` a `Products.Id`. `Sales` combina las tres tablas y calcula `Total` como cantidad por precio. Las fechas de pedido van del 2026-10-20 al 2026-12-18 y se guardan como texto `AAAA-MM-DD`. `Status` vale `Delivered` (entregado), `Shipped` (enviado) o `Pending` (pendiente).

::: info Sintaxis de SQLite
El ejemplo ejecuta SQLite, no T-SQL. Usa `LIMIT` en lugar de `TOP` y `strftime` en lugar de `DATEPART`. Todo lo que aprendas sobre el editor y los resultados funciona igual en SQL Server.
:::

## 3. Consulta una tabla

Abre una pestaña nueva con **Nueva consulta** en la barra de herramientas o con **Ctrl+N**. Escribe esta consulta y pulsa **F5**:

```sql
SELECT * FROM Customers;
```

La cuadrícula muestra diez clientes. La columna `#` numera las filas en el orden en que llegaron.

| Id | Name | City |
| --- | --- | --- |
| 1 | Ana Torres | Monterrey |
| 2 | Luis Herrera | Guadalajara |
| 3 | Sofía Vargas | Puebla |
| … | … | … |
| 10 | Raúl Flores | Tijuana |

**F5**, **Ctrl+Enter** y el botón **Ejecutar** hacen lo mismo: ejecutan la selección si la hay y, si no, el script completo.

## 4. Filtra y ordena

Añade una cláusula `WHERE` para quedarte con algunas filas y `ORDER BY` para ordenarlas en la base de datos:

```sql
SELECT OrderID, Customer, Product, Total
FROM Sales
WHERE Status = 'Pending' AND Total > 5000
ORDER BY Total DESC;
```

| OrderID | Customer | Product | Total |
| --- | --- | --- | --- |
| 1046 | Andrea Luna | Monitor | 20697 |
| 1026 | Andrea Luna | Monitor | 13798 |
| 1070 | Valeria Mendoza | Camera | 8397 |
| 1066 | Andrea Luna | Monitor | 6899 |
| 1050 | Valeria Mendoza | Camera | 5598 |

Las fechas son texto con forma `AAAA-MM-DD`, así que se comparan y ordenan bien como cadenas:

```sql
SELECT Id, OrderDate, Status
FROM Orders
WHERE OrderDate >= '2026-12-10'
ORDER BY OrderDate DESC;
```

Devuelve nueve pedidos, desde el 1084 del 2026-12-18 hasta el 1076 del 2026-12-10.

::: tip Consejo
También puedes hacer clic en el encabezado de una columna de la cuadrícula para ordenar las filas ya cargadas sin volver a ejecutar la consulta. Consulta [Trabajar con resultados](/es/run/results).
:::

## 5. Agrupa y resume

Esta es la consulta del README. Cuenta los pedidos de cada ciudad y suma sus totales:

```sql
SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY City
ORDER BY Revenue DESC;
```

| City | Orders | Revenue |
| --- | --- | --- |
| Querétaro | 6 | 82788 |
| Chihuahua | 6 | 82788 |
| Tijuana | 6 | 33588 |
| Mexico City | 6 | 33588 |
| Mérida | 6 | 16200 |
| Monterrey | 6 | 16200 |
| Toluca | 6 | 15594 |
| Guadalajara | 6 | 15594 |
| Puebla | 6 | 6598.8 |
| León | 6 | 6598.8 |

![La consulta del README en una pestaña nueva, con diez ciudades, sus pedidos e ingresos en la cuadrícula](/screenshots/es/sample-query.png)

Las ciudades con los mismos ingresos pueden salir en cualquier orden. Añade una segunda clave de orden, como `ORDER BY Revenue DESC, City`, cuando el orden importe.

Agrupa por mes con `strftime`:

```sql
SELECT strftime('%Y-%m', OrderDate) AS Month,
       COUNT(*) AS Orders,
       ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY Month
ORDER BY Month;
```

| Month | Orders | Revenue |
| --- | --- | --- |
| 2026-10 | 12 | 71785.7 |
| 2026-11 | 30 | 154768.8 |
| 2026-12 | 18 | 82983.1 |

## 6. Combina tablas

La vista `Sales` oculta los joins. Escríbelos tú para ver cómo se relacionan las tablas:

```sql
SELECT o.Id, c.Name, p.Product, o.Quantity, o.OrderDate
FROM Orders AS o
JOIN Customers AS c ON c.Id = o.CustomerId
JOIN Products AS p ON p.Id = o.ProductId
WHERE c.City = 'Monterrey'
ORDER BY o.OrderDate DESC;
```

| Id | Name | Product | Quantity | OrderDate |
| --- | --- | --- | --- | --- |
| 1084 | Ana Torres | Keyboard | 1 | 2026-12-18 |
| 1074 | Ana Torres | Keyboard | 2 | 2026-12-08 |
| 1064 | Ana Torres | Keyboard | 3 | 2026-11-28 |
| 1054 | Ana Torres | Keyboard | 1 | 2026-11-18 |
| 1044 | Ana Torres | Keyboard | 2 | 2026-11-08 |
| 1034 | Ana Torres | Keyboard | 3 | 2026-10-29 |

Mientras escribes `c.` o `p.`, SQL Studio sugiere las columnas de la tabla que hay detrás de cada alias. Consulta [Autocompletado](/es/editor/autocomplete).

Combina un join con agrupación y `HAVING`:

```sql
SELECT p.Product,
       SUM(o.Quantity) AS Units,
       ROUND(SUM(o.Quantity * p.Price), 2) AS Revenue
FROM Orders AS o
JOIN Products AS p ON p.Id = o.ProductId
GROUP BY p.Product
HAVING SUM(o.Quantity) > 0
ORDER BY Revenue DESC;
```

| Product | Units | Revenue |
| --- | --- | --- |
| Monitor | 24 | 165576 |
| Camera | 24 | 67176 |
| Keyboard | 24 | 32400 |
| Headphones | 24 | 31188 |
| Mouse | 24 | 13197.6 |

## 7. Ejecuta varias instrucciones

Un script puede contener varias instrucciones. Cada `SELECT` se convierte en su propio conjunto de resultados:

```sql
SELECT COUNT(*) AS Customers FROM Customers;

SELECT Product, Price FROM Products ORDER BY Price DESC;

SELECT Status, COUNT(*) AS Orders
FROM Orders
GROUP BY Status
ORDER BY Orders DESC;
```

Pulsa **F5**. El panel de resultados muestra **1/3** junto a las pestañas. Usa las flechas de los lados para moverte entre los tres conjuntos de resultados.

![El panel de resultados con tres conjuntos de resultados y las flechas para moverse entre ellos](/screenshots/es/results-sets.png)

Para ejecutar una sola instrucción, selecciónala con el ratón o con **Mayús** y las flechas, y pulsa **F5**. Solo se ejecuta el texto seleccionado.

::: warning GO en el ejemplo
En SQL Server, una línea con `GO` separa lotes. El ejemplo envía el script completo a SQLite de una vez, y SQLite no conoce `GO`. Separa las instrucciones del ejemplo con punto y coma. Consulta [Conceptos básicos del editor](/es/editor/#lotes-con-go).
:::

## 8. Cambia datos y lee los mensajes

El ejemplo vive en memoria, así que puedes cambiarlo sin riesgo:

```sql
UPDATE Orders
SET Status = 'Delivered'
WHERE Status = 'Pending';
```

Esta instrucción no devuelve filas, así que SQL Studio abre la pestaña **Mensajes**. Termina con **Consulta completada · 15 filas afectadas**, y la barra de estado muestra la misma línea.

Ahora comete un error a propósito:

```sql
SELECT Nme FROM Customers;
```

La barra de estado se vuelve roja y **Mensajes** muestra el error de SQLite, que nombra la columna desconocida `Nme`.

En SQL Server, **Mensajes** también recoge la salida de `PRINT` y otros mensajes informativos, y un error puede ofrecer **Ir a la línea**. Consulta [Ejecutar consultas](/es/run/).

::: tip Restablecer el ejemplo
Tus cambios duran hasta que se cierra la sesión del ejemplo. Para volver a los datos originales, haz clic derecho en **Ejemplo local (SQLite)**, elige **Desconectar** y después haz doble clic para conectarte de nuevo.
:::

## Solución de problemas

| Síntoma | Causa y solución |
| --- | --- |
| **No hay SQL para ejecutar** en la barra de estado | El editor o la selección están vacíos. Escribe una consulta o quita la selección. |
| Un error que menciona `GO` o `TOP` | El ejemplo usa sintaxis de SQLite. Usa punto y coma y `LIMIT`. |
| **Ejecutar** aparece en gris | La conexión está ocupada o desconectada. Espera, pulsa **Esc** para cancelar o haz doble clic en la conexión para reconectar. |

## Siguientes pasos

- [Recorre la interfaz](/es/guide/interface).
- [Conéctate a SQL Server](/es/connect/) para ejecutar T-SQL.
- Aprende más sobre [ejecutar consultas](/es/run/) y [trabajar con resultados](/es/run/results).
