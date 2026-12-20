---
title: Límites
description: Todos los límites de tamaño, filas, tiempo y cantidad de SQL Studio, desde los 4 MiB del editor y el tiempo de espera de 60 segundos hasta los conjuntos de resultados, el JSON, los historiales, los planes de ejecución y las tareas del agente de IA.
---

# Límites

SQL Studio pone un tope a todo lo que lee, guarda o envía, para que un resultado, un plan o un archivo enorme nunca congele la ventana ni agote la memoria. Esta página reúne cada límite con su valor. Cuando se alcanza un límite, SQL Studio te lo dice: busca **(límite)** en la barra de estado, una nota en **Mensajes** o un mensaje en la barra de estado.

## Editor y archivos

| Qué | Límite | Cuando se alcanza |
| --- | --- | --- |
| Texto de una pestaña del editor | 4 MiB | Escribir, pegar, **Reemplazar todo** o **Formatear SQL** que lo superaría se rechaza con **El editor admite hasta 4 MiB por archivo.** |
| Archivo abierto con **Abrir archivo SQL…** | 4 MiB, UTF-8 | **El archivo supera los 4 MiB.** |
| Archivo SQL abierto desde el panel de Git | 4 MiB | **SQL file exceeds 4 MiB.** (este mensaje solo existe en inglés) |
| Un campo del diálogo de conexión | Una línea, 4096 bytes | **El campo debe caber en una línea de hasta 4096 bytes.** |
| Campos **Buscar** y **Reemplazar** | Una línea, 4096 bytes | Lo que escribas de más se ignora. |
| **Filtrar filas cargadas** | 4096 bytes | Lo que escribas de más se ignora. |
| Búsqueda del historial de consultas | 1024 bytes | Lo que escribas de más se ignora. |
| Nombre de la base en **Nueva base de datos** | 128 caracteres, sin caracteres de control | **Usa hasta 128 caracteres.** |

## Tiempos de espera

| Operación | Tiempo de espera |
| --- | --- |
| Cada lote de una ejecución del editor, una vista previa o un informe en SQL Server | 60 segundos |
| Un script, una vista previa o un informe en el ejemplo SQLite | Ninguno: el tiempo de espera de SQLite solo limita la espera por un bloqueo, que la única conexión en memoria del ejemplo nunca sufre. Pulsa **Esc** para detener una instrucción larga. |
| Cada lote de un plan estimado | 60 segundos |
| **Confirmar transacción** o **Revertir transacción** desde el distintivo **Transacción abierta** | 60 segundos |
| Activar `SHOWPLAN_XML`, `STATISTICS XML` o `STATISTICS IO, TIME` | 15 segundos |
| Volver a desactivarlos | 5 segundos. Si falla, SQL Studio cierra la sesión en lugar de dejarla en ese modo. |
| Leer `@@TRANCOUNT` después de una ejecución | 5 segundos |
| Una actualización del monitor de actividad en vivo: sus sesiones o su comprobación de permisos | 10 segundos |
| Una actualización de las consultas principales del monitor de actividad en vivo | 30 segundos |
| **Terminar sesión…**: la comprobación de la sesión y luego `KILL` | 10 segundos y luego 30 segundos |
| `CREATE DATABASE` desde **Nueva base de datos** | 180 segundos |
| Abrir una conexión con autenticación de Windows o de SQL Server | 15 segundos |
| Abrir una conexión con Microsoft Entra ID o Azure SQL | 120 segundos, para dejar tiempo al inicio de sesión y a la MFA |
| Un comando de Git | 180 segundos |
| Una solicitud a Ollama o a un proveedor de API | 120 segundos |
| Una tarea de IA sobre la base de datos | 10 minutos en total |

Un comando que agota su tiempo falla con el mensaje del controlador en **Mensajes**. Para trabajos más largos, divide el script o pagina los datos en SQL.

## Resultados

| Qué | Límite |
| --- | --- |
| Conjuntos de resultados por ejecución | 32. Los siguientes se omiten con **Se alcanzó el límite de resultados visibles.** en **Mensajes**. |
| Filas por conjunto de resultados | 1000. La barra de estado muestra **(límite)**. |
| Columnas por conjunto de resultados | 256 |
| Caracteres entre todos los conjuntos de una ejecución | Unos 4 000 000. Cada celda cuenta su longitud más 16. |
| Texto de una celda | 8192 unidades de código UTF-16, después `…` |
| Valor binario de una celda | 4096 bytes, mostrados como `0x` y 8192 dígitos hexadecimales, después `…` |
| Mensajes por ejecución | 250, de hasta 4096 caracteres cada uno |
| Primeras filas que se muestran mientras la consulta sigue | Tras 16 filas o 150 ms, lo que ocurra primero |
| **Limitar SELECT \* simple** | Un `SELECT * FROM esquema.objeto` aislado en SQL Server, de hasta 1024 caracteres, trae como máximo 1001 filas: 1000 más una para detectar el truncamiento |
| Vista previa de una tabla o vista | 20, 100 o 1000 filas (**Consulta → Vista previa de …**). 100 de forma predeterminada. |
| Vista JSON y **Copiar JSON** | 32 MiB de JSON. Si es más grande: **El JSON supera 32 MiB. Selecciona menos filas.** |

Cuando se acorta una celda, **Mensajes** dice **Se acortaron valores largos en el resultado N.** y el conjunto queda marcado como truncado. Ordenar, filtrar, los totales, **Copiar** y **CSV** trabajan solo con las filas cargadas.

::: tip ¿Necesitas más filas?
**Consulta → Exportar todas las filas…** (**Ctrl+Shift+E**) escribe todas las filas de todos los conjuntos de resultados en un archivo CSV, Excel o JSON. Consulta [Exportar todas las filas](#export-all-rows). Para trabajar con las filas en el propio SQL Studio, pagínalas en SQL, por ejemplo con `ORDER BY … OFFSET … ROWS FETCH NEXT … ROWS ONLY`, o agrégalas en el servidor.
:::

## Exportar todas las filas {#export-all-rows}

| Qué | Límite |
| --- | --- |
| Filas, conjuntos de resultados y columnas que se escriben | Ninguno: todas las filas de todos los conjuntos de resultados y todas las columnas |
| Un valor escrito | Completo, sin el límite de 8192 caracteres de la cuadrícula |
| Filas y conjuntos que muestra la cuadrícula durante una exportación | Los límites habituales de arriba |
| Filas por hoja de Excel | 1 048 576 con los nombres de las columnas. Un conjunto mayor continúa en otra hoja. |
| Texto en una celda de Excel | 32 767 caracteres; después se recorta. **Mensajes** cuenta los valores recortados. |
| Dígitos de un número guardado como número de Excel | 15 dígitos significativos. Los valores más largos se guardan como texto. |
| Nombre de una hoja de Excel | 31 caracteres |
| Actualizaciones del progreso | Unas cuatro por segundo |

Un archivo solo está completo cuando toda la ejecución termina bien. Consulta [Exportar todas las filas](/es/run/export).

## Historial de consultas

| Qué | Límite |
| --- | --- |
| Entradas | 500 |
| Texto entre todas las entradas | 4 MiB |
| Un script | 256 KiB. Un script más largo conserva su principio y `-- [SQL Studio history: script truncated]` (la marca siempre está en inglés): se puede copiar pero no volver a abrir. |
| Nombre del servidor y de la base de datos en una entrada | 1024 bytes cada uno |
| Error guardado en una entrada | Su primera línea, hasta 512 bytes |
| Archivo del historial | 28 MiB |

Las entradas más antiguas caducan primero. Consulta [Historial de consultas](/es/run/history).

## Parámetros de consulta

| Qué | Límite |
| --- | --- |
| Parámetros por ejecución | 100 |
| Un valor | Una línea, 64 KiB |
| `nvarchar(n)` | `n` de 1 a 4000 unidades de código UTF-16, o `max` |
| `varchar(n)` | `n` de 1 a 8000 caracteres, o `max` |
| `decimal(p,s)` | Precisión de 1 a 38, escala de 0 a la precisión |
| Campo del tipo | 40 bytes |
| Filas visibles a la vez | Hasta 8. Desplázate para ver más. |

Consulta [Parámetros de consulta](/es/run/parameters).

## Historial de chats

| Qué | Límite |
| --- | --- |
| Conversaciones | 50 |
| Texto entre todas las conversaciones | 8 MiB |
| Intercambios por conversación | 100 |
| Texto por conversación | 1 MiB |
| Archivo del historial | 56 MiB |

Las conversaciones más antiguas caducan primero. Consulta [Archivos y almacenamiento](/es/reference/files).

## Planes de ejecución

| Qué | Límite |
| --- | --- |
| Planes por ejecución | 256. Después: **Solo se muestran los primeros 256 planes.** |
| Un plan | 8 MiB de XML. Uno más grande muestra **plan demasiado grande para mostrarlo (más de 8 MiB, o 32 MiB en total)**. |
| Todos los planes de una ejecución | 32 MiB de XML |
| Instrucciones por plan | 2000 |
| Operadores por plan | 20 000. Por encima de cualquiera de las dos cifras, la fila del plan dice **solo las primeras instrucciones y operadores**. |
| Índices faltantes, conversiones y parámetros por instrucción | 64 de cada uno |
| Texto de la instrucción | Se conservan 4000 caracteres del plan. La pestaña **Plan** muestra los primeros 300 en una línea, y el resumen de **Explicar**, los primeros 2000. |
| Nombres de objetos, índices y operadores | 512 caracteres |
| Advertencia de estimación errónea | Las filas estimadas y las reales difieren en un factor de 10 o más |
| Resumen del plan enviado con **Explicar** | 16 KiB, marcado cuando se recorta |
| Referencias para **Comparar con la referencia** | Una a la vez, solo en memoria, sin su XML |

## Monitor de actividad en vivo

| Qué | Límite |
| --- | --- |
| Intervalo de actualización | 2, 5 o 10 segundos. 5 de forma predeterminada. |
| Sesiones por actualización | 500 |
| Texto SQL por sesión o consulta | Los primeros 65 536 caracteres |
| Consultas principales | 50, de las últimas 24 horas |
| Identificadores de sesión que admite **Terminar sesión…** | De 51 a 32 767, nunca la propia sesión de SQL Studio ni una sesión del sistema |

Consulta [Monitor de actividad en vivo](/es/explore/activity-monitor).

## Preguntar a la IA

| Qué | Límite |
| --- | --- |
| SQL enviado | 32 KiB. Una selección mayor: **Selecciona hasta 32 KiB de SQL para Preguntar a la IA.** |
| Esquema enviado | 16 KiB y 20 tablas o vistas, cortado en una tabla completa con una nota |
| Instrucción | Una línea, 2 KiB |
| Respuesta leída | 128 000 caracteres |
| SQL propuesto | 64 KiB, el primer bloque `sql` delimitado |
| Comparación alineada línea a línea | 2000 × 2000 líneas cambiadas. Por encima, la revisión muestra todas las líneas antiguas como quitadas y todas las nuevas como añadidas. |

Consulta [Preguntar a la IA](/es/editor/ask-ai).

## Asistente de IA

| Qué | Límite |
| --- | --- |
| Llamadas al modelo por tarea | 12, y una se reserva para la respuesta final cuando la tarea llega a su límite |
| Intentos de lectura por tarea del Agente | 8 |
| Tiempo por tarea | 10 minutos |
| Reintentos de una respuesta que el proveedor cortó | 2 |
| Vista previa de resultados compartida con el proveedor | 5 filas y 6 columnas por resultado, con los valores de más de 96 caracteres acortados, solo si eliges compartir |
| Intercambios recientes enviados con una pregunta nueva | 5, dentro de unos 96 000 caracteres |
| Mensaje que envías | 96 000 bytes |
| SQL adjunto con **Adjuntar pestaña** o **Adjuntar selección** | 32 KiB |
| Error adjunto con **Explicar con el asistente** | 8 KiB de error y 16 KiB de SQL, cada uno marcado cuando se recorta |
| Seguimiento con **Enviar vista previa** | 32 KiB entre pregunta, SQL y vista previa |
| ID del modelo en **Ajustes** | 128 bytes, sin espacios |

Cada llamada al modelo, incluidos los reintentos, puede contar para tu plan o tu cuota de API. Consulta [Modo Agente](/es/ai/agent).

## Análisis de T-SQL

| Qué | Límite |
| --- | --- |
| Script que se analiza mientras escribes | 4 MiB. Un script más grande no se analiza. |
| Hallazgos por script | 500 |
| Espera tras la última edición | Unos 600 ms |

Consulta [Análisis de T-SQL](/es/editor/analysis).

## Editar filas en la cuadrícula

| Qué | Límite |
| --- | --- |
| Filas que puedes editar | Las filas cargadas, como máximo 1000 por conjunto de resultados |
| Cambios por cada **Aplicar** | 5000 |
| Texto que escribes en una celda | 1 MiB, en una línea |
| Cada instrucción que ejecuta **Aplicar** en SQL Server | 30 segundos |
| Lectura de los metadatos de la tabla | 15 segundos |
| Una celda que no se puede editar | Los valores que se acortaron al cargarse: más de 8192 caracteres o 4096 bytes |

Consulta [Editar datos en la cuadrícula](/es/run/edit-data).

## Autocompletado

| Qué | Límite |
| --- | --- |
| Columnas leídas de un objeto | 4096 |
| Sugerencias en la lista | 200, ocho visibles a la vez |
| Script que se lee alrededor del cursor para encontrar los orígenes de `FROM` y `JOIN` | 256 KiB antes y después |

Las consultas de columnas solo se hacen mientras la conexión está libre y se guardan en caché por conexión, base de datos y objeto.

## Fragmentos

| Qué | Límite |
| --- | --- |
| Tus fragmentos | 200 |
| SQL de un fragmento | 64 KiB. Si es mayor: **Un fragmento admite de 1 byte a 64 KiB de SQL.** |
| Título | 80 caracteres, una línea |
| Prefijo | De 1 a 32 letras, dígitos o guiones bajos |
| Marcadores que recorre **Tab** | 64 por fragmento |
| `snippets.json` | 32 MiB |

Consulta [Fragmentos](/es/editor/snippets).

## Paleta de comandos

| Qué | Límite |
| --- | --- |
| Elementos de la lista | Las 200 mejores coincidencias, diez visibles a la vez |
| Texto de búsqueda | Una línea, 256 bytes |
| Entradas del historial de consultas que ofrece | Las 50 más recientes que se pueden abrir |
| Elementos elegidos hace poco que suben | 8, solo durante esta sesión |

Consulta [Paleta de comandos](/es/editor/palette).

## Gráficos {#graficos}

| Qué | Límite |
| --- | --- |
| Filas que lee un gráfico | Las filas cargadas que muestra la vista de **Resultados**: como máximo 1000 por conjunto de resultados. Un gráfico nunca vuelve a consultar. |
| Columnas Y | 8 en barras, líneas y áreas. 3 en dispersión. 1 en circular. |
| Porciones de un gráfico circular | 8. Si hay más, las más pequeñas se suman en **Otros**, con un aviso. |
| Categorías dibujadas | Aproximadamente una cada 3 píxeles de ancho. El resto: **Primeras N de M**. |
| Sumas y promedios exactos | 38 dígitos. Los totales mayores quedan fuera y se indican sobre el gráfico. |
| Marcadores en una línea | Todos los puntos hasta 30; a partir de ahí, solo el punto mostrado |

Consulta [Graficar resultados](/es/run/charts).

## Comparación de esquemas {#comparacion-de-esquemas}

| Qué | Límite |
| --- | --- |
| Objetos por lado | Unas 5000 tablas, vistas, funciones, procedimientos y desencadenadores |
| Definiciones de módulos por lado | 32 MB de texto |
| Cada consulta al catálogo | 120 segundos |
| Lados que se leen a la vez | Uno: el origen y después el destino, y cada uno ocupa solo su conexión |
| Script de sincronización | 4 MiB, el límite del editor |

Consulta [Comparar esquemas](/es/explore/schema-compare).

## Conexiones

| Qué | Límite |
| --- | --- |
| Operaciones por conexión | Una a la vez |
| Sesiones que se abren en segundo plano al iniciar | 3 a la vez, y un solo inicio de sesión de Microsoft a la vez |

## Git

| Qué | Límite |
| --- | --- |
| Salida de un comando de Git | 4 MiB |
| URLs de clonado y de remotos | Solo HTTPS, sin usuario, contraseña, consulta ni fragmento |

## Siguientes pasos

- [Archivos y almacenamiento](/es/reference/files) explica dónde viven los historiales.
- [Preguntas frecuentes](/es/reference/faq) cubre qué hacer cuando llegas a un tiempo de espera o a un límite de filas.
