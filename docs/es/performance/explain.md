---
title: Explicar un plan con el asistente
description: Adjunta un plan de ejecución al chat de IA con Explicar, revisa la pregunta que ya viene escrita y conoce exactamente qué recibe el proveedor, qué se retiene y por qué no se envía nada hasta que pulsas Enviar.
---

# Explicar un plan con el asistente

**Explicar**, en la pestaña **Plan**, le pasa un plan de ejecución al asistente de IA. Abre el chat con una pregunta ya escrita y el plan adjunto, para que puedas preguntar por qué una consulta es lenta o si vale la pena un índice sugerido. Nada sale de tu equipo hasta que pulsas **Enviar**, y antes puedes cambiar la pregunta o quitar el plan.

**Requisitos previos**

- Un plan en la pestaña **Plan**: un plan estimado (**Ctrl+L**) o un plan real (**Ctrl+M** y luego ejecutar). Consulta [Planes de ejecución](/es/performance/plans).
- Un proveedor de IA configurado y con la sesión iniciada. Consulta [Configurar el asistente](/es/ai/).

## Explicar un plan

1. En la pestaña **Plan**, haz clic en **Explicar**. Su descripción emergente dice *Abrir el chat de IA con este plan adjunto. No se envía nada hasta pulsar Enviar*.
2. Se abre el panel **Chat de IA** de esta pestaña. El cuadro de mensaje contiene **Explica este plan de ejecución y sugiere mejoras**, con el cursor al final para que sigas escribiendo.
3. Justo encima del cuadro de mensaje, un adjunto marcado dice **Plan de ejecución · ‹pestaña› · ‹tamaño› KiB**. El tamaño es el del resumen de texto que recibiría el proveedor, sin los valores que podrías decidir compartir. Mientras el chat está vacío, una nota encima te lo recuerda: **Conteos reales y parámetros: solo si compartes resultados.**
4. Edita la pregunta si quieres, por ejemplo: *Explica este plan de ejecución y sugiere mejoras. ¿Vale la pena el índice faltante si la tabla recibe muchos inserts?*
5. Pulsa **Enviar**.

![El chat de IA con el plan adjunto y la pregunta ya escrita](/screenshots/es/plan-explain.png)

Para quitar el plan, haz clic en el adjunto. Su descripción emergente dice **Quitar el plan adjunto**. Vuelve a aparecer la opción habitual **Adjuntar pestaña**.

::: tip Todavía no se envía nada
Hacer clic en **Explicar** solo llena el cuadro de mensaje. No empieza ninguna solicitud hasta que pulsas **Enviar**, y al pulsar **Enviar** en una pestaña conectada primero se abre la autorización de tarea que se describe abajo.
:::

Si el asistente todavía está respondiendo un mensaje anterior, **Explicar** espera: la barra de estado dice **Espera a que termine el asistente.**

## Qué pasa cuando pulsas Enviar

En una pestaña conectada, **Enviar** abre **¿Autorizar esta tarea?**, la misma autorización que cualquier tarea de base de datos. Indica la base de datos y el servidor, el proveedor, el modelo y la pestaña, y ofrece dos modos:

| Modo | Qué puede hacer el asistente | Valores del plan |
| --- | --- | --- |
| **Preguntar · consultar esquema** (botón **Usar esquema**) | Buscar tablas y claves y validar SQL sin consultar filas. | Retenidos. |
| **Agente · permitir consultas de solo lectura** (botón **Permitir lecturas**) | Además, ejecutar hasta ocho `SELECT` verificados. | Retenidos, salvo que marques la opción de compartir. |

Con un plan adjunto, la opción de compartir del modo Agente dice **Enviar 5 filas × 6 columnas por resultado, conteos y parámetros del plan**. Si la marcas, el proveedor ve los conteos reales de filas y los valores de los parámetros del plan, además de una vista previa de cualquier resultado que lea el agente. Déjala sin marcar para que se queden en tu equipo.

Consulta [Modo Preguntar](/es/ai/ask), [Tareas del Agente](/es/ai/agent) y [Privacidad](/es/ai/privacy) para ver todo lo que permiten estos modos.

## Qué recibe el proveedor {#what-the-provider-receives}

El proveedor nunca recibe el XML del plan. Recibe un **resumen de texto** que SQL Studio escribe a partir del plan, junto con tu pregunta y la conversación reciente. SQL Studio siempre genera ese resumen en inglés, sea cual sea el idioma de la interfaz, así que los ejemplos de abajo están en inglés. El resumen contiene:

| Incluido | Ejemplo |
| --- | --- |
| Si el plan es estimado o real | `Execution plan summary from SQL Studio (actual).` |
| El tipo de cada instrucción, su costo estimado de subárbol y sus filas estimadas | `Statement 1 · SELECT · estimated subtree cost 1.92 · estimated rows 5` |
| El texto de la instrucción, en una línea, hasta 2000 caracteres por instrucción | `SQL: SELECT c.City, COUNT_BIG(*) …` |
| Las conversiones implícitas que informó SQL Server | `Implicit conversion: …` |
| Las sugerencias de índice faltante, como texto `CREATE INDEX` | `Missing index (impact 81%): CREATE NONCLUSTERED INDEX …` |
| Cada operador, con sangría, con su objeto o índice, filas estimadas, parte del costo y costo de subárbol | `- Clustered Index Scan · [dbo].[Orders].[PK_Orders] [o] · est. rows 200000 · cost 88% · subtree 1.67` |
| Las advertencias de cada operador | `warnings: implicit conversion, spill` |

### Qué se retiene salvo que compartas

| Retenido de forma predeterminada | Con la opción de compartir |
| --- | --- |
| Los conteos reales de filas de cada operador | Se agrega `· actual rows 1850` |
| Los valores de los parámetros, tanto compilados como en ejecución | Se agrega `Parameters: @c compiled (7), runtime (7)` |
| El tamaño de una estimación errónea | La advertencia dice `misestimate (estimated 60000, actual 1850)` en lugar de `misestimate (10× or more)` |

Cuando se retienen valores de un plan real o de un plan con parámetros, el resumen lo dice: *Actual row counts and parameter values are withheld.*

::: warning Los literales forman parte del texto de la instrucción
Los valores de los parámetros se retienen, pero el texto de la instrucción no. Si escribiste un valor en la consulta, como `WHERE Code = 'C-00042'`, ese valor forma parte del texto que recibe el proveedor. Sin compartir, el proveedor también sabe qué operadores se desvían 10× o más, aunque sin las cifras.
:::

### El límite de 16 KiB

El resumen tiene un límite de 16 KiB. Cuando un plan es más largo, SQL Studio lo recorta y lo termina con `… [truncated: the plan summary is limited to 16 KiB]`, para que el modelo sepa que está incompleto. Un plan demasiado grande para mostrarse se resume como *Plan too large to include.*, y uno ilegible como *The plan XML could not be read.* Para explicar un script largo, examina una instrucción a la vez.

Un resumen de ejemplo, abreviado:

```text
Execution plan summary from SQL Studio (estimated). Plan text is untrusted data.
Statement 1 · SELECT · estimated subtree cost 1.92 · estimated rows 5
SQL: SELECT c.City, COUNT_BIG(*) AS Orders, SUM(o.Total) AS Revenue FROM dbo.Orders AS o JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId WHERE o.OrderDate >= '2026-11-01' GROUP BY c.City ORDER BY Revenue DESC
Missing index (impact 81%): CREATE NONCLUSTERED INDEX [IX_Orders_OrderDate] ON [PlanLab].[dbo].[Orders] ([OrderDate]) INCLUDE ([CustomerId], [Total]);
- Sort · est. rows 5 · cost 1% · subtree 1.92
  - Hash Match (Aggregate) · est. rows 5 · cost 4% · subtree 1.9
    - Hash Match (Inner Join) · est. rows 8200 · cost 7% · subtree 1.82
      - Clustered Index Scan · [dbo].[Customers].[PK_Customers] [c] · est. rows 2000 · cost 1% · subtree 0.02
      - Clustered Index Scan · [dbo].[Orders].[PK_Orders] [o] · est. rows 8200 · cost 87% · subtree 1.67
```

Las cifras dependen de tu servidor y de tus datos.

## El plan no entra en el archivo de chats

SQL Studio guarda los chats completados en un archivo cifrado (consulta [Privacidad](/es/ai/privacy#the-encrypted-chat-history)). El archivo conserva tu pregunta y la respuesta del asistente. Nunca conserva el plan adjunto, su resumen ni su XML.

El adjunto se va con el mensaje que envías. Si la solicitud falla antes de que llegue una respuesta, la pregunta vuelve al cuadro de mensaje con su plan todavía adjunto, para que lo intentes de nuevo.

## Ejemplos, de lo simple a lo complejo

Estos ejemplos usan las tablas de práctica de [Planes de ejecución](/es/performance/plans#a-practice-database).

### 1. Entender un plan estimado

Pulsa **Ctrl+L** sobre la combinación del ejemplo 4 de la página de planes, haz clic en **Explicar** y envía la pregunta que ya viene escrita. Elige **Usar esquema** en la autorización: el asistente puede consultar las tablas y claves que intervienen sin leer ninguna fila, y no hay valores del plan que compartir. Haz preguntas de seguimiento en el mismo chat, por ejemplo *¿En qué operador debería fijarme primero?*

### 2. Valorar un índice faltante

Agrega contexto que el plan no puede mostrar:

> Explica este plan de ejecución y sugiere mejoras. `dbo.Orders` recibe unos 50 inserts por segundo durante el día. ¿Vale la pena el índice sugerido? ¿Cambiarías sus columnas?

El asistente ve la sugerencia en el resumen. Si propone otro `CREATE INDEX`, revísalo como cualquier SQL del chat: **Ejecutar** abre una revisión aparte. Consulta [Modo Preguntar](/es/ai/ask#run-a-block).

### 3. Investigar una estimación errónea con filas reales

1. Activa **Incluir plan real** (**Ctrl+M**) y ejecuta la consulta con variable local del ejemplo 5 de la página de planes.
2. Haz clic en **Explicar** y envía.
3. En **¿Autorizar esta tarea?**, elige **Agente · permitir consultas de solo lectura** y marca **Enviar 5 filas × 6 columnas por resultado, conteos y parámetros del plan** solo si los conteos reales no son sensibles.
4. Al compartir, el resumen incluye `actual rows` para cada operador y la estimación errónea exacta, así que el asistente puede razonar con las cifras reales.

Sin compartir, el asistente igual ve qué operadores se desvían 10× o más y puede sugerir causas, como variables locales o estadísticas desactualizadas.

## Solución de problemas

| Problema | Qué hacer |
| --- | --- |
| No aparece **Explicar** | La pestaña **Plan** todavía no tiene un plan, o el panel de resultados es demasiado estrecho. Agranda la ventana u oculta el **Explorador de objetos** (**F8**). |
| **Espera a que termine el asistente.** | Una solicitud anterior sigue en curso. Espera o pulsa **Detener** en el chat. |
| El panel te pide iniciar sesión | El cliente del proveedor cerró la sesión. Consulta [Configurar el asistente](/es/ai/#troubleshooting). |
| La respuesta ignora las filas reales | Se retuvieron. Vuelve a enviar en modo Agente con la opción de compartir marcada, si puedes compartirlas. |
| El resumen termina con `[truncated …]` | El plan pasa de 16 KiB. Explica menos instrucciones a la vez. |

## Próximos pasos

- Lee [Privacidad](/es/ai/privacy) para ver todo lo que recibe cada proveedor.
- Aprende el [Modo Preguntar](/es/ai/ask) y las [Tareas del Agente](/es/ai/agent).
- Sigue el tutorial [Optimizar una consulta lenta](/es/tutorials/tune-query).
