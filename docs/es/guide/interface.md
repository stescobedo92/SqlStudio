---
title: La interfaz
description: Recorrido por los menús, la barra de herramientas, el Explorador de objetos, las pestañas, el editor, el panel de resultados y la barra de estado de SQL Studio, con temas, idioma y opciones de diseño.
---

# La interfaz

Esta página recorre la ventana de SQL Studio de arriba abajo. Cada parte enlaza a la página que la explica en detalle.

![La ventana de SQL Studio: barra de título y menús, barra de herramientas, Explorador de objetos a la izquierda, pestañas y editor en el centro, panel de resultados debajo y barra de estado abajo](/screenshots/es/overview.png)

| Área | Dónde | Qué hace |
| --- | --- | --- |
| Barra de título y menús | Arriba | **Archivo**, **Editar**, **Ver**, **Consulta**, **Git**, **Conexión** y **Ayuda** |
| Barra de herramientas | Bajo los menús | Conectar, pestaña nueva, abrir y guardar, selector de base de datos, **Ejecutar**, cancelar, botones de diseño y **Chat IA** |
| Explorador de objetos | Izquierda | Conexiones guardadas, sus bases de datos y objetos |
| Pestañas y editor | Centro | Uno o varios scripts de la conexión seleccionada |
| Panel de resultados | Bajo el editor | **Resultados**, **JSON**, **Mensajes** y **Plan** |
| Panel lateral | Derecha, cuando está abierto | El chat de IA o el repositorio Git |
| Barra de estado | Abajo | Resultado de la última operación, distintivos de entorno y de transacción, repositorio, posición del cursor, tiempo y número de filas |

## Menús

| Menú | Elementos principales |
| --- | --- |
| **Archivo** | **Nueva consulta** (Ctrl+N), **Abrir archivo SQL…** (Ctrl+O), **Guardar como…** (Ctrl+S), **Cerrar pestaña** (Ctrl+W), **Salir** |
| **Editar** | **Deshacer**, **Rehacer**, **Cortar**, **Copiar**, **Pegar**, **Seleccionar todo**, **Buscar…** (Ctrl+F), **Reemplazar…** (Ctrl+H), **Ir a la línea…** (Ctrl+G), **Comentar líneas** (Ctrl+/), **Formatear SQL** (Ctrl+Shift+F), **Insertar fragmento…** (Ctrl+J), **Guardar selección como fragmento…** |
| **Ver** | **Paleta de comandos…** (Ctrl+Shift+P), **Chat de IA**, **Repositorio Git**, **Detalles de objetos**, **Monitor de actividad**, **Explorador de objetos** (F8), **Panel de resultados** (Ctrl+R), **Resultados**, **JSON**, **Mensajes**, **Plan**, **Tema claro**, **Tema oscuro**, **English**, **Español** |
| **Consulta** | **Ejecutar** (F5), **Cancelar ejecución** (Esc), **Mostrar plan estimado** (Ctrl+L), **Incluir plan real** (Ctrl+M), **Estadísticas de E/S y tiempo**, **Limitar SELECT \* simple**, **Copiar resultados**, **Exportar a CSV…**, **Historial…** (Ctrl+Shift+H), **Guardar historial de consultas**, **Vista previa de 20 filas**, **Vista previa de 100 filas**, **Vista previa de 1000 filas** |
| **Git** | **Seleccionar repositorio…**, **Clonar repositorio…**, **Crear repositorio Git…**, **Archivos SQL**, **Conectar remoto…**, **Actualizar estado**, **Confirmar script actual…**, **Pull (fast-forward)…**, **Push…**, **Cerrar repositorio** |
| **Conexión** | **Conectar a SQL Server…**, **Actualizar catálogo**, **Desconectar** o **Reconectar**, **Eliminar conexión…**, **Abrir ejemplo local** |
| **Ayuda** | **Acerca de SQL Studio**, que muestra la versión |

Una marca junto a un elemento indica que la opción está activada. Los elementos que no se aplican en ese momento aparecen en gris. Para ver todos los elementos, consulta la [referencia de menús](/es/reference/menus). Para encontrar un comando sin abrir los menús, pulsa **Ctrl+Shift+P** y usa la [paleta de comandos](/es/editor/palette).

::: tip macOS
En un Mac, **⌘** funciona allí donde esta guía dice **Ctrl**, por ejemplo **⌘F** para buscar.
:::

## Barra de herramientas

| Control | Qué hace |
| --- | --- |
| **Conectar** | Abre el formulario de conexión. Consulta [Conectar a SQL Server](/es/connect/). |
| **Nueva consulta** | Abre una pestaña vacía en la conexión seleccionada (Ctrl+N). |
| Icono de carpeta | Abre un script SQL en UTF-8 de hasta 4 MiB en una pestaña nueva (Ctrl+O). |
| Icono de disco | Guarda el script actual con un cuadro de diálogo (Ctrl+S). |
| Selector de base de datos | Muestra la base de datos activa. Ábrelo para cambiar a otra base del mismo servidor. En Azure SQL Database ofrece **Abrir otra base de datos…**. |
| **Ejecutar F5** | Ejecuta la selección o el script completo. Aparece en gris mientras la conexión está ocupada o cerrada. |
| Icono cuadrado | Cancela la operación en curso. Se pone rojo mientras algo se ejecuta. |
| Iconos de panel | Muestran u ocultan el Explorador de objetos (F8) y el panel de resultados (Ctrl+R). |
| **Chat IA** | Abre el asistente en el panel lateral. Consulta [Asistente de IA](/es/ai/). |
| Etiqueta de conexión | El servidor y el método de inicio de sesión de la conexión seleccionada, con un punto verde mientras está conectada y gris cuando no. |

Si la ventana es estrecha, la barra conserva los iconos y oculta algunas etiquetas.

## Explorador de objetos

El Explorador de objetos muestra tus conexiones guardadas. Dentro de cada conexión encontrarás **Bases de datos** y, dentro de cada base, carpetas como **Tablas**, **Vistas**, **Programación**, **Sinónimos**, **Almacenamiento** y **Seguridad**. Los nombres de las carpetas indican cuántos objetos contienen, como **Tablas (3)**.

| Acción | Resultado |
| --- | --- |
| Clic en un servidor | Selecciona su conexión. Las pestañas y la barra de herramientas cambian a ella. |
| Doble clic en un servidor desconectado | Lo vuelve a conectar. |
| Clic en una tabla o vista | Previsualiza sus filas en una pestaña. |
| Clic en la flecha junto a una tabla o vista | Carga sus columnas, claves e índices. |
| Clic derecho en un servidor, en **Bases de datos** o en una base | **Nueva consulta**, **Nueva base de datos**, **Actualizar**, **Filtrar objetos…**. En un servidor o en **Bases de datos**, además **Desconectar** o **Conectar**, **Entorno** y **Eliminar conexión…** |
| Clic derecho en una tabla o vista | **Vista previa de datos**, **Generar script de tabla** o **Generar script de vista**, **Propiedades** |

Los botones de la parte superior del explorador son **Conectar**, desconectar, cancelar, filtrar, actualizar, **Detalles de objetos**, **Monitor de actividad** y nueva base de datos. La fila de un servidor muestra su [etiqueta de entorno](/es/connect/environments) como una píldora de color y un candado mientras hay una [transacción abierta](/es/run/transactions).

Para todo lo que puede hacer el explorador, consulta [Explorar bases de datos](/es/explore/).

## Pestañas de consulta

Cada conexión tiene sus propias pestañas. Todas las pestañas de una conexión comparten una sesión, así que comparten la base de datos activa, las tablas temporales y cualquier transacción abierta.

- **+** después de la última pestaña abre una nueva. La flecha de la derecha lista todas las pestañas cuando no caben.
- Un asterisco tras el nombre, como en `Consulta2.sql *`, indica cambios sin guardar. Al cerrar esa pestaña se te pregunta antes de descartarlos.
- Una pestaña de vista previa muestra el nombre del objeto, como `dbo.Orders`, con un icono de tabla o de vista.
- En una conexión etiquetada como Desarrollo, Pruebas o Producción, una línea verde, ámbar o roja recorre la parte inferior de cada pestaña.
- **Ctrl+Tab** pasa a la pestaña siguiente y **Ctrl+W** cierra la actual.

## Editor

El editor muestra números de línea, resalta la línea actual y colorea palabras clave, funciones, números, cadenas y comentarios. La barra de búsqueda se abre sobre su esquina superior derecha. Consulta [Conceptos básicos del editor](/es/editor/).

## Panel de resultados

| Pestaña | Muestra |
| --- | --- |
| **Resultados** | La cuadrícula del conjunto de resultados actual, con un cuadro de filtro, el número de filas cargadas y un resumen de las celdas seleccionadas. **Copiar** y **CSV** están a la derecha. |
| **JSON** | El conjunto de resultados actual como un arreglo JSON, con **Copiar JSON**. Aparece en cuanto una consulta devolvió una cuadrícula. |
| **Mensajes** | Mensajes del servidor, errores y la línea de estado final. Ofrece **Ir a la línea** ante un error de SQL Server. |
| **Plan** | Planes de ejecución: estimado con Ctrl+L, real con Ctrl+M. Consulta [Planes de ejecución](/es/performance/plans). |

Con varios conjuntos de resultados aparecen flechas y un contador como **2/3** junto a las pestañas. Si las columnas no caben, unas flechas junto a **Copiar** te mueven entre ellas. Consulta [Trabajar con resultados](/es/run/results).

## Barra de estado

De izquierda a derecha, la barra de estado muestra:

| Elemento | Ejemplo |
| --- | --- |
| Icono de estado | Una marca de verificación, un reloj durante la ejecución, una X tras un error o un cuadrado tras una cancelación |
| Distintivo de entorno | **PRODUCCIÓN** en rojo, **PRUEBAS** en ámbar o **DESARROLLO** en verde |
| Distintivo de transacción | **Transacción abierta**, o **Transacciones abiertas (2)** si están anidadas. Haz clic para confirmar o revertir. |
| Texto de estado | **Listo**, **Ejecutando consulta…**, **Consulta ejecutada correctamente** o una ayuda sobre el control que está bajo el ratón |
| Repositorio | **Seleccionar repositorio**, o la carpeta y la rama del repositorio Git abierto |
| Cursor | **Lín. 12    Col. 5** |
| Tiempo | Duración de la última operación, como **38 ms** |
| Filas | Filas del conjunto de resultados actual, como **60 filas**, **1000 filas (límite)** o **16 filas…** mientras llegan más |

La barra se vuelve roja tras un error. Mientras pasas el ratón por un botón, indica lo que hace.

## Temas e idioma

Abre **Ver** y elige:

- **Tema claro** o **Tema oscuro**.
- **English** o **Español**.

El inglés y el tema claro son los valores predeterminados. Ambas opciones se conservan entre sesiones. Cambiar de idioma mantiene tal cual tu texto SQL, los datos de los resultados y los nombres de los objetos de la base de datos.

![SQL Studio con el tema oscuro mostrando la misma consulta y sus resultados](/screenshots/es/overview-dark.png)

## Cambiar el tamaño y ocultar paneles

- Arrastra el divisor entre el Explorador de objetos y el editor para cambiar el ancho del explorador.
- Arrastra el divisor entre el editor y los resultados para repartir la altura.
- Arrastra el borde izquierdo del panel lateral para cambiar su ancho.
- Pulsa **F8** para ocultar o mostrar el Explorador de objetos, y **Ctrl+R** para ocultar o mostrar el panel de resultados. Los iconos de panel de la barra de herramientas y el menú **Ver** hacen lo mismo.

Al ejecutar una consulta vuelve a aparecer el panel de resultados si estaba oculto. Los tamaños y la visibilidad de los paneles valen para la sesión actual.

## Foco del teclado

Al hacer clic en la cuadrícula, la vista JSON o la pestaña **Plan**, estas reciben el teclado: las flechas recorren celdas o filas. Al hacer clic en el editor, el teclado vuelve al script. **Esc** cierra primero lo que está más arriba: un menú o un diálogo abierto, después la barra de búsqueda si tiene el teclado, después el filtro de resultados y, solo al final, cancela la consulta en curso.

## Siguientes pasos

- [Conéctate a SQL Server](/es/connect/).
- Aprende a usar el [editor](/es/editor/).
- Consulta todos los atajos en la [referencia de atajos](/es/reference/shortcuts).
