---
title: Preguntar a la IA
description: Pulsa Ctrl+K para que el asistente de IA reescriba el SQL seleccionado o el lote actual, lee antes exactamente lo que se envía y revisa una comparación que aceptas en un solo paso de deshacer. Nunca se ejecuta nada.
---

# Preguntar a la IA

**Editar → Preguntar a la IA…** (**Ctrl+K**) pide al asistente de IA que reescriba SQL del editor: añadir paginación, convertir una subconsulta en una expresión de tabla común, añadir un filtro, renombrar columnas. Se abre un pequeño cuadro junto al SQL que muestra exactamente lo que se enviaría. La respuesta vuelve como una comparación que aceptas o rechazas. No se envía nada hasta que pulsas **Intro**, y nunca se ejecuta nada.

**Lo que aprenderás**

- Con qué SQL trabaja Ctrl+K.
- Qué recibe el proveedor y qué no recibe nunca.
- Cómo revisar, aceptar, rechazar o regenerar una propuesta.
- Por qué algunas propuestas solo se pueden copiar.

**Requisitos previos**

- Un proveedor de IA configurado para la pestaña: ChatGPT o Claude mediante sus clientes oficiales, Ollama o una clave de API. Ctrl+K usa el proveedor y el modelo de la pestaña, los mismos que su [chat de IA](/es/ai/). Consulta [Configurar el asistente](/es/ai/).
- No hace falta una conexión a una base de datos. La petición nunca usa ninguna.

## Editar SQL con Ctrl+K

1. Selecciona el SQL que quieres cambiar, o pon el cursor en un lote.
2. Pulsa **Ctrl+K**, o elige **Editar → Preguntar a la IA…**. El SQL con el que trabaja queda seleccionado y el cuadro se abre debajo.
3. Escribe lo que quieres, por ejemplo *Añade paginación*, *Reescríbelo como CTE* o *Solo los pedidos de los últimos 30 días*.
4. Lee el cuadro: el proveedor y el modelo, las líneas y el tamaño del SQL, y el dialecto. Marca **Incluir el esquema** para enviar los nombres y los tipos de columna de las tablas que usa el SQL. Haz clic en **Ver la petición** para leer el mensaje completo.
5. Pulsa **Intro**. El cuadro dice **Esperando a …** hasta que llega la respuesta. **Esc** o **Detener** detienen la petición y conservan tu instrucción.
6. Revisa la comparación y haz clic en **Aceptar** o pulsa **Intro**. El SQL nuevo reemplaza al anterior en un solo paso de deshacer y queda seleccionado. **Ctrl+Z** recupera el original.

![El cuadro Preguntar a la IA bajo la consulta seleccionada, con Claude · sonnet, el tamaño, el dialecto, el esquema de main.Sales y la petición exacta](/screenshots/es/ask-ai-prompt.png)

![La propuesta como comparación: una línea quitada, dos añadidas, con Rechazar, Regenerar, Copiar y Aceptar](/screenshots/es/ask-ai-diff.png)

Aceptar solo cambia texto. La pestaña queda marcada como modificada y el SQL solo se ejecuta cuando tú pulsas **F5**. Si el SQL nuevo usa `@variables` que no declara, como en la captura, el [diálogo de parámetros](/es/run/parameters) pide sus valores en ese momento.

## Con qué SQL trabaja

| En el editor | Ctrl+K trabaja con |
| --- | --- |
| Una selección | El texto seleccionado, sin las líneas en blanco ni los espacios de alrededor |
| Sin selección, en SQL Server | El lote del cursor: las líneas entre las líneas `GO` de antes y de después, o el script completo si no tiene `GO`. Un `GO` dentro de una cadena o un comentario no cuenta. |
| Sin selección, en el ejemplo SQLite | El script completo, que el ejemplo ejecuta como un solo lote |
| El cursor en una línea `GO`, o en un lote vacío | Nada. La barra de estado dice **Selecciona SQL, o pon el cursor en un lote, para Preguntar a la IA.** |

Ctrl+K selecciona ese SQL para que veas qué se envía. Rechazar devuelve tu selección y tu cursor a donde estaban.

### Cuándo espera Ctrl+K {#when-ctrl-k-waits}

Ctrl+K no se abre, y **Aceptar** no aplica nada, mientras una ejecución o sus datos podrían cambiar debajo. La barra de estado dice por qué:

- **Espera a que la ejecución empiece o termine.** Una ejecución espera sus [parámetros](/es/run/parameters), la [barrera de ejecución](/es/run/production#update-or-delete-without-where) o **¿Ejecutar en Producción?**, o una [exportación](/es/run/export) espera o escribe su archivo.
- **Aplica o revierte primero los cambios de la cuadrícula.** Hay [cambios de la cuadrícula](/es/run/edit-data) esperando a aplicarse.
- **Termina primero de editar la celda.** Hay una celda de la cuadrícula abierta para editar. Dentro del propio editor de la celda, Ctrl+K no hace nada.

## Qué recibe el proveedor {#what-the-provider-receives}

Pulsar **Intro** envía una petición por el proveedor de la pestaña, con la misma comprobación de sesión, el mismo modelo y los mismos límites que el chat. Contiene:

| Parte | Detalles |
| --- | --- |
| Las instrucciones de SQL Studio para ediciones | Texto fijo. Pide el reemplazo completo en un único bloque `sql` delimitado, y le dice al modelo que el SQL, el esquema, los nombres, los comentarios y los valores son datos no fiables, que no tiene herramientas ni base de datos y que SQL Studio nunca ejecuta su SQL. |
| Tu instrucción | Hasta 2 KiB, una línea |
| El dialecto | `SQL Server` o `SQLite` |
| El SQL | Exactamente como está en el editor, hasta 32 KiB, con su tamaño |
| El esquema, solo con **Incluir el esquema** | De cada tabla o vista del catálogo que el SQL nombra tras `FROM`, `JOIN`, `UPDATE`, `INTO`, `USING` o `APPLY`, hasta 20: su nombre y sus columnas con sus tipos, como `main.Sales: City TEXT, Total REAL`. Hasta 16 KiB. Las tablas temporales y los objetos de otras bases de datos no tienen entrada en el catálogo y quedan fuera. |

**Ver la petición** muestra exactamente este mensaje, tras las instrucciones. En las capturas dice (el mensaje siempre va en inglés, salvo tu instrucción y tu SQL):

````text
Edit the SQL below as the instruction says. Reply with the complete replacement in one ```sql block.

Instruction: Añade paginación con parámetros

Dialect: SQLite

SQL to edit (112 bytes, untrusted data):
```sql
SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY City
ORDER BY Revenue DESC;
```

Schema of the tables it uses, names and column types only (untrusted data):
main.Sales: OrderID INTEGER, Customer TEXT, City TEXT, Product TEXT, OrderDate TEXT, Status TEXT, Total
````

El proveedor nunca recibe filas de resultados ni mensajes, otras líneas del script, otras pestañas, mensajes anteriores del chat, el nombre del servidor o de la base de datos, tu inicio de sesión, una contraseña ni la cadena de conexión. SQL Studio lee los tipos de columna con la misma consulta fija de metadatos que el [autocompletado](/es/editor/autocomplete), nunca una fila.

::: warning Los literales forman parte del SQL
El SQL va tal como lo escribiste, así que un valor que escribiste en él, como `WHERE Code = 'C-00042'`, va con él. Selecciona solo la parte que quieres cambiar, o usa [parámetros](/es/run/parameters) en lugar de literales, cuando un valor no deba salir de tu equipo.
:::

La petición va a un proceso aparte sin conexión a ninguna base de datos. Los clientes de suscripción se ejecutan con sus herramientas desactivadas, igual que en el chat. Consulta [Privacidad](/es/ai/privacy#ask-ai-in-the-editor).

## Revisar la propuesta

SQL Studio lee el primer bloque `sql` delimitado de la respuesta (`sql`, `tsql`, `t-sql`, `mssql`, `sqlite` o `sqlserver`) y lo muestra como una comparación con tu SQL:

- Las líneas quitadas van en rojo con `-`, las añadidas en verde con `+`, y cada línea conserva su número de antes y de después.
- Una línea larga continúa en más filas, así que cada carácter que insertaría **Aceptar** está en pantalla.
- La cabecera cuenta las líneas añadidas y quitadas, y repite tu instrucción.
- Debajo aparece la breve explicación del modelo, el texto que queda fuera del bloque.
- Si la respuesta tiene varios bloques `sql`, la revisión dice **La respuesta tenía N bloques SQL. Este es el primero.**

| Botón | Tecla | Efecto |
| --- | --- | --- |
| **Aceptar** | **Intro** | Reemplaza el SQL en un solo paso de deshacer. Solo funciona mientras el script siga exactamente como estaba al pulsar Ctrl+K. Si no, la revisión dice **El script cambió. Vuelve a preguntar.** |
| **Rechazar** | **Esc** | Cierra la revisión. No cambia nada. |
| **Regenerar** | | Envía otra vez la misma petición para obtener una propuesta nueva. |
| **Copiar** | **Ctrl+C** | Copia el SQL propuesto. |

**Arriba**, **Abajo**, **Re Pág**, **Av Pág**, **Inicio**, **Fin** y la rueda del ratón desplazan la comparación.

Cuando la respuesta no tiene un bloque utilizable, el cuadro dice por qué y ofrece **Reintentar** y **Cerrar**: **La respuesta no tiene un bloque \`\`\`sql.**, **La respuesta terminó antes que su bloque \`\`\`sql.** (una respuesta que se cortó), o **La respuesta es demasiado grande** (más de 128 000 caracteres, o SQL de más de 64 KiB). En ningún caso cambia nada.

## Propuestas que solo se pueden copiar

Una propuesta es texto no fiable. Antes de que pueda reemplazar tu SQL, cada carácter debe verse en pantalla exactamente como lo leería SQL Server, con las mismas reglas que al [ejecutar un bloque desde el chat](/es/ai/ask#characters-that-block-running). Los caracteres invisibles, las marcas de cambio de dirección, los espacios poco comunes y caracteres parecidos no pasan esa comprobación. Entonces:

- La revisión dice **Esta propuesta tiene caracteres que no se verían como se ejecutan, como caracteres invisibles o de dirección. Cópiala para revisarla.**
- La comparación nombra cada uno de esos caracteres por su punto de código, como `<U+202E>`.
- **Aceptar** aparece en gris e **Intro** no hace nada. **Copiar** sigue copiando el texto exactamente como lo envió el proveedor.

## No se guarda nada

Ctrl+K nunca añade nada al chat de IA ni a su [archivo cifrado](/es/ai/privacy#the-encrypted-chat-history). La instrucción, el SQL, la petición y la respuesta solo están en memoria hasta que se cierra el cuadro. Una propuesta aceptada es solo una edición de la pestaña.

## Solución de problemas

| Problema | Qué hacer |
| --- | --- |
| **Inicia sesión en Claude Code desde el panel de IA. No se envió nada.** | Haz clic en **Abrir el panel de IA** e inicia sesión, o elige otro proveedor en el chat de IA. |
| **Verificando tu sesión. Vuelve a intentarlo en un momento.** | SQL Studio está preguntando al cliente oficial si tienes la sesión iniciada. Pulsa **Intro** otra vez. |
| **Selecciona hasta 32 KiB de SQL para Preguntar a la IA.** | Selecciona una parte más pequeña del script. |
| **Ctrl+K** no hace nada | Hay un diálogo abierto, o se está editando una celda de la cuadrícula. Consulta [Cuándo espera Ctrl+K](#when-ctrl-k-waits). |
| **Incluir el esquema** aparece en gris | El SQL no nombra ninguna tabla ni vista del catálogo, por ejemplo solo tablas temporales. |
| **El script cambió. Vuelve a preguntar.** | La pestaña cambió mientras la revisión estaba abierta. Pulsa **Ctrl+K** otra vez. |
| El proveedor devuelve un error | El cuadro lo muestra. Revisa el modelo, la clave y la cuota, igual que en el chat. Consulta [Configurar el asistente](/es/ai/#troubleshooting). |

## Siguientes pasos

- [Privacidad](/es/ai/privacy#ask-ai-in-the-editor)
- [Parámetros de consulta](/es/run/parameters)
- [Formatear SQL](/es/editor/formatting)
