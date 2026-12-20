---
title: Explorador de objetos
description: Recorre servidores, bases de datos y objetos, previsualiza filas, carga columnas, claves e índices, filtra nombres y actualiza el catálogo en el Explorador de objetos de SQL Studio.
---

# Explorador de objetos

El Explorador de objetos es el árbol que ves a la izquierda de la ventana. Muestra tus conexiones guardadas, las bases de datos de cada servidor y los objetos de la base activa. Desde ahí puedes previsualizar filas con un clic, revisar columnas, claves e índices, abrir propiedades de solo lectura, generar scripts y ejecutar informes del catálogo.

Esta página va de lo básico (expandir un servidor y previsualizar una tabla) a los detalles de cada acción.

**Requisitos previos**

- Tener SQL Studio instalado y abierto. Consulta [Instalación](/es/guide/install).
- Tener al menos una conexión abierta. El **Ejemplo local (SQLite)** que trae la app basta para seguir casi todos los pasos. Consulta [Conectarse a un servidor](/es/connect/).

![El Explorador de objetos con un servidor conectado, sus bases de datos y las carpetas de la base activa](/screenshots/es/explorer-connections.png)

## Las partes del Explorador de objetos

| Parte | Qué hace |
| --- | --- |
| Encabezado | Muestra **Explorador de objetos**, o **Filtro ·** seguido de tu texto mientras hay un filtro activo. El botón de la derecha oculta el panel. **F8** hace lo mismo. |
| **Conectar** | Abre el formulario de conexión. |
| Iconos de la barra | **Desconectar**, **Cancelar ejecución**, **Filtrar objetos**, **Actualizar catálogo**, **Detalles de objetos**, **Monitor de actividad** y **Nueva base de datos** (o **Nueva base de datos Azure**). Pasa el ratón sobre un icono para leer su nombre en la barra de estado. Si el panel es estrecho, se ocultan los iconos que no caben. |
| Árbol | Servidores, la carpeta **Bases de datos**, las bases y las carpetas de objetos. |

El color del icono de un servidor te dice su estado: verde con la sesión abierta, dorado mientras se conecta y gris si está desconectado. Un servidor etiquetado como **Desarrollo**, **Pruebas** o **Producción** muestra una insignia de color al final de su fila, y ahí aparece un candado mientras esa sesión tiene una transacción abierta. Consulta [Etiquetas de entorno](/es/connect/environments) y [Transacciones](/es/run/transactions).

::: tip Cambia el tamaño del panel
Arrastra el divisor entre el Explorador de objetos y el editor para ensanchar o estrechar el árbol. **Ver → Explorador de objetos** (**F8**) lo oculta y lo vuelve a mostrar.
:::

## Expande un servidor y sus bases de datos

1. Haz clic en un servidor para seleccionarlo y expandirlo. Vuelve a hacer clic en el servidor seleccionado para contraerlo. Un **doble clic** en un servidor desconectado lo vuelve a conectar.
2. Expande **Bases de datos**. SQL Studio muestra las bases que están en línea y a las que tu inicio de sesión tiene acceso.
3. Haz clic en una base para convertirla en la base activa de la conexión. SQL Studio cambia la sesión a esa base y carga su catálogo. La base activa es la que muestra sus carpetas.

Todas las pestañas de una conexión comparten una sola sesión, así que también comparten la base activa. El selector de base de datos de la barra de herramientas muestra el mismo valor. Consulta [La interfaz](/es/guide/interface).

::: info Azure SQL Database
En Azure SQL Database una sesión no puede cambiar de base con `USE`, así que la carpeta **Bases de datos** solo muestra la base a la que te conectaste. Para trabajar en otra, abre el selector de base de datos de la barra y elige **Abrir otra base de datos…**, que abre un formulario de conexión nuevo con el mismo servidor y el mismo inicio de sesión. Consulta [Azure SQL y Entra ID](/es/connect/azure).
:::

### Las carpetas de una base de datos

Bajo la base activa, SQL Studio agrupa en carpetas los objetos de usuario (los que no vienen de fábrica con SQL Server). Una carpeta con objetos muestra cuántos tiene entre paréntesis, por ejemplo **Tablas (12)**.

| Carpeta | Contenido |
| --- | --- |
| **Diagramas de base de datos** | Los informes **Diagramas guardados** y **Claves externas**. |
| **Tablas** | Tablas de usuario. |
| **Vistas** | Vistas de usuario. |
| **Recursos externos** | Los informes **Orígenes de datos externos** y **Tablas externas**. |
| **Sinónimos** | Sinónimos. |
| **Programación** | **Procedimientos**, **Funciones**, **Secuencias**, **Desencadenadores** y **Tipos** (con el informe **Tipos definidos por el usuario**). |
| **Query Store** | Los informes **Opciones de Query Store** y **Consultas más lentas**. |
| **Eventos extendidos** | El informe **Sesiones de eventos**. |
| **XEvent Profiler** | Los informes **Eventos recientes en memoria** y **Destinos de sesiones activas**. |
| **Almacenamiento** | Los informes **Archivos de datos** y **Esquemas de partición**. |
| **Seguridad** | Los informes **Usuarios**, **Roles**, **Esquemas** y **Permisos**. |

Cada objeto aparece como `esquema.nombre`. Los informes se explican en [Informes del explorador](/es/explore/reports).

::: info El ejemplo SQLite
El ejemplo local solo muestra **Tablas** y **Vistas**, porque SQLite no tiene esquemas, procedimientos ni catálogo de servidor. Su único esquema es `main`.
:::

## Previsualiza filas con un clic

Haz clic en el nombre de una tabla o vista. SQL Studio abre una pestaña con el nombre del objeto, escribe un `SELECT` para él y lo ejecuta en el acto. El panel de resultados se abre con las filas.

```sql
SELECT TOP (100) *
FROM [dbo].[Customers];
```

En el ejemplo SQLite, el mismo clic escribe en su lugar `SELECT * … LIMIT 100;`.

1. Elige cuántas filas carga una vista previa en **Consulta**: **Vista previa de 20 filas**, **Vista previa de 100 filas** (la opción predeterminada) o **Vista previa de 1000 filas**. La elección se guarda y se aplica a la siguiente vista previa.
2. Vuelve a hacer clic en el mismo objeto para actualizar su vista previa. SQL Studio reutiliza la pestaña del objeto en vez de abrir otra.
3. Si quieres, edita el SQL generado y pulsa **F5**. La pestaña editada sigue siendo tuya: SQL Studio la conserva y solo ejecuta tu texto cuando se lo pides.

Solo el `SELECT` generado se ejecuta automáticamente. SQL Studio nunca ejecuta una selección ni un script tuyo como parte de una vista previa.

::: tip Si la conexión está ocupada
Una conexión ejecuta una sola operación a la vez. Si haces clic en un objeto mientras corre una consulta, SQL Studio espera y luego carga el último objeto que tocaste. Un clic nuevo puede cancelar una vista previa automática anterior que aún se está cargando, pero nunca cancela un script que iniciaste tú.
:::

### Qué hacen los demás objetos al hacer clic

| Haces clic en | SQL Studio |
| --- | --- |
| Una tabla o vista | Abre y ejecuta una vista previa, como arriba. |
| Un procedimiento almacenado | Abre una pestaña con `-- Revisar los parámetros antes de ejecutar` y una línea `EXEC` para el procedimiento. No se ejecuta nada hasta que pulses **F5**. |
| Una función, sinónimo, secuencia o desencadenador | Abre sus **Propiedades**. |
| Un informe | Abre el informe en una pestaña nueva y lo ejecuta. Consulta [Informes del explorador](/es/explore/reports). |

En un procedimiento, añade los parámetros que necesita antes de ejecutarlo:

```sql
-- Revisar los parámetros antes de ejecutar
EXEC [dbo].[GetCustomerOrders] @CustomerId = 42;
```

## Carga columnas, claves e índices

Las tablas y vistas tienen una flecha a la izquierda del nombre. Haz clic en la flecha, no en el nombre, para cargar debajo los miembros del objeto sin ejecutar una vista previa. La barra de estado llama a esa flecha **Columnas, claves e índices**.

- Primero van las columnas, en el orden de la tabla, como `nombre · tipo de dato`. Las columnas de la clave primaria llevan un candado.
- Después vienen los índices y las restricciones como `nombre · tipo`, por ejemplo `PK_Customers · CLUSTERED`.

Haz clic de nuevo en la flecha para contraer la lista. Solo puede haber un objeto expandido a la vez. Si haces clic en un miembro, se abren las **Propiedades** del objeto.

La consulta es de metadatos, de solo lectura y con SQL fijo. En SQL Server lee `sys.columns`, `sys.indexes` y `sys.objects`. En el ejemplo lee `pragma_table_xinfo`.

## Haz clic derecho en un objeto

Haz clic derecho en una tabla o vista para abrir su menú:

| Opción | Qué hace |
| --- | --- |
| **Vista previa de datos** | La misma vista previa que un clic en su nombre. |
| **Generar script de tabla** / **Generar script de vista** | Genera un script para que lo revises. Consulta [Generar scripts](/es/explore/scripting). |
| **Propiedades** | Abre una consulta de metadatos de solo lectura. |

Los demás objetos (procedimientos, funciones, etc.) solo ofrecen **Propiedades**.

![El menú contextual de una tabla en el Explorador de objetos](/screenshots/es/object-menu.png)

### Propiedades

**Propiedades** abre una pestaña nueva con el nombre del objeto y una consulta de metadatos que SQL Studio ejecuta en el acto. La consulta solo lee vistas de catálogo, así que puedes volver a ejecutarla con **F5** o copiarla.

Para una tabla o vista, la consulta devuelve tres conjuntos de resultados. Usa las flechas junto a **Resultados** para pasar de uno a otro:

1. Las columnas: `column_id`, `name`, `data_type`, `max_length`, `precision`, `scale`, `is_nullable`, `is_identity` e `is_computed`.
2. Los índices: `name`, `type_desc`, `is_unique` e `is_primary_key`.
3. Los objetos que le pertenecen, como restricciones y desencadenadores: `name` y `type_desc`.

Esta es la consulta para una tabla llamada `dbo.Orders`:

```sql
DECLARE @id int = OBJECT_ID(N'[dbo].[Orders]');
SELECT column_id, name, TYPE_NAME(user_type_id) AS data_type, max_length, precision, scale,
       is_nullable, is_identity, is_computed
FROM sys.columns WHERE object_id = @id ORDER BY column_id;
SELECT name, type_desc, is_unique, is_primary_key FROM sys.indexes WHERE object_id = @id;
SELECT name, type_desc FROM sys.objects WHERE parent_object_id = @id;
```

Para un procedimiento, función, sinónimo, secuencia o desencadenador, **Propiedades** devuelve una fila con `name`, `type_desc`, `create_date`, `modify_date` y `definition`:

```sql
SELECT name, type_desc, create_date, modify_date, OBJECT_DEFINITION(object_id) AS definition
FROM sys.objects WHERE object_id = OBJECT_ID(N'[dbo].[GetCustomerOrders]');
```

::: info Por qué una definición puede ser NULL
SQL Server solo devuelve el código de un módulo a quien puede verlo, por ejemplo con `VIEW DEFINITION` sobre el objeto. Sin ese permiso, o si el módulo está cifrado, `definition` vale `NULL`.
:::

En el ejemplo, **Propiedades** ejecuta `SELECT * FROM pragma_table_xinfo('Orders');`.

## Filtra los nombres de los objetos

Una base grande puede tener miles de objetos. Filtra el árbol para encontrar los que necesitas.

1. Haz clic en el icono del embudo (**Filtrar objetos**) de la barra del Explorador de objetos, o haz clic derecho en el servidor, en **Bases de datos** o en una base y elige **Filtrar objetos…**.
2. Escribe parte de un nombre en **El esquema o nombre contiene** y elige **Aplicar**.
3. SQL Studio deja los objetos cuyo `esquema.nombre` contiene tu texto, sin distinguir mayúsculas de minúsculas, y abre todas las carpetas con alguna coincidencia. El encabezado muestra **Filtro ·** y tu texto, y el embudo se pone azul.

| Filtro | Coincide con |
| --- | --- |
| `order` | `dbo.Orders`, `sales.OrderLines`, `dbo.usp_ReorderStock` |
| `sales.` | Todos los objetos del esquema `sales` |
| `dbo.cust` | `dbo.Customers`, `dbo.CustomerNotes` |

Para quitar el filtro, haz clic derecho y elige **Quitar filtro**, o aplica un filtro vacío ("Deja el campo vacío para ver todos los objetos."). Las carpetas vuelven al estado que tenían antes de filtrar.

::: tip El filtro se aplica en tu equipo
El filtro trabaja sobre el catálogo que SQL Studio ya cargó. No envía nada al servidor.
:::

## Actualiza el catálogo

SQL Studio carga el catálogo al abrir una conexión y al cambiar de base de datos. No se entera de los objetos que un script u otra persona crean o eliminan después. Actualízalo tras un cambio de esquema:

- **Conexión → Actualizar catálogo**,
- el icono **Actualizar catálogo** de la barra del Explorador de objetos, o
- haz clic derecho en el servidor o en una base y elige **Actualizar**.

La actualización vuelve a cargar la lista de bases y la lista de objetos de la base activa. Además contrae las columnas que tengas expandidas y olvida las listas de columnas que cargó el [autocompletado](/es/editor/autocomplete), así que se vuelven a leer cuando hacen falta.

```sql
CREATE TABLE dbo.Invoices (
    InvoiceId int IDENTITY(1, 1) PRIMARY KEY,
    CustomerId int NOT NULL,
    Total decimal(12, 2) NOT NULL
);
-- Después: Conexión → Actualizar catálogo. dbo.Invoices aparece en Tablas.
```

## Haz clic derecho en un servidor o una base de datos

| Opción | Dónde | Qué hace |
| --- | --- | --- |
| **Nueva consulta** | Servidor, **Bases de datos**, base | Abre un editor vacío. En una base distinta de la activa, SQL Studio cambia primero de base y solo abre la pestaña si el cambio sale bien. |
| **Nueva base de datos** / **Nueva base de datos Azure** | Servidor, **Bases de datos**, base | Crea una base de datos. Consulta [Crear bases de datos](/es/explore/databases). |
| **Actualizar** | Servidor o base conectados | Actualiza el catálogo. |
| **Filtrar objetos…** / **Quitar filtro** | Servidor o base conectados | Filtra el árbol o quita el filtro. |
| **Desconectar** / **Conectar** | Servidor | Cierra o vuelve a abrir la sesión. El perfil y las pestañas se conservan. |
| **Entorno** | Servidor | Etiqueta la conexión como **Desarrollo**, **Pruebas** o **Producción**. |
| **Eliminar conexión…** | Servidor | Borra el perfil local, su contraseña SQL guardada y sus pestañas, tras confirmarlo. |

Consulta [Conexiones guardadas](/es/connect/saved-connections) para saber más de **Desconectar** y **Eliminar conexión…**.

## Solución de problemas

| Problema | Qué revisar |
| --- | --- |
| No aparece una tabla que acabas de crear | Ejecuta **Conexión → Actualizar catálogo**. |
| Falta una base en **Bases de datos** | SQL Studio muestra las bases que están en línea y a las que tu inicio de sesión tiene acceso. En Azure SQL Database solo aparece la base conectada; usa **Abrir otra base de datos…**. |
| Faltan objetos que esperabas ver | Las vistas de catálogo solo muestran los objetos de los que eres dueño o sobre los que tienes algún permiso. Pide el permiso que necesites, como `VIEW DEFINITION`. |
| Un clic no hace nada | Puede que la conexión esté ocupada. Espera a que termine la consulta en curso o pulsa **Esc** para cancelarla. |
| No ves los iconos de la barra | El panel es demasiado estrecho. Arrastra el divisor para ensancharlo. |
| **Monitor de actividad** y **Nueva base de datos** aparecen en gris | No están disponibles en el ejemplo SQLite y esperan mientras la conexión está ocupada. |

## Siguientes pasos

- [Genera scripts](/es/explore/scripting) de objetos como `CREATE`, `ALTER`, `SELECT` o plantillas DML.
- Lee los [Informes del explorador](/es/explore/reports) y los permisos que necesitan.
- [Crea bases de datos](/es/explore/databases) en SQL Server y Azure SQL.
- Aprende a leer [conjuntos de resultados y mensajes](/es/run/results).
