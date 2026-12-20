---
title: Menús
description: Todos los menús de SQL Studio, desde la barra de menús (Archivo, Editar, Ver, Consulta, Git, Conexión, Ayuda) hasta la barra de herramientas, los menús contextuales del Explorador de objetos, los submenús de scripts y los selectores del chat de IA, con lo que hace cada elemento.
---

# Menús

Esta página recoge cada elemento de menú en el orden en que lo muestra SQL Studio. Algunos elementos que no se pueden usar en ese momento siguen visibles en gris, por ejemplo **Actualizar catálogo** mientras no hay conexión; otros solo aparecen cuando aplican, como se indica abajo. Los elementos con **›** abren un submenú, y una marca de verificación señala la opción elegida.

![SQL Studio con la barra de menús, la barra de herramientas, el Explorador de objetos, el editor y los resultados](/screenshots/es/overview.png)

La barra de menús tiene siete menús: **Archivo**, **Editar**, **Ver**, **Consulta**, **Git**, **Conexión** y **Ayuda**. En una ventana estrecha, los menús que no caben se ocultan empezando por la derecha.

## Archivo

| Elemento | Atajo | Qué hace |
| --- | --- | --- |
| **Nueva consulta** | Ctrl+N | Abre una pestaña vacía en la conexión actual. |
| **Abrir archivo SQL…** | Ctrl+O | Abre un archivo UTF-8 de hasta 4 MiB en una pestaña nueva. Quita la marca de orden de bytes (BOM). |
| **Guardar como…** | Ctrl+S | Guarda el texto del editor en un archivo y le pone su nombre a la pestaña. Con un repositorio Git abierto, el diálogo empieza en su carpeta. |
| **Cerrar pestaña** | Ctrl+W | Cierra la pestaña actual y, si tiene cambios sin guardar, pregunta antes (**Cerrar consulta** → **Descartar**). Si era la última pestaña de la conexión, la sustituye una vacía. |
| **Salir** | Alt+F4, ninguno en macOS | Cierra la aplicación. SQL Studio pregunta antes si hay pestañas con cambios sin guardar, una operación en curso, cambios del historial de chats o de consultas aún sin guardar, o una conexión con una transacción abierta (**Revertir y salir**). |

## Editar

| Elemento | Atajo | Qué hace |
| --- | --- | --- |
| **Deshacer** | Ctrl+Z | Deshace la última edición. Un formato, un **Reemplazar todo** o un cambio de comentarios cuentan como un solo paso. |
| **Rehacer** | Ctrl+Y | Rehace la última edición deshecha. **Ctrl+Shift+Z** también funciona. |
| **Cortar** / **Copiar** / **Pegar** | Ctrl+X / Ctrl+C / Ctrl+V | Acciones del portapapeles sobre el texto con el foco o, en el caso de **Copiar**, sobre las celdas seleccionadas de la cuadrícula. |
| **Seleccionar todo** | Ctrl+A | Selecciona todo el script. |
| **Buscar…** | Ctrl+F | Abre la barra de búsqueda. |
| **Reemplazar…** | Ctrl+H | Abre la barra de búsqueda con un campo **Reemplazar**. |
| **Ir a la línea…** | Ctrl+G | Lleva el cursor a una línea. |
| **Comentar líneas** | Ctrl+/ | Agrega o quita `-- ` en la línea actual o en las seleccionadas. |
| **Formatear SQL** | Ctrl+Shift+F | Ordena la selección o todo el script con el analizador de T-SQL. Nunca lo ejecuta. |
| **Insertar fragmento…** | Ctrl+J | Abre el selector de fragmentos. Elegir un fragmento inserta su texto en el cursor y nunca lo ejecuta. Consulta [Fragmentos](/es/editor/snippets). |
| **Preguntar a la IA…** | Ctrl+K | Abre un cuadro junto a la selección, o al lote del cursor, que muestra exactamente lo que iría al proveedor de IA de la pestaña. **Intro** lo envía y la propuesta vuelve como una comparación que aceptas o rechazas. Nunca ejecuta nada. Consulta [Preguntar a la IA](/es/editor/ask-ai). |
| **Guardar selección como fragmento…** | | Guarda el SQL seleccionado como uno de tus fragmentos, con un título y un prefijo. En gris mientras no hay nada seleccionado. |

## Ver

| Elemento | Atajo | Qué hace |
| --- | --- | --- |
| **Paleta de comandos…** | Ctrl+Shift+P | Abre una única búsqueda sobre los comandos de los menús, las pestañas, el historial de consultas y los objetos de la base activa. Consulta [Paleta de comandos](/es/editor/palette). |
| **Chat de IA** | | Muestra u oculta el panel del chat de IA a la derecha. Marcado mientras está abierto. |
| **Repositorio Git** | | Muestra u oculta el panel de Git a la derecha. Marcado mientras está abierto. |
| **Detalles de objetos** | | Abre en una pestaña nueva un informe de los objetos de la base de datos. |
| **Monitor de actividad** | | Abre un informe de las solicitudes en ejecución del servidor. No está disponible en el ejemplo SQLite. Para una vista que se actualiza sola, usa **Conexión → Monitor de actividad en vivo**. |
| **Explorador de objetos** | F8 | Muestra u oculta el árbol de la izquierda. |
| **Panel de resultados** | Ctrl+R | Muestra u oculta el panel bajo el editor. |
| **Resultados** | | Muestra la cuadrícula del conjunto de resultados actual. |
| **JSON** | | Muestra el conjunto de resultados actual como JSON. |
| **Mensajes** | | Muestra los mensajes del servidor, los errores y el estado de la ejecución. |
| **Plan** | | Muestra la pestaña **Plan**. |
| **Gráfico** | | Muestra el conjunto de resultados actual como gráfico. Consulta [Graficar resultados](/es/run/charts). |
| **Problemas** | Ctrl+Shift+M | Muestra los hallazgos del [análisis de T-SQL](/es/editor/analysis) de la pestaña, con un interruptor por regla. Otra vez vuelve a los resultados. |
| **Tema claro** / **Tema oscuro** | | Cambia el tema. Se recuerda entre sesiones. |
| **English** / **Español** | | Cambia el idioma de la interfaz. El texto SQL, los resultados y los nombres de objetos no cambian. |

## Consulta

| Elemento | Atajo | Qué hace |
| --- | --- | --- |
| **Ejecutar** | F5 | Ejecuta la selección o todo el script. **Ctrl+Enter** también funciona. |
| **Cancelar ejecución** | Esc | Pide cancelar la ejecución. Un segundo **Esc** mientras se cancela cierra la sesión. |
| **Mostrar plan estimado** | Ctrl+L | Le pide a SQL Server el plan de la selección o de todo el script sin ejecutarlo. |
| **Incluir plan real** | Ctrl+M | Activa o desactiva, para esta pestaña, que las ejecuciones devuelvan su plan real. Marcado mientras está activo. |
| **Fijar plan como referencia** | | Guarda en memoria el plan de esta pestaña como referencia, igual que **Fijar como referencia** en la pestaña **Plan**. Disponible mientras la pestaña tiene un plan. Consulta [Comparar planes](/es/performance/compare-plans). |
| **Comparar plan con la referencia** | | Compara el plan de esta pestaña con la referencia. No ejecuta nada. Disponible una vez fijada una referencia. |
| **Quitar la referencia del plan** | | Olvida la referencia. |
| **Estadísticas de E/S y tiempo** | | Activa o desactiva, para esta pestaña, `SET STATISTICS IO, TIME` alrededor de cada ejecución. Los informes aparecen en **Mensajes**. |
| **Limitar SELECT \* simple** | | Si está marcado (es lo predeterminado), un `SELECT * FROM esquema.objeto` aislado en SQL Server trae como máximo 1001 filas. |
| **Copiar resultados** | | Copia la tabla actual, el JSON o los mensajes, según lo que se muestre. |
| **Exportar a CSV…** | | Guarda las filas cargadas del conjunto de resultados actual como `Resultados.csv`. |
| **Editar filas** / **Dejar de editar filas** | F2 en la cuadrícula | Empieza a [editar](/es/run/edit-data) el conjunto de resultados actual, o termina la edición. En gris salvo que el resultado venga de una sola tabla con clave. |
| **Aplicar cambios** | Ctrl+Shift+Enter | Aplica los cambios pendientes de la cuadrícula en una sola transacción. En gris mientras no hay nada pendiente. |
| **Exportar todas las filas…** | Ctrl+Shift+E | Pide un formato (CSV, libro de Excel o JSON) y un archivo, y luego ejecuta la selección o todo el script y escribe todas las filas de todos los conjuntos de resultados. Consulta [Exportar todas las filas](/es/run/export). |
| **Historial…** | Ctrl+Shift+H | Abre el historial de consultas. |
| **Guardar historial de consultas** | | Si está marcado (es lo predeterminado), las ejecuciones del editor se registran en el historial cifrado. |
| **Vista previa de 20 filas** / **Vista previa de 100 filas** / **Vista previa de 1000 filas** | | Cuántas filas muestra la vista previa al hacer clic en una tabla o vista. 100 de forma predeterminada. |

## Git

| Elemento | Qué hace |
| --- | --- |
| **Seleccionar repositorio…** | Abre una carpeta que contiene un repositorio Git. |
| **Clonar repositorio…** | Clona una URL HTTPS en una subcarpeta de la carpeta que elijas. |
| **Crear repositorio Git…** | Ejecuta `git init` en la carpeta que elijas. |
| **Archivos SQL** | Muestra u oculta el panel de Git con los archivos `.sql` del repositorio. |
| **Conectar remoto…** | Agrega un remoto HTTPS llamado `origin`. |
| **Actualizar estado** | Vuelve a leer la rama y el estado de los archivos. |
| **Confirmar script actual…** | Confirma (commit) solo el archivo guardado de la pestaña actual. |
| **Pull (fast-forward)…** | Ejecuta `git pull --ff-only` tras pedir confirmación. |
| **Push…** | Publica la rama actual en `origin` tras pedir confirmación. |
| **Cerrar repositorio** | Cierra el repositorio en SQL Studio. La carpeta no cambia. |

Los cinco últimos elementos solo están disponibles con un repositorio abierto y ninguna operación de Git en curso. Consulta [Trabajar con Git](/es/git).

## Conexión

| Elemento | Qué hace |
| --- | --- |
| **Conectar a SQL Server…** | Abre el diálogo de conexión. |
| **Actualizar catálogo** | Vuelve a cargar las bases de datos y los objetos de la conexión actual. Úsalo después de cambiar el esquema. |
| **Desconectar** / **Reconectar** | **Desconectar** cierra la sesión y conserva el perfil y las pestañas. Sin conexión, el elemento dice **Reconectar**. |
| **Eliminar conexión…** | Pide confirmación y luego borra el perfil guardado, su contraseña SQL guardada y sus pestañas. No toca el servidor. |
| **Comparar esquemas…** | Compara dos bases de datos o esquemas de SQL Server y abre un script de sincronización en una pestaña nueva, sin ejecutarlo. Consulta [Comparar esquemas](/es/explore/schema-compare). |
| **Monitor de actividad en vivo** | **Ctrl+Shift+A**. Abre una pestaña que actualiza las sesiones, las cadenas de bloqueo y las consultas principales del servidor. No está disponible en el ejemplo SQLite. Consulta [Monitor de actividad en vivo](/es/explore/activity-monitor). |
| **Abrir ejemplo local** | Abre la conexión **Ejemplo local (SQLite)** y la vuelve a agregar si la habías eliminado. |

## Ayuda

| Elemento | Qué hace |
| --- | --- |
| **Acerca de SQL Studio** | Muestra la versión y una descripción breve. |

## Barra de herramientas

De izquierda a derecha:

| Control | Qué hace |
| --- | --- |
| **Conectar** | Abre el diálogo de conexión. |
| **Nueva consulta** | Abre una pestaña nueva. |
| Abrir (icono de carpeta) | **Abrir archivo SQL…** |
| Guardar (icono de disco) | **Guardar como…** |
| Selector de base de datos | Lista las bases de datos de la conexión, con **Activa** junto a la actual. Elegir una cambia la base de datos de la sesión para todas las pestañas de la conexión. En Azure SQL Database, la lista termina con **Abrir otra base de datos…**. |
| **Ejecutar** (F5) | Ejecuta la selección o el script. |
| Cancelar (icono cuadrado) | Cancela la ejecución mientras algo está en curso. |
| Iconos de paneles | Muestran u ocultan el Explorador de objetos y el panel de resultados. |
| **Chat IA** | Muestra u oculta el panel del chat de IA. |
| Servidor · método de inicio de sesión | La conexión actual, por ejemplo **Ejemplo local · SQLite**, con un punto verde si está conectada. |

En una ventana estrecha, la barra de herramientas muestra los iconos sin sus etiquetas y oculta los controles que no caben.

## Barra de estado

| Zona | Qué muestra o hace |
| --- | --- |
| Distintivo de entorno | **DESARROLLO**, **PRUEBAS** o **PRODUCCIÓN** en una conexión etiquetada. |
| Distintivo **Transacción abierta** | Aparece mientras la sesión tiene una transacción abierta. Haz clic para confirmarla o revertirla. |
| Texto de estado | El último resultado, como **Consulta ejecutada correctamente**, o una pista sobre el control bajo el ratón. |
| **Seleccionar repositorio** / `carpeta · rama` | Abre el panel de Git. |
| **Lín.** / **Col.** | La posición del cursor. |
| Tiempo | La duración de la última operación, en milisegundos. |
| Filas | Las filas cargadas del conjunto de resultados actual, con **(límite)** si se truncó. |

## Barra de pestañas

| Control | Qué hace |
| --- | --- |
| Una pestaña | Cambia a ella. Su icono distingue la vista previa de una tabla, la de una vista y un script. |
| **×** en una pestaña | **Cerrar pestaña**. |
| **+** | **Nueva consulta**. |
| Flecha hacia abajo a la derecha | Lista todas las pestañas de la conexión cuando no caben. |

## Barra del Explorador de objetos

El encabezado del Explorador de objetos dice **Explorador de objetos**, o **Filtro · *texto*** mientras hay un filtro activo. Su icono de la derecha oculta el árbol, igual que **F8**. Debajo, una fila de botones actúa sobre la conexión actual:

| Botón | Qué hace |
| --- | --- |
| **Conectar** | Abre el diálogo de conexión. Si el árbol es estrecho, solo se ve su icono. |
| Desconectar (icono de enchufe desconectado) | **Desconectar** |
| Cancelar (icono cuadrado) | **Cancelar ejecución**, mientras algo se ejecuta |
| Filtro (icono de embudo) | **Filtrar objetos…** Se pone azul mientras hay un filtro activo. |
| Actualizar (flechas circulares) | **Actualizar catálogo** |
| Detalles | Informe **Detalles de objetos** |
| Actividad | Informe **Monitor de actividad**. No disponible en el ejemplo. |
| Base de datos | **Nueva base de datos** (o **Nueva base de datos Azure**). No disponible en el ejemplo. |

Pasa el ratón sobre un botón para leer su nombre en la barra de estado. Los botones que no caben en el ancho del árbol se ocultan.

## Explorador de objetos: servidor, Bases de datos y base de datos

Haz clic derecho en la fila de un servidor, en la carpeta **Bases de datos** o en una base de datos:

| Elemento | Dónde | Qué hace |
| --- | --- | --- |
| **Nueva consulta** | Los tres | Abre una pestaña vacía. En una base de datos distinta de la activa, SQL Studio cambia primero la sesión a ella y solo abre la pestaña si el cambio funciona. |
| **Nueva base de datos** | Los tres, SQL Server | Abre **Nueva base de datos** para crear una base de datos en el servidor. No está en el ejemplo. |
| **Nueva base de datos Azure** | Los tres, Azure SQL Database | Lo mismo, a través de una conexión a `master`. Puede generar cargos. |
| **Actualizar** | Los tres, con conexión | Vuelve a cargar el catálogo. |
| **Filtrar objetos…** | Los tres, con conexión | Muestra solo los objetos cuyo esquema o nombre contiene un texto. |
| **Quitar filtro** | Con un filtro activo | Vuelve a mostrar todos los objetos. |
| **Desconectar** / **Conectar** | Servidor y **Bases de datos** | Cierra o abre la sesión. |
| **Entorno ›** | Servidor y **Bases de datos** | **Ninguno**, **Desarrollo**, **Pruebas** o **Producción**. No está en el ejemplo. |
| **Eliminar conexión…** | Servidor y **Bases de datos** | Borra la conexión guardada tras pedir confirmación. Aparece en rojo. |

![El submenú Entorno de un servidor](/screenshots/es/environment-menu.png)

Un clic en un servidor lo selecciona o despliega sus bases de datos. Un doble clic en un servidor desconectado lo vuelve a conectar.

## Explorador de objetos: tablas, vistas y otros objetos

Haz clic derecho en un objeto del árbol:

| Elemento | Objetos | Qué hace |
| --- | --- | --- |
| **Vista previa de datos** | Tablas y vistas | Abre una pestaña de vista previa con `SELECT TOP (n) *` (`LIMIT n` en el ejemplo) y la ejecuta. |
| **Generar script de tabla ›** / **Generar script de vista ›** | Tablas y vistas | Abre el submenú de scripts. |
| **Propiedades** | Todos los objetos | Abre una consulta de metadatos de solo lectura en una pestaña nueva. |

![El menú contextual de una tabla](/screenshots/es/object-menu.png)

Al hacer clic en el nombre de una tabla o vista se ejecuta su vista previa; al hacer clic en un procedimiento almacenado se abre `EXEC` con un recordatorio para revisar los parámetros, sin ejecutarlo. Los demás objetos abren **Propiedades**. La flecha junto a una tabla o vista carga sus columnas, claves e índices.

### Generar script de tabla / Generar script de vista

| Elemento | Genera |
| --- | --- |
| **SELECT TOP (1000)** | Un `SELECT` de todas las columnas. En el ejemplo: **SELECT LIMIT 1000**. |
| **CREATE** | La definición del objeto |
| **ALTER** | Una plantilla `ALTER` (no se ofrece para vistas en el ejemplo) |
| **DROP** | Una instrucción `DROP` |
| **DROP AND CREATE** | Un `DROP` seguido de la definición |
| **INSERT** | Una plantilla `INSERT` con marcadores |
| **UPDATE** | Una plantilla `UPDATE` protegida con `WHERE 1 = 0` |
| **DELETE** | Una plantilla `DELETE` protegida con `WHERE 1 = 0` |

Cada elemento abre un submenú de destino:

| Destino | Resultado |
| --- | --- |
| **Nueva ventana de consulta** | Una pestaña nueva con el script |
| **Portapapeles** | El script en el portapapeles |
| **Archivo…** | Un diálogo para guardarlo |

![El submenú Generar script de tabla con sus destinos](/screenshots/es/script-as.png)

Nada de lo generado se ejecuta. Revisa cada script, sustituye los marcadores y comprueba las condiciones, sobre todo la protección `WHERE 1 = 0`, antes de ejecutarlo. Consulta [Generar scripts](/es/explore/scripting).

## Carpetas del Explorador de objetos con informes

Algunas carpetas de una base de datos de SQL Server conectada contienen entradas de informe. Al hacer clic en una se abre una consulta de solo lectura en una pestaña nueva y se ejecuta.

| Carpeta | Informes |
| --- | --- |
| **Diagramas de base de datos** | **Diagramas guardados**, **Claves externas** |
| **Recursos externos** | **Orígenes de datos externos**, **Tablas externas** |
| **Programación → Tipos** | **Tipos definidos por el usuario** |
| **Query Store** | **Opciones de Query Store**, **Consultas más lentas** |
| **Eventos extendidos** | **Sesiones de eventos** |
| **XEvent Profiler** | **Eventos recientes en memoria**, **Destinos de sesiones activas** |
| **Almacenamiento** | **Archivos de datos**, **Esquemas de partición** |
| **Seguridad** | **Usuarios**, **Roles**, **Esquemas**, **Permisos** |

El ejemplo solo muestra **Tablas** y **Vistas**. Consulta [Informes](/es/explore/reports).

## Pestaña Gráfico

La barra sobre un gráfico tiene cuatro menús. Solo cambian el gráfico, que nunca vuelve a consultar el servidor. Consulta [Graficar resultados](/es/run/charts).

| Menú | Elementos |
| --- | --- |
| Tipo de gráfico | **Barras**, **Barras horizontales**, **Líneas**, **Área**, **Circular**, **Dispersión** |
| **X** | Todas las columnas del conjunto de resultados |
| **Y** | Las columnas numéricas. Elegir una la agrega o la quita, y el menú sigue abierto. Los elementos en gris superarían las series del gráfico. |
| Agregación | **Sin agregación**, **Suma**, **Promedio**, **Recuento**, **Mínimo**, **Máximo** |

**Copiar datos del gráfico**, a la derecha de las pestañas, copia los puntos del gráfico como una tabla.

## Comparar esquemas

| Control | Qué hace |
| --- | --- |
| **Origen** / **Destino** | Una conexión, una base de datos y un esquema opcional para cada lado. El menú de conexiones muestra las conexiones de SQL Server, en gris si están desconectadas. |
| **Comparar** / **Cancelar** | Lee los dos lados con consultas fijas al catálogo, una conexión a la vez, o detiene la lectura. **Intro** compara. |
| **Intercambiar** | Cambia el origen por el destino. |
| **Mostrar objetos idénticos** | Muestra también los objetos idénticos. Desactivado de forma predeterminada. |
| **Incluir eliminaciones y cambios con pérdida de datos** | Escribe las eliminaciones y las instrucciones que pueden perder datos como instrucciones en lugar de comentarios. Desactivado de forma predeterminada. |
| **Abrir script de sincronización** | Abre el script en una pestaña nueva de la conexión de destino. Nunca se ejecuta. |

Consulta [Comparar esquemas](/es/explore/schema-compare).

## Selectores del chat de IA

| Selector | Elementos |
| --- | --- |
| Proveedor | **ChatGPT**, **Claude**, **Ollama · local**, **OpenAI · API**, **Claude · API**. Cambiar de proveedor inicia una conversación nueva en la pestaña. |
| Modelo | **Auto · según el plan** para ChatGPT y Claude, una lista de modelos predefinidos del proveedor elegido y **Otro modelo…**, que abre **Ajustes** para escribir cualquier ID de modelo. |

El panel también tiene **Historial**, **+** (chat nuevo), **Ajustes**, **Preguntar** / **Agente**, **Adjuntar pestaña** y **Enviar**. Consulta [Configurar el asistente](/es/ai/).
