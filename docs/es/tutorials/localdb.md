---
title: Conectarse a LocalDB
description: Un tutorial para principiantes. Instala SQL Server Express LocalDB, conéctate a (localdb)\MSSQLLocalDB con autenticación de Windows, crea una base de práctica con datos de ejemplo y explórala en el Explorador de objetos.
---

# Conectarse a LocalDB

<Badge type="tip" text="Principiante" /> · 25 minutos

SQL Server Express LocalDB es un motor de SQL Server gratuito y ligero que se inicia cuando hace falta con tu propia cuenta de Windows. Es la forma más sencilla de practicar las funciones de T-SQL que el ejemplo SQLite no tiene: lotes con `GO`, transacciones, planes de ejecución y la protección de Producción.

| | |
| --- | --- |
| **Necesitas** | Windows, SQL Studio y el [runtime de .NET 10](https://dotnet.microsoft.com/download/dotnet/10.0), que requiere el paquete de Windows. |
| **Tendrás** | Una conexión guardada a `(localdb)\MSSQLLocalDB` y una base `SqlStudioPractice` con tres tablas relacionadas que reutilizan los tutoriales siguientes. |
| **Motor** | SQL Server Express LocalDB. |

::: info ¿No usas Windows?
LocalDB solo funciona en Windows. En macOS o Linux, usa cualquier SQL Server de **pruebas** al que puedas llegar, por ejemplo un contenedor de SQL Server. En el paso 3 elige el método de inicio de sesión **SQL Server** en lugar de **Windows** y continúa desde el paso 5.
:::

## Paso 1: Instala LocalDB

Sigue la página [SQL Server Express LocalDB](https://learn.microsoft.com/sql/database-engine/configure-windows/sql-server-express-localdb) de Microsoft. En resumen, puedes instalarlo:

- desde el instalador de SQL Server Express, seleccionando **LocalDB**, o
- desde el Visual Studio Installer, como el componente individual **SQL Server Express LocalDB** o como parte de una carga de trabajo de datos o de desarrollo web.

Después comprueba que existe la instancia predeterminada. Abre una terminal y ejecuta:

```powershell
SqlLocalDB info
SqlLocalDB info MSSQLLocalDB
```

**Deberías ver** `MSSQLLocalDB` en la primera lista. El segundo comando muestra su versión y si está **Running** (en ejecución) o **Stopped** (detenida). Que esté detenida no es problema: se inicia cuando un cliente se conecta.

::: tip Si falta MSSQLLocalDB
Créala e iníciala con `SqlLocalDB create MSSQLLocalDB` y `SqlLocalDB start MSSQLLocalDB`. Consulta la referencia de la [utilidad SqlLocalDB](https://learn.microsoft.com/sql/tools/sqllocaldb-utility) de Microsoft para ver todas las opciones.
:::

## Paso 2: Abre el cuadro de diálogo de conexión

En SQL Studio, haz clic en **Conectar** en la barra de herramientas o elige **Conexión → Conectar a SQL Server…**. El cuadro de diálogo tiene cuatro métodos de inicio de sesión en la parte superior: **Windows**, **SQL Server**, **Microsoft Entra ID** y **Azure SQL**.

## Paso 3: Rellena el formulario

| Campo | Valor |
| --- | --- |
| Método de inicio de sesión | **Windows** |
| **Servidor** | `(localdb)\MSSQLLocalDB` |
| **Base de datos** | Déjalo vacío para usar la base predeterminada de tu inicio de sesión, normalmente `master`. |
| **Confiar en certificado del servidor** | Déjalo sin marcar. |
| **Entorno** | **Ninguno** o **Desarrollo**. |

![El cuadro de diálogo Conectar a SQL Server con sus cuatro métodos de inicio de sesión, los campos del servidor, Confiar en certificado del servidor y la fila Entorno](/screenshots/es/connect-sql.png)

La imagen muestra el método **SQL Server**, que añade **Usuario**, **Contraseña** y **Guardar contraseña**. Con **Windows**, el formulario solo tiene **Servidor** y **Base de datos**, y la pista que aparece debajo dice **Se usará la identidad actual de Windows o Kerberos.** No hace falta usuario ni contraseña: LocalDB se ejecuta con tu propia cuenta de Windows.

Haz clic en **Conectar**.

::: warning Confiar en certificado del servidor
SQL Studio pide una conexión cifrada y valida el certificado del servidor por defecto. **Confiar en certificado del servidor** se salta esa validación. Actívalo solo si la conexión falla con un error de certificado, y solo para una instancia de pruebas local conocida como LocalDB.
:::

## Paso 4: Comprueba la conexión

**Deberías ver**:

- una nueva fila de servidor, `(localdb)\MSSQLLocalDB`, con un icono de servidor verde en el Explorador de objetos;
- el selector de base de datos de la barra de herramientas con la base activa, normalmente `master`;
- una pestaña llamada **Consulta1.sql** que contiene:

  ```sql
  SELECT @@SERVERNAME AS ServerName,
         DB_NAME() AS DatabaseName;
  ```

Esta primera consulta queda lista para que la revises y no se ejecuta sola. Pulsa **F5** para ejecutarla. **Deberías ver** una fila con el nombre de tu instancia de LocalDB y el nombre de la base de datos.

![El Explorador de objetos con la conexión de LocalDB expandida junto a la conexión del ejemplo](/screenshots/es/explorer-connections.png)

SQL Studio guarda el perfil de la conexión en este equipo, así que aparece en la lista la próxima vez que abras la aplicación. Consulta [Conexiones guardadas](/es/connect/saved-connections).

::: details ¿Y si falla?
Abre **Detalles** en el cuadro de diálogo para leer el mensaje del controlador. Causas frecuentes:

| El mensaje contiene | Qué hacer |
| --- | --- |
| `Error relacionado con la red o específico de la instancia` (en inglés, `network-related or instance-specific error`) | El nombre de la instancia es incorrecto o LocalDB no está instalado. Vuelve a ejecutar `SqlLocalDB info` y copia el nombre exacto, incluido `(localdb)\`. |
| `certificado` o `certificate` | Marca **Confiar en certificado del servidor** para esta instancia local y vuelve a conectar. |
| **No se pudo iniciar .NET 10 o superior** | Instala el runtime de .NET 10 y deja la carpeta `driver` junto a `sql-studio.exe`. |

**Copiar error** copia el mensaje completo. Quita la información que te identifique antes de compartirlo.
:::

## Paso 5: Crea una base de práctica

Los tutoriales siguientes usan una base llamada `SqlStudioPractice`. Créala de una de estas dos formas.

**Con el explorador**

1. Haz clic derecho en la fila del servidor o en **Bases de datos** y elige **Nueva base de datos**.
2. El cuadro de diálogo muestra el servidor que va a usar. Escribe `SqlStudioPractice` en **Nombre de la base** y haz clic en **Crear**.

SQL Studio abre una pestaña nueva, ejecuta `CREATE DATABASE` e informa **Base de datos creada · SqlStudioPractice** en **Mensajes**. La lista de bases de datos se actualiza sola.

**Con SQL**

```sql
CREATE DATABASE SqlStudioPractice;
```

Ejecútalo en cualquier pestaña de la conexión de LocalDB y luego elige **Conexión → Actualizar catálogo**.

::: tip ¿Prefieres tablas temporales?
Si solo quieres experimentar unos minutos, sáltate este paso y usa tablas `#temp`, como se muestra en el [paso 9](#paso-9-o-usa-tablas-temporales). Desaparecen al cerrarse la sesión, pero el Explorador de objetos y el autocompletado no las muestran.
:::

## Paso 6: Crea las tablas y los datos de ejemplo

Abre una pestaña nueva en la conexión de LocalDB (**Ctrl+N**), pega este script y pulsa **F5**. Cambia la sesión a la base de práctica y crea tres tablas que reproducen el ejemplo SQLite: 10 clientes, 5 productos y 60 pedidos.

```sql
USE SqlStudioPractice;
GO

CREATE TABLE dbo.Customers (
    CustomerId int           NOT NULL CONSTRAINT PK_Customers PRIMARY KEY,
    Name       nvarchar(100) NOT NULL,
    City       nvarchar(60)  NOT NULL
);

CREATE TABLE dbo.Products (
    ProductId int           NOT NULL CONSTRAINT PK_Products PRIMARY KEY,
    Name      nvarchar(100) NOT NULL,
    Price     decimal(10,2) NOT NULL
);

CREATE TABLE dbo.Orders (
    OrderId    int          NOT NULL CONSTRAINT PK_Orders PRIMARY KEY,
    CustomerId int          NOT NULL CONSTRAINT FK_Orders_Customers REFERENCES dbo.Customers (CustomerId),
    ProductId  int          NOT NULL CONSTRAINT FK_Orders_Products REFERENCES dbo.Products (ProductId),
    Quantity   int          NOT NULL,
    OrderDate  date         NOT NULL,
    Status     nvarchar(20) NOT NULL
);
GO

INSERT INTO dbo.Customers (CustomerId, Name, City) VALUES
    (1, N'Ana Torres', N'Monterrey'),
    (2, N'Luis Herrera', N'Guadalajara'),
    (3, N'Sofía Vargas', N'Puebla'),
    (4, N'Diego Castro', N'Querétaro'),
    (5, N'Valeria Mendoza', N'Mexico City'),
    (6, N'Emilio Ramos', N'Mérida'),
    (7, N'Mariana Silva', N'Toluca'),
    (8, N'Daniel Cruz', N'León'),
    (9, N'Andrea Luna', N'Chihuahua'),
    (10, N'Raúl Flores', N'Tijuana');

INSERT INTO dbo.Products (ProductId, Name, Price) VALUES
    (1, N'Keyboard', 1350.00),
    (2, N'Monitor', 6899.00),
    (3, N'Headphones', 1299.50),
    (4, N'Camera', 2799.00),
    (5, N'Mouse', 549.90);

INSERT INTO dbo.Orders (OrderId, CustomerId, ProductId, Quantity, OrderDate, Status)
SELECT 1084 - n,
       n % 10 + 1,
       (n * 7) % 5 + 1,
       1 + n % 3,
       DATEADD(day, -n, CAST('20261218' AS date)),
       CASE n % 4 WHEN 0 THEN N'Shipped' WHEN 2 THEN N'Pending' ELSE N'Delivered' END
FROM (SELECT TOP (60) ROW_NUMBER() OVER (ORDER BY (SELECT NULL)) - 1 AS n
      FROM sys.all_objects) AS numbers;
```

**Deberías ver** **Consulta completada · 75 filas afectadas** en la barra de estado (10 clientes, 5 productos y 60 pedidos), y el selector de base de datos muestra ahora `SqlStudioPractice`. Como `USE` cambió la base de datos de la sesión, SQL Studio volvió a cargar la lista de objetos.

::: info Una sesión por conexión
Cada conexión tiene una sola sesión. `USE` cambia la base de datos de todas las pestañas de esa conexión, y lo mismo pasa al elegir una base en el selector de la barra de herramientas. Para trabajar con dos bases a la vez, abre una segunda conexión. Consulta [Ejecutar scripts](/es/run/).
:::

::: warning Error frecuente: ejecutar el script dos veces
Una segunda ejecución falla con `There is already an object named 'Customers' in the database.` (el mensaje viene del servidor). No se duplica nada. Para empezar de cero, ejecuta el script de restablecimiento del final de esta página.
:::

## Paso 7: Explora la base en el Explorador de objetos

1. Expande **Bases de datos** y después `SqlStudioPractice`. Expande **Tablas**: verás **Tablas (3)**.
2. Haz clic en la flecha junto a `dbo.Orders`. El árbol muestra sus columnas con sus tipos, marca la clave primaria y lista sus índices y restricciones, entre ellas `FK_Orders_Customers` y `FK_Orders_Products`.
3. Haz clic derecho en `dbo.Orders` para ver qué puedes hacer con un objeto.

![El menú contextual de un objeto con Vista previa de datos, Generar script de tabla y Propiedades](/screenshots/es/object-menu.png)

| Opción del menú | Qué hace |
| --- | --- |
| **Vista previa de datos** | Abre una pestaña de vista previa y ejecuta `SELECT TOP (100) * FROM [dbo].[Orders];`. |
| **Generar script de tabla** | Genera `SELECT TOP (1000)`, `CREATE`, `ALTER`, `DROP`, `DROP AND CREATE`, `INSERT`, `UPDATE` o `DELETE` en una pestaña nueva, en el portapapeles o en un archivo. No se ejecuta nada. |
| **Propiedades** | Abre una consulta de metadatos de solo lectura sobre columnas, índices y restricciones. |

::: tip Después de cambiar el esquema
El Explorador de objetos lee el catálogo al conectarte y cuando cambia la base de datos. Después de un `CREATE TABLE` o un `DROP TABLE` en la misma base, elige **Conexión → Actualizar catálogo**, o haz clic derecho en el servidor y elige **Actualizar**.
:::

## Paso 8: Vista previa de filas

Haz clic en el nombre `dbo.Customers` en el árbol. Se abre una pestaña llamada **Customers.sql** con esta consulta generada y la ejecuta:

```sql
SELECT TOP (100) *
FROM [dbo].[Customers];
```

**Deberías ver** los 10 clientes. Haz clic después en `dbo.Orders`: con el tamaño de vista previa predeterminado de 100 filas, la vista previa muestra los 60 pedidos. Sin `ORDER BY`, SQL Server no garantiza su orden.

Luego prueba una consulta propia en una pestaña nueva:

```sql
SELECT c.City,
       COUNT(*)                  AS Orders,
       SUM(o.Quantity * p.Price) AS Revenue
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
JOIN dbo.Products  AS p ON p.ProductId  = o.ProductId
WHERE o.Status = N'Delivered'
GROUP BY c.City
ORDER BY Revenue DESC, c.City;
```

**Deberías ver** cinco ciudades, con Querétaro primero en `82788.00` y León al final en `6598.80`: las mismas cifras que en [Crear un informe con el ejemplo](/es/tutorials/sample-report), ahora con el tipo `decimal` de SQL Server.

## Paso 9: O usa tablas temporales

Las tablas temporales viven en `tempdb` y pertenecen a la sesión. Todas las pestañas de la conexión pueden verlas, y desaparecen al desconectarte. Úsalas para experimentos rápidos que no deben dejar rastro.

```sql
CREATE TABLE #Scratch (
    Id    int IDENTITY(1,1) PRIMARY KEY,
    Label nvarchar(40) NOT NULL
);

INSERT INTO #Scratch (Label) VALUES (N'first'), (N'second'), (N'third');

SELECT Id, Label FROM #Scratch;
```

Abre una segunda pestaña en la misma conexión y ejecuta `SELECT COUNT(*) FROM #Scratch;`. **Deberías ver** `3`, porque las dos pestañas comparten la sesión.

## Restablecer la base de práctica

Para empezar los tutoriales siguientes desde cero, elimina las tres tablas:

```sql
USE SqlStudioPractice;
GO
DROP TABLE IF EXISTS dbo.Orders;
DROP TABLE IF EXISTS dbo.Products;
DROP TABLE IF EXISTS dbo.Customers;
```

`Orders` va primero porque sus claves externas apuntan a las otras dos tablas. Para eliminar toda la base, ejecuta `USE master;` seguido de `DROP DATABASE SqlStudioPractice;` en la conexión de LocalDB. Si otra conexión sigue usando la base, desconéctala antes.

## Errores frecuentes

| Síntoma | Causa y solución |
| --- | --- |
| Las tablas nuevas no aparecen en el Explorador de objetos | El catálogo se leyó antes de que existieran. Elige **Conexión → Actualizar catálogo**. |
| `Invalid object name 'dbo.Customers'` | La sesión está en otra base de datos. Revisa el selector de base de datos o empieza el script con `USE SqlStudioPractice;`. |
| La primera consulta no se ejecutó al conectar | Es intencionado. En un servidor real, SQL Studio nunca ejecuta SQL hasta que pulsas **F5**, **Ctrl+Enter** o **Ejecutar**. |
| **GO incorrecto en la línea N. Usa GO o GO seguido de un entero positivo.** | Una línea `GO` tiene texto de más. Usa `GO` solo, o `GO` seguido de un número positivo. |
| Una vista previa muestra menos filas de las esperadas | Las vistas previas usan **Consulta → Vista previa de 20 / 100 / 1000 filas**. Escribe tu propio `SELECT` para ver más. |

## Siguientes pasos

- [Escribir joins con autocompletado](/es/tutorials/joins-autocomplete) usa estas tres tablas.
- [Lotes y transacciones](/es/tutorials/batches-transactions) explica `GO`, las tablas temporales y la insignia **Transacción abierta**.
- [Conectarse a un servidor](/es/connect/) cubre todos los métodos de inicio de sesión, incluidos los inicios de sesión SQL y Microsoft Entra ID.
