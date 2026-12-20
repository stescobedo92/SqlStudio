---
title: Modo Preguntar
description: Pregunta al asistente sobre tu SQL, adjunta la pestaña actual o una selección, lee respuestas con formato, copia o inserta bloques SQL y ejecuta un bloque solo después de revisarlo entero con Permitir una vez.
---

# Modo Preguntar

**Preguntar** es el modo de conversación del asistente. Úsalo para que te explique una consulta, te escriba una nueva, encuentre un error o te ayude a comprobar una idea. En una pestaña conectada, el asistente también puede consultar tu esquema y validar el SQL que propone, sin leer ninguna fila. Nada de lo que escribe se ejecuta solo: un bloque SQL se ejecuta únicamente después de que abras su revisión y elijas **Permitir una vez**.

**Requisitos previos**

- Un proveedor configurado y listo. Consulta [Configurar el asistente](/es/ai/).
- Una conexión, si quieres respuestas comprobadas contra tu esquema o ejecutar un bloque. El ejemplo SQLite sirve.

## Haz una pregunta

1. Abre **Chat IA** en la barra de herramientas.
2. Selecciona **Preguntar** arriba del chat. A su lado, un icono verde de base de datos muestra la base activa, o un botón **Conectar** si la pestaña no está conectada.
3. Si quieres, adjunta SQL (consulta [Adjunta la pestaña actual o una selección](#attach-the-current-tab-or-a-selection)).
4. Escribe en **Escribe una pregunta…** y pulsa **Enviar** (o **Intro**).

![El chat de IA en modo Preguntar con una respuesta con formato y un bloque SQL](/screenshots/es/ai-ask.png)

Lo que pasa después depende de la conexión:

| La pestaña está | Al pulsar **Enviar** |
| --- | --- |
| Sin conexión | La pregunta va directamente al proveedor, con tu adjunto si lo hay. |
| Conectada | Se abre **¿Autorizar esta tarea?** con **Preguntar · consultar esquema** seleccionado. Elige **Usar esquema**. |

### Usar esquema

Con **Usar esquema**, el asistente trabaja sobre la base conectada para esta única pregunta. Puede:

- buscar tablas, vistas y columnas por nombre,
- describir hasta cuatro tablas a la vez, con sus columnas, tipos de datos, claves primarias y claves foráneas declaradas, y
- validar el SQL que propone. SQL Studio comprueba la instrucción contra la base de datos sin leer filas. Si una columna o una tabla no existe, el asistente recibe el número de error y corrige su SQL.

No puede ejecutar consultas ni ver tus datos. Su respuesta termina con la consulta verificada en un bloque SQL. El diálogo también muestra la base de datos, el servidor, el proveedor, el modelo y la pestaña: revísalos antes de aceptar. Si seleccionas **Agente · permitir consultas de solo lectura**, el chat pasa al modo Agente; consulta [Tareas del Agente](/es/ai/agent).

### Mientras el asistente responde

La parte inferior del panel muestra la etapa actual, como **Verificando sesión**, **Enviando pregunta**, **Pensando** o **Redactando respuesta**, y el tiempo transcurrido. La respuesta aparece a medida que el proveedor la escribe. **Pensando** solo nombra una etapa que el cliente comunica: el razonamiento interno nunca se muestra.

**Detener** cancela la petición. Tu pregunta vuelve al cuadro de mensaje para que la edites y la reenvíes.

## Adjunta la pestaña actual o una selección {#attach-the-current-tab-or-a-selection}

Debajo de la conversación, una fila con casilla te ofrece tu SQL:

| Etiqueta | Comparte |
| --- | --- |
| **Adjuntar pestaña · ‹pestaña›** | El script completo de la pestaña actual. |
| **Adjuntar selección · ‹pestaña›** | Solo el texto seleccionado, cuando tienes una selección. |

Haz clic en la fila para marcarla. El adjunto viaja solo con el siguiente mensaje y después la casilla se desmarca. Está limitado a 32 KiB (*Selecciona hasta 32 KiB de SQL.*). El mensaje en sí puede tener hasta 96 000 bytes.

Cada mensaje lleva además hasta cinco intercambios recientes de la conversación de esta pestaña, así que puedes hacer preguntas de seguimiento como *Ahora agrúpalo por mes*.

::: tip Nombra tus tablas
Si no adjuntas nada, nombra las tablas en tu pregunta. En una pestaña conectada, el asistente busca los nombres que mencionas. Si abriste la vista previa de una tabla en esta pestaña, el asistente también sabe a qué tabla te refieres con "esta tabla".
:::

## Lee la respuesta

Las respuestas se muestran como Markdown con formato: títulos, **negrita**, *cursiva*, `código en línea`, listas con viñetas y numeradas, listas de tareas, citas, tablas y separadores. Los enlaces aparecen en color pero nunca se abren, las imágenes nunca se cargan y el HTML no se interpreta.

Los bloques de código tienen una cabecera con su lenguaje y hasta tres botones:

| Botón | Texto al pasar el ratón | Qué hace |
| --- | --- | --- |
| Copiar | **Copiar bloque de código** | Copia el bloque. Está en todos los bloques. |
| Insertar | **Insertar SQL en el editor** | Inserta el SQL en la posición del cursor de la pestaña actual. Nunca lo ejecuta. |
| **Ejecutar** | **Revisar SQL antes de ejecutar** | Abre la revisión de este bloque. Consulta [Ejecuta un bloque](#run-a-block). |

Los bloques SQL tienen resaltado de sintaxis. **Insertar** y **Ejecutar** solo aparecen en un bloque SQL completo: un bloque marcado como `sql`, `t-sql`, `tsql`, `mssql`, `sqlite` o `sqlserver`, con su cierre, que no esté vacío y que solo contenga caracteres que la revisión puede mostrar (consulta [Caracteres que impiden ejecutar](#characters-that-block-running)). Un bloque que todavía se está escribiendo no tiene botones.

**Copiar**, en la parte inferior del panel, copia la última respuesta.

## Ejecuta un bloque {#run-a-block}

1. Haz clic en **Ejecutar** en un bloque SQL. Está disponible mientras la conexión está libre.
2. Se abre **¿Autorizar esta consulta?**. Muestra la base de datos y el servidor, luego el SQL exactamente como lo leerá SQL Server, y después el proveedor y el nivel de acceso: **Solo lectura** (en azul) o **Lectura y escritura** (en rojo).
3. Lee el SQL hasta el final. Si es más largo que el diálogo, **Permitir una vez** sigue desactivado y el diálogo dice **Desplázate hasta el final.** Desplázate con la rueda del ratón hasta que la última línea haya aparecido en pantalla. Si vuelves arriba para releerlo, **Permitir una vez** sigue disponible.
4. Haz clic en **Permitir una vez** para ejecutarlo, o en **Descartar** (o **Esc**) para cerrar la revisión. El teclado nunca elige **Permitir una vez** por ti: **Intro** no hace nada en este diálogo.

![La revisión ¿Autorizar esta consulta? con el SQL y el botón Permitir una vez](/screenshots/es/ai-run-block.png)

En el modo Preguntar, el diálogo añade **En modo Preguntar los resultados se quedan en SQL Studio.** y ejecuta el bloque en solo lectura.

### Qué significa solo lectura

Sin permiso para cambiar datos, SQL Studio ejecuta un bloque solo si es una única lectura:

- **SQL Server:** un lote, ejecutado una vez, con exactamente un `SELECT` y sin `INTO`. Rechaza orígenes de tabla que modifican datos, `NEXT VALUE FOR`, `OPENROWSET`, `OPENQUERY`, `OPENDATASOURCE`, lecturas masivas, tablas de otra base de datos o de un servidor vinculado y llamadas a métodos.
- **Ejemplo SQLite:** una instrucción que solo lee. `ATTACH`, `DETACH`, `PRAGMA` y `load_extension` se rechazan siempre.

Cualquier otra cosa se detiene con *Solo lectura requiere un SELECT. Revisa el SQL y autoriza cambios para ejecutar otros comandos.* Solo el modo Agente ofrece **Permitir cambios solo en este bloque**. Consulta [Tareas del Agente](/es/ai/agent#allow-changes-for-this-block-only).

### Dónde aparece el resultado

El resultado aparece en dos sitios:

- **En el chat**, como una vista previa corta: **Resultado · ‹base› · ‹tiempo› ms**, los nombres de las columnas y hasta 5 filas y 6 columnas, con los valores largos acortados. Un único valor se muestra en una sola línea. Cuando hay más, la vista previa termina con **Vista previa · Ver resultados**.
- **En la cuadrícula de Resultados**, completo, dentro de los [límites de resultados](/es/run/results) habituales.

El editor conserva tu script. En el modo Preguntar el resultado se queda en tu equipo: el proveedor no lo ve.

### Reglas de una ejecución revisada

- La autorización cubre solo este bloque, esta sesión y esta base de datos. Si la base cambió desde la pregunta, el chat dice **La base cambió. Pregunta de nuevo en esta base.**
- Si hay otra consulta en curso, el chat dice **Espera a que termine la consulta.**
- Las ejecuciones desde el chat no se registran en el [historial de consultas](/es/run/history). Tampoco usan la confirmación de Producción: esta revisión es la confirmación, así que lee en ella el servidor y la base de datos. Consulta [Protección de Producción](/es/run/production).
- Cada ejecución necesita su propia autorización, incluidos los bloques de un chat que vuelves a abrir desde **Historial**.

## Caracteres que impiden ejecutar {#characters-that-block-running}

La revisión debe mostrar cada carácter tal como lo lee SQL Server. Un bloque SQL solo puede ejecutarse desde el chat si contiene letras, dígitos, signos de puntuación, símbolos, espacios normales, tabuladores y saltos de línea, con un máximo de tres marcas combinadas sobre una letra. El texto de derecha a izquierda está permitido y se muestra en el orden en que se ejecuta.

Un bloque pierde **Ejecutar** e **Insertar** si contiene, por ejemplo:

| Carácter | Por qué |
| --- | --- |
| Caracteres invisibles o de ancho cero, como U+200B y la marca de orden de bytes | Cambian el SQL sin verse. |
| Marcas y forzados de dirección, como U+200E, U+200F, U+202E y U+2066–U+2069 | Pueden reordenar lo que ves. |
| Un retorno de carro suelto, U+2028 o U+2029 | SQL termina ahí un comentario `--` mientras la pantalla no muestra un salto de línea. |
| Espacios distintos de U+0020, como el espacio de no separación | SQL Server no los lee como espacios. |
| Más de tres marcas combinadas sobre una letra, o marcas envolventes | Se dibujan encima de las líneas vecinas. |
| Letras que no dibujan nada, como el relleno hangul, y selectores de variación | Son invisibles. |
| Algunos glifos muy anchos, puntos de código de uso privado y sin asignar | El diálogo no puede mostrarlos de forma fiable. |

Un bloque así conserva **Copiar**. Si te fías de él, pégalo en el editor, revísalo ahí y ejecútalo tú.

## Enviar vista previa

En el modo Preguntar, los resultados se quedan en tu equipo. En el modo Agente, después de una ejecución revisada que termina bien, aparece **Enviar vista previa** en la parte inferior del panel. Envía al proveedor tu pregunta original, el SQL y una vista previa de hasta 5 filas y 6 columnas (los valores de más de 96 caracteres se acortan), para que el asistente responda a partir del resultado. Todo el contexto está limitado a 32 KiB. También puedes marcar la opción de compartir en la revisión para que se envíe automáticamente tras la ejecución. Consulta [Privacidad](/es/ai/privacy).

## Ejemplos, de lo simple a lo complejo

Usan el ejemplo SQLite, que tiene `Customers`, `Products`, `Orders` y la vista `Sales`.

### 1. Explica una consulta

Pega esto en una pestaña, marca **Adjuntar pestaña** y pregunta *Explica esta consulta y cada columna del resultado.*

```sql
SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY City
ORDER BY Revenue DESC;
```

### 2. Escribe una consulta contra el esquema real

Con el ejemplo conectado, pregunta *¿Qué producto vendió más unidades en noviembre de 2026?* y elige **Usar esquema**. El asistente consulta `Orders` y `Products`, comprueba su SQL y responde con algo parecido a:

```sql
SELECT p.Product, SUM(o.Quantity) AS Units
FROM Orders AS o
JOIN Products AS p ON p.Id = o.ProductId
WHERE o.OrderDate >= '2026-11-01' AND o.OrderDate < '2026-12-01'
GROUP BY p.Product
ORDER BY Units DESC
LIMIT 1;
```

### 3. Ejecuta la respuesta

Haz clic en **Ejecutar** en el bloque, léelo, desplázate hasta el final y elige **Permitir una vez**. El producto más vendido aparece en el chat y en **Resultados**.

### 4. Arregla una consulta que falla

Selecciona una consulta que falla, marca **Adjuntar selección** y pregunta *¿Por qué falla esto y cómo lo arreglo?* Incluye en tu pregunta el error que aparece en **Mensajes**. Para una consulta que te propuso el asistente y que ejecutaste, **Corregir con agente** lo hace en un solo paso; consulta [Tareas del Agente](/es/ai/agent#fix-with-agent).

## Solución de problemas

| Mensaje o problema | Qué hacer |
| --- | --- |
| **Limita el mensaje a 96 000 bytes.** | Acorta la pregunta. |
| **Selecciona hasta 32 KiB de SQL.** | Adjunta una selección más pequeña. |
| Un bloque no tiene botón **Ejecutar** | El bloque no está marcado como SQL, está incompleto o tiene caracteres que impiden ejecutarlo. Usa **Copiar**. |
| **Ejecutar** aparece en gris | La conexión está ocupada o todavía hay una petición en curso. |
| **Espera a que termine la consulta.** | Otra consulta usa la conexión. Espera a que termine. |
| **La base cambió. Pregunta de nuevo en esta base.** | El bloque se escribió para otra base de datos. Vuelve a preguntar. |
| *Solo lectura requiere un SELECT…* | El bloque no es una única lectura. Revísalo o usa el modo Agente con **Permitir cambios solo en este bloque**. |
| **Vuelve a iniciar sesión.** | La sesión del proveedor terminó. Consulta [Configurar el asistente](/es/ai/). |

## Siguientes pasos

- Deja que el asistente consulte tu base de datos en las [Tareas del Agente](/es/ai/agent).
- Lee exactamente qué recibe cada proveedor en [Privacidad](/es/ai/privacy).
- [Explica un plan de ejecución](/es/performance/explain).
