---
title: Atajos de teclado
description: Todos los atajos de teclado de SQL Studio, agrupados por área (editor, búsqueda, ejecución, resultados, paneles, IA, planes e historial), con sus equivalentes en macOS.
---

# Atajos de teclado

Cada atajo de esta página sale del manejo de entrada de SQL Studio. Los atajos que actúan sobre el editor funcionan mientras el editor tiene el foco del teclado. Cuando hay un diálogo, un menú, la lista de sugerencias, la paleta de comandos o el historial de consultas abiertos, ellos reciben las teclas primero.

Los menús muestran los atajos tal cual, con los nombres en inglés (por ejemplo **Ctrl+Shift+F**); **Shift** es la tecla **Mayús**. En el resto de la página, **Intro** es la tecla Enter.

::: tip macOS
SQL Studio trata **⌘** exactamente igual que **Ctrl**: cada atajo escrito como **Ctrl+…** también funciona como **⌘…** en un Mac, por ejemplo **⌘N**, **⌘↩** (Ctrl+Intro) o **⌘⇧F** (Ctrl+Shift+F). **Ctrl** también funciona. Las teclas de función como **F5** pueden necesitar **Fn**, según la configuración de tu teclado.
:::

## Archivos y pestañas

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Ctrl+N** | **⌘N** | Nueva pestaña de consulta en la conexión actual |
| **Ctrl+O** | **⌘O** | Abre un archivo `.sql` en UTF-8 (hasta 4 MiB) en una pestaña nueva |
| **Ctrl+S** | **⌘S** | Guarda la pestaña actual como archivo (**Archivo → Guardar como…**). Con un repositorio Git abierto, el diálogo empieza en su carpeta. |
| **Ctrl+W** | **⌘W** | Cierra la pestaña actual. Si tiene cambios sin guardar, pregunta antes. |
| **Ctrl+Tab** | macOS reserva **⌘Tab**; usa **Ctrl+Tab** | Siguiente pestaña de la conexión actual |
| **Alt+F4** | Sin atajo: usa **Archivo → Salir** | Salir, como indica el menú **Archivo** en Windows y Linux. SQL Studio pregunta antes cuando algo se perdería. |

## Edición

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Ctrl+Z** | **⌘Z** | Deshacer |
| **Ctrl+Y** o **Ctrl+Shift+Z** | **⌘Y** o **⌘⇧Z** | Rehacer |
| **Ctrl+X** / **Ctrl+C** / **Ctrl+V** | **⌘X** / **⌘C** / **⌘V** | Cortar, copiar y pegar |
| **Ctrl+A** | **⌘A** | Seleccionar todo |
| **Ctrl+/** | **⌘/** | Agrega o quita `-- ` en la línea actual o en las seleccionadas, en un solo paso de deshacer |
| **Tab** | **Tab** | Inserta cuatro espacios, o sangra cada línea seleccionada cuando la selección abarca varias líneas |
| **Mayús+Tab** | **⇧Tab** | Quita la sangría de la línea actual o de las seleccionadas |
| **Intro** | **↩** | Nueva línea que conserva la sangría de la línea actual |
| **Ctrl+Izquierda** / **Ctrl+Derecha** | **⌘←** / **⌘→** | Se mueve por palabras. Agrega **Mayús** para seleccionar. |
| **Ctrl+Retroceso** / **Ctrl+Supr** | **⌘⌫** / **⌘⌦** | Borra la palabra anterior o la siguiente |
| **Inicio** / **Fin** | **Home** / **End** | Principio o final de la línea. Agrega **Mayús** para seleccionar. |
| **Ctrl+Inicio** / **Ctrl+Fin** | **⌘Home** / **⌘End** | Principio o final del script |
| **Re Pág** / **Av Pág** | **Page Up** / **Page Down** | Mueve el cursor una pantalla arriba o abajo. Agrega **Mayús** para seleccionar. |
| **Ctrl+Shift+F** | **⌘⇧F** | Formatear SQL: la selección o todo el script |
| **Ctrl+K** | **⌘K** | **Preguntar a la IA…**: la selección o el lote del cursor. No se envía nada antes de **Intro**. |
| **Ctrl+J** | **⌘J** | **Insertar fragmento…**: abre el selector de fragmentos |
| **Ctrl+Shift+M** | **⌘⇧M** | Abre el panel **Problemas** del [análisis de T-SQL](/es/editor/analysis), o vuelve a los resultados |
| Doble clic | Doble clic | Selecciona una palabra |
| **Mayús** + rueda del ratón | **⇧** + desplazamiento | Desplazamiento horizontal |

## Buscar e ir a la línea

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Ctrl+F** | **⌘F** | Abre la barra de búsqueda. El texto seleccionado en una sola línea pasa a ser la búsqueda. |
| **Ctrl+H** | **⌘H** | Abre la barra de búsqueda con un campo **Reemplazar** |
| **Intro** o **F3** | **↩** o **F3** | Siguiente resultado. **F3** también abre la barra de búsqueda si está cerrada. |
| **Mayús+Intro** o **Mayús+F3** | **⇧↩** o **⇧F3** | Resultado anterior |
| **Tab** | **Tab** | Cambia entre los campos **Buscar** y **Reemplazar** |
| **Esc** | **Esc** | Cierra la barra y vuelve al editor |
| **Ctrl+G** | **⌘G** | **Ir a la línea…** |

**Aa** (coincidir mayúsculas y minúsculas), **ab** (palabra completa), **Reemplazar** y **Reemplazar todo** son botones de la barra. Consulta [Buscar, reemplazar e ir a la línea](/es/editor/find-replace).

## Autocompletado

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Ctrl+Space** | **⌘Space** puede abrir Spotlight; usa **Ctrl+Space** | Sugiere nombres en la posición del cursor |
| **Arriba** / **Abajo** | **↑** / **↓** | Elige una sugerencia |
| **Re Pág** / **Av Pág** | **Page Up** / **Page Down** | Avanza ocho sugerencias de una vez |
| **Intro** o **Tab** | **↩** o **Tab** | Inserta la sugerencia |
| **Esc** | **Esc** | Cierra la lista antes de que cualquier otra cosa reaccione a **Esc** |

Con la lista cerrada, **Tab** e **Intro** funcionan como siempre. La lista también se abre sola después de `alias.`, `tabla.` o `esquema.`, y mientras escribes un nombre después de `FROM`, `JOIN`, `UPDATE`, `INTO`, `USING`, `APPLY`, `EXEC` o `EXECUTE`, o de una coma en una lista `FROM`. Consulta [Autocompletado](/es/editor/autocomplete).

## Fragmentos

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Ctrl+J** | **⌘J** | Abre o cierra el selector de fragmentos. Escribe para filtrar; **Intro** inserta. |
| **Tab** | **Tab** | Marcador siguiente del fragmento insertado. Después del último, el fragmento termina. |
| **Mayús+Tab** | **⇧Tab** | Marcador anterior |
| **Intro** en el último marcador | **↩** | Termina el fragmento sin una línea nueva |
| **Esc** | **Esc** | Termina el fragmento y conserva el texto |

Mientras la lista de sugerencias está abierta, **Tab** e **Intro** insertan primero la sugerencia. Cuando un fragmento termina, **Tab** y **Mayús+Tab** vuelven a sangrar y quitar sangría. Consulta [Fragmentos](/es/editor/snippets).

## Ejecutar y cancelar

| Atajo | macOS | Acción |
| --- | --- | --- |
| **F5** o **Ctrl+Enter** | **F5** o **⌘↩** | Ejecuta la selección, o todo el script si no hay nada seleccionado |
| **Esc** | **Esc** | Pide cancelar la operación en curso |
| **Esc**, otra vez mientras se cancela | **Esc** | Cierra la sesión. El servidor revierte cualquier transacción abierta. |
| **Ctrl+L** | **⌘L** | Muestra el plan estimado de la selección o de todo el script. No se ejecuta nada. |
| **Ctrl+M** | **⌘M** | Incluye el plan real en las ejecuciones de esta pestaña, o deja de incluirlo |
| **Ctrl+Shift+E** | **⌘⇧E** | **Exportar todas las filas…**: elige un formato y un archivo, y luego ejecuta la selección o todo el script y escribe todas las filas. Consulta [Exportar todas las filas](/es/run/export). |

**Esc** hace una sola cosa cada vez, en este orden: cierra la lista de sugerencias, cierra un menú o un diálogo, sale del cuadro de mensaje de la IA, sale de la barra de búsqueda, termina los marcadores de un fragmento, sale de una celda de la cuadrícula que estés editando, borra el filtro de resultados, cierra la barra de búsqueda y, solo entonces, cancela la operación en curso.

## Cuadrícula de resultados

| Atajo | macOS | Acción |
| --- | --- | --- |
| Clic en una celda | Clic | La selecciona y le da el foco del teclado a la cuadrícula |
| Flechas | Flechas | Se mueven entre celdas |
| **Mayús**+clic, **Mayús**+flechas | **⇧**+clic, **⇧**+flechas | Seleccionan un rango. La barra muestra su recuento, suma, promedio, mínimo y máximo. |
| **Re Pág** / **Av Pág** | **Page Up** / **Page Down** | Avanzan una pantalla |
| **Ctrl+C** | **⌘C** | Copia el valor exacto de la celda seleccionada, o el rango con los nombres de sus columnas |
| **Esc** | **Esc** | Borra el texto de **Filtrar filas cargadas** |
| **Intro**, **Tab** o **Abajo** en el cuadro de filtro | **↩**, **Tab** o **↓** | Salen del cuadro de filtro y vuelven a la cuadrícula |
| **Mayús** + rueda del ratón | **⇧** + desplazamiento | Desplazamiento horizontal |

Haz clic en el encabezado de una columna para ordenar de forma ascendente, otra vez para descendente y una tercera vez para recuperar el orden en que se cargaron las filas.

## Editar filas en la cuadrícula

Estas teclas funcionan mientras se [edita](/es/run/edit-data) un resultado y la cuadrícula tiene el foco del teclado.

| Atajo | macOS | Acción |
| --- | --- | --- |
| **F2**, **Intro** o doble clic | **F2**, **↩** o doble clic | Edita la celda seleccionada. **F2** o un doble clic también empiezan a editar un resultado editable. |
| Escribir | Escribir | Empieza a editar la celda seleccionada con lo que escribes |
| **Intro** en una celda | **↩** | Guarda el valor |
| **Tab** / **Mayús+Tab** en una celda | **Tab** / **⇧Tab** | Guarda el valor y pasa a la columna siguiente o a la anterior |
| **Arriba** / **Abajo** en una celda | **↑** / **↓** | Guarda el valor y sube o baja |
| **Esc** en una celda | **Esc** | Deja la celda como estaba |
| **Insert** o **Ctrl+Insert** | Sin tecla Insert: usa **+ Fila** | Añade una fila al final |
| **Supr** | **⌦** | Marca la fila seleccionada para eliminarla, o quita la marca. Una fila nueva se quita. |
| Flechas, **Re Pág** / **Av Pág** | Las mismas teclas | Se mueven entre celdas, incluidas las filas nuevas |
| **Ctrl+Shift+Enter** | **⌘⇧↩** | **Aplicar**: aplica todos los cambios pendientes en una sola transacción |

**NULL**, los botones para revertir y **Cambios** están en la barra de edición, sobre la cuadrícula.

## Vista JSON

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Arriba** / **Abajo** | **↑** / **↓** | Se desplazan una línea |
| **Re Pág** / **Av Pág** | **Page Up** / **Page Down** | Se desplazan una pantalla |
| **Inicio** / **Fin** | **Home** / **End** | Primera o última línea |
| **Izquierda** / **Derecha** | **←** / **→** | Desplazamiento horizontal |
| **Ctrl+C** | **⌘C** | Copia el JSON del conjunto de resultados actual |

## Pestaña Plan

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Arriba** / **Abajo**, **Re Pág** / **Av Pág**, **Inicio** / **Fin** | Las mismas teclas | Desplazan las filas del plan |
| **Ctrl+C** | **⌘C** | Copia el XML del plan seleccionado |

**F5**, **F8** y **F3** conservan su significado habitual mientras la pestaña **Plan** tiene el foco.

## Paneles

| Atajo | macOS | Acción |
| --- | --- | --- |
| **F8** | **F8** | Muestra u oculta el Explorador de objetos |
| **Ctrl+R** | **⌘R** | Muestra u oculta el panel de resultados |

Arrastra los separadores para cambiar el tamaño del Explorador de objetos, el editor, los resultados y el panel lateral. Los paneles **Chat de IA** y **Repositorio Git** se abren desde el menú **Ver**, la barra de herramientas y la barra de estado.

## Paleta de comandos

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Ctrl+Shift+P** | **⌘⇧P** | Abre o cierra **Ver → Paleta de comandos…** |
| Escribir | Escribir | Busca comandos, pestañas, historial de consultas y, en cuanto escribes, los objetos de la base activa |
| **Arriba** / **Abajo**, **Re Pág** / **Av Pág** | Las mismas teclas | Seleccionan un elemento. **Arriba** y **Abajo** vuelven al otro extremo. |
| **Intro** o clic | **↩** o clic | Lo elige: un comando actúa como desde su menú y una entrada del historial se abre en una pestaña nueva sin ejecutarse |
| **Ctrl+C** / **Ctrl+X** / **Ctrl+V** | **⌘C** / **⌘X** / **⌘V** | Copiar, cortar y pegar en el cuadro de búsqueda |
| **Esc** | **Esc** | Cierra la paleta |

Consulta [Paleta de comandos](/es/editor/palette).

## Historial de consultas

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Ctrl+Shift+H** | **⌘⇧H** | Abre o cierra **Consulta → Historial…** |
| Escribir | Escribir | Busca en el SQL, el servidor, la base de datos o el error |
| **Arriba** / **Abajo**, **Re Pág** / **Av Pág** | Las mismas teclas | Seleccionan una entrada |
| **Intro** o doble clic | **↩** o doble clic | **Abrir en pestaña nueva**. Nunca ejecuta el SQL. |
| **Ctrl+C** | **⌘C** | **Copiar SQL** de la entrada seleccionada (o el texto seleccionado de la búsqueda) |
| **Esc** | **Esc** | Cierra el diálogo |

## Monitor de actividad en vivo

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Ctrl+Shift+A** | **⌘⇧A** | Abre **Conexión → Monitor de actividad en vivo**, o pasa a su pestaña |
| **Arriba** / **Abajo**, **Re Pág** / **Av Pág**, **Inicio** / **Fin** | Las mismas teclas | Seleccionan una sesión o una consulta |
| **F5** | **F5** | Actualiza ahora y reanuda un monitor en pausa |
| **Ctrl+C** | **⌘C** | **Copiar SQL** de la fila seleccionada |

Escribir en la pestaña del monitor no edita nada. Consulta [Monitor de actividad en vivo](/es/explore/activity-monitor).

## Preguntar a la IA

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Ctrl+K** | **⌘K** | Abre el cuadro, o lo cierra mientras escribes |
| **Intro** en el cuadro | **↩** | Envía la instrucción. Antes no se envía nada. |
| **Esc** en el cuadro | **Esc** | Lo cierra. Mientras espera, detiene la petición y conserva la instrucción. |
| **Arriba** / **Abajo** con **Ver la petición** abierto | **↑** / **↓** | Desplazan la petición |
| **Intro** en la revisión | **↩** | **Aceptar**: reemplaza el SQL en un solo paso de deshacer. No hace nada si la propuesta solo se puede copiar. |
| **Esc** en la revisión | **Esc** | **Rechazar** |
| **Ctrl+C** en la revisión | **⌘C** | **Copiar** el SQL propuesto |
| **Arriba** / **Abajo**, **Re Pág** / **Av Pág**, **Inicio** / **Fin** | Las mismas teclas | Desplazan la comparación |

Consulta [Preguntar a la IA](/es/editor/ask-ai).

## Parámetros de consulta

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Tab** / **Mayús+Tab** | **Tab** / **⇧Tab** | Campo siguiente o anterior: el tipo, el valor y **NULL** de cada fila |
| **Arriba** / **Abajo** en un tipo | **↑** / **↓** | Recorren los tipos de la lista |
| **Arriba** / **Abajo** en otro campo | **↑** / **↓** | Fila anterior o siguiente |
| **Espacio** en **NULL** | **Espacio** | Marca o desmarca **NULL** |
| **Intro** | **↩** | **Ejecutar**, o elige el tipo resaltado mientras la lista de tipos está abierta |
| **Ctrl+A** / **Ctrl+C** / **Ctrl+X** / **Ctrl+V** | **⌘A** / **⌘C** / **⌘X** / **⌘V** | Seleccionar, copiar, cortar y pegar en el campo |
| **Esc** | **Esc** | Cierra la lista de tipos, o **Cancelar**: no se ejecuta nada |

Consulta [Parámetros de consulta](/es/run/parameters).

## Chat de IA

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Intro** en el cuadro de mensaje | **↩** | **Enviar** |
| **Esc** | **Esc** | Sale del cuadro de mensaje |
| **Ctrl+C** / **Ctrl+X** / **Ctrl+V** en el cuadro de mensaje | **⌘C** / **⌘X** / **⌘V** | Copian, cortan y pegan el texto del mensaje |

Las revisiones como **¿Autorizar esta tarea?** y **¿Autorizar esta consulta?** solo se confirman con el ratón.

## Diálogos y formularios

| Atajo | macOS | Acción |
| --- | --- | --- |
| **Tab** / **Mayús+Tab** en el diálogo de conexión | **Tab** / **⇧Tab** | Campo siguiente o anterior |
| **Intro** en el diálogo de conexión | **↩** | **Conectar** |
| **Ctrl+C** en **Detalles** de un error de conexión | **⌘C** | **Copiar error** |
| **Intro** en **Detalles** | **↩** | **Volver** |
| **Intro** en un diálogo de un solo campo (**Ir a la línea**, **Filtrar objetos**, **Nueva base de datos**, diálogos de Git, **Ajustes**) | **↩** | Aceptar |
| **Tab** en **Ajustes** | **Tab** | Pasa de **ID del modelo** a la clave API y viceversa |
| **Esc** | **Esc** | Cierra el diálogo sin cambios |

::: warning Las confirmaciones necesitan un clic
**Intro** nunca confirma un diálogo de confirmación. **Ejecutar en Producción**, **Ejecutar de todos modos**, **Aplicar en Producción**, **Confirmar transacción**, **Revertir transacción**, **Eliminar**, **Confiar**, **Borrar todo** y **Revertir y salir** solo se ejecutan cuando haces clic en ellos. **Esc** cierra esos diálogos sin hacer nada.
:::

## Acciones del ratón con un modificador

| Acción | Resultado |
| --- | --- |
| Doble clic en un servidor desconectado en el Explorador de objetos | Lo vuelve a conectar |
| Clic derecho en un servidor, una base de datos o un objeto | Abre su menú contextual. Consulta [Menús](/es/reference/menus). |
| **Mayús**+clic en el editor | Amplía la selección |
| **Mayús**+clic en la cuadrícula | Selecciona un rango de celdas |
| **Mayús** + rueda | Desplazamiento horizontal en el editor, la cuadrícula y la vista JSON |
