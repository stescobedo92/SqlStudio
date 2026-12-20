---
title: Tutoriales
description: Una ruta de aprendizaje por SQL Studio, desde un primer informe con el ejemplo SQLite integrado hasta planes de ejecución, tareas del agente de IA y Git.
---

# Tutoriales

Cada tutorial es una tarea guiada que puedes terminar de una sola vez. Van desde un primer informe con el ejemplo integrado hasta optimizar una consulta con planes de ejecución y lanzar una tarea del agente de IA. Cada página indica su nivel, cuánto tarda, qué necesitas y qué tendrás al final, y luego avanza en pasos numerados con SQL que puedes ejecutar, puntos de control y errores frecuentes.

::: tip Por dónde empezar
Si nunca has usado SQL Studio, empieza por [Crear un informe con el ejemplo](/es/tutorials/sample-report). No necesita servidor, cuenta ni configuración: la conexión **Ejemplo local (SQLite)** se crea en el primer arranque.
:::

## Ruta de aprendizaje

| # | Tutorial | Nivel | Tiempo | Requisitos | Aprenderás |
| --- | --- | --- | --- | --- | --- |
| 1 | [Crear un informe con el ejemplo](/es/tutorials/sample-report) | <Badge type="tip" text="Principiante" /> | 20 min | Nada | `SELECT`, `WHERE`, `GROUP BY`, `ORDER BY` y `JOIN`, y después ordenar, filtrar, sumar y exportar en la cuadrícula de resultados |
| 2 | [Conectarse a LocalDB](/es/tutorials/localdb) | <Badge type="tip" text="Principiante" /> | 25 min | Windows | Instalar SQL Server Express LocalDB, conectarte con autenticación de Windows, crear una base de práctica y explorarla |
| 3 | [Escribir joins con autocompletado](/es/tutorials/joins-autocomplete) | <Badge type="warning" text="Intermedio" /> | 25 min | Tutorial 2 | Sugerencias de tablas y columnas, **Formatear SQL**, **Ir a la línea** tras un error, buscar y reemplazar |
| 4 | [Lotes y transacciones](/es/tutorials/batches-transactions) | <Badge type="warning" text="Intermedio" /> | 30 min | Tutorial 2 | `GO` y `GO 3`, tablas temporales, la insignia **Transacción abierta**, confirmar frente a revertir, anidamiento, desconexión y salida |
| 5 | [Trabajar con seguridad en Producción](/es/tutorials/production) | <Badge type="warning" text="Intermedio" /> | 20 min | Tutorial 2 | Etiquetas de entorno, la confirmación **Ejecutar en Producción** y un flujo vista previa → transacción → comprobación → confirmación |
| 6 | [Versionar scripts con Git](/es/tutorials/git-scripts) | <Badge type="warning" text="Intermedio" /> | 20 min | Git instalado | Iniciar o clonar un repositorio, guardar una pestaña en él, **Confirmar**, **Pull**, **Push** y la pregunta de confianza |
| 7 | [Optimizar una consulta lenta](/es/tutorials/tune-query) | <Badge type="danger" text="Avanzado" /> | 40 min | Tutorial 2 | Planes estimados y reales, estadísticas de E/S, conversiones implícitas, estimaciones erróneas, sugerencias de índices faltantes y **Explicar** |
| 8 | [Ejecutar una tarea del Agente](/es/tutorials/agent-task) | <Badge type="danger" text="Avanzado" /> | 30 min | Un proveedor de IA | Configurar el proveedor, **Preguntar** con esquema, una tarea de **Agente** con **Permitir lecturas**, **Actividad**, **Corregir con agente** y compartir datos |

Los tutoriales 3 a 5 y el 7 reutilizan la base `SqlStudioPractice` que creas en [Conectarse a LocalDB](/es/tutorials/localdb). También sirve cualquier SQL Server en el que puedas escribir, siempre que sea una instancia de **pruebas**: cada script crea sus propias tablas y ninguno toca objetos del sistema.

## ¿Qué motor usa cada tutorial?

El ejemplo integrado usa **SQLite** en memoria. Algunas funciones leen T-SQL con el analizador de SQL Server o le piden sus planes a SQL Server, así que necesitan una conexión real a SQL Server.

| Función | Ejemplo local (SQLite) | SQL Server y Azure SQL |
| --- | --- | --- |
| Ejecutar consultas, cuadrícula, JSON, CSV, historial | Sí | Sí |
| Explorador de objetos, vista previa de filas, **Generar script de tabla** | Tablas y vistas | Todas las carpetas e informes |
| Autocompletado | Sí | Sí |
| **Formatear SQL** (Ctrl+Shift+F) | El script queda como está | Sí |
| Separadores de lote `GO` | No: el script se envía como una sola lista de instrucciones SQLite | Sí |
| **Ir a la línea** en **Mensajes** | No | Sí, fuera de procedimientos y de SQL dinámico |
| Insignia **Transacción abierta** | Siempre indica que no hay transacción abierta | Sí |
| Etiquetas de entorno y protección de Producción | El ejemplo no tiene etiqueta | Sí |
| Planes estimados y reales | No: la pestaña **Plan** lo explica | Sí |
| Chat de IA y tareas del agente | Sí (dialecto SQLite) | Sí |

## Antes de empezar

- Instala SQL Studio desde [GitHub Releases](https://github.com/stescobedo92/SqlStudio/releases/latest). Consulta [Instalación](/es/guide/install) para cada plataforma.
- Conoce la distribución en [La interfaz](/es/guide/interface): el Explorador de objetos a la izquierda, el editor encima de los resultados, la barra de estado abajo y el panel lateral para el chat de IA o Git a la derecha.
- Ten [Atajos de teclado](/es/reference/shortcuts) abierto en otra pestaña. En macOS, todos los atajos escritos con **Ctrl** también funcionan con **⌘**.

::: warning Practica con datos de prueba
Los tutoriales intermedios y avanzados cambian datos a propósito. Hazlos en LocalDB, en un contenedor desechable o en otro servidor de **pruebas**, nunca en una base compartida ni de producción. El tutorial [Trabajar con seguridad en Producción](/es/tutorials/production) etiqueta una conexión de práctica como Producción solo para mostrar la confirmación.
:::

## Después de los tutoriales

- [Planes de ejecución](/es/performance/plans) y [Estadísticas de E/S y tiempo](/es/performance/statistics) cubren cada columna y advertencia de la pestaña **Plan**.
- [Controlar el acceso a tus datos](/es/ai/privacy) detalla exactamente qué recibe cada proveedor de IA.
- [Límites](/es/reference/limits) reúne en una tabla todos los límites de tamaño, filas y tiempo.
- [Preguntas frecuentes](/es/reference/faq) responde las dudas más habituales al seguir estos tutoriales.
