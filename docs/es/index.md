---
layout: home
title: SQL Studio
titleTemplate: Un cliente SQL de escritorio para SQL Server y Azure SQL

hero:
  name: SQL Studio
  text: Un cliente SQL de escritorio para SQL Server y Azure SQL
  tagline: Explora objetos, escribe y ejecuta T-SQL, edita y exporta datos, lee planes de ejecución, vigila la actividad en vivo y pide ayuda a un asistente de IA, en una sola ventana nativa y rápida. Un ejemplo SQLite local te permite probarlo todo sin servidor.
  image:
    src: /sql-studio.png
    alt: Icono de SQL Studio
  actions:
    - theme: brand
      text: Empezar
      link: /es/guide/
    - theme: alt
      text: Descargar
      link: https://github.com/stescobedo92/SqlStudio/releases/latest
    - theme: alt
      text: GitHub
      link: https://github.com/stescobedo92/SqlStudio

features:
  - icon: 🗂️
    title: Explorador, editor y resultados
    details: El explorador de objetos a la izquierda, un editor T-SQL con lotes GO sobre los resultados y, debajo, las pestañas Resultados, Gráfico, JSON, Mensajes, Plan y Problemas. Conéctate a SQL Server, Azure SQL o al ejemplo SQLite.
    link: /es/guide/interface
    linkText: Recorrer la interfaz
  - icon: ⌨️
    title: Paleta de comandos y fragmentos
    details: Ctrl+Shift+P encuentra cualquier comando, pestaña, fragmento, consulta reciente u objeto de la base de datos desde un solo cuadro. Ctrl+J inserta una plantilla, y Tab recorre sus marcadores.
    link: /es/editor/palette
    linkText: Encontrar un comando
  - icon: 💡
    title: Completar, formatear y buscar
    details: Nombres y columnas mientras escribes, Ctrl+Shift+F para ordenar un script con el analizador de T-SQL, y Ctrl+F, Ctrl+H y Ctrl+G para buscar, reemplazar e ir a una línea.
    link: /es/editor/
    linkText: Escribir SQL más rápido
  - icon: 🩺
    title: Análisis de T-SQL
    details: Ocho reglas subrayan los problemas mientras escribes, como = NULL o una función sobre una columna filtrada. Un UPDATE o DELETE sin WHERE pregunta antes de ejecutarse.
    link: /es/editor/analysis
    linkText: Detectar errores a tiempo
  - icon: 🧩
    title: Parámetros de consulta
    details: Un script con @variables sin declarar pide sus tipos y valores, y los envía como parámetros, nunca como texto SQL.
    link: /es/run/parameters
    linkText: Vincular valores
  - icon: 🛡️
    title: Protección de Producción
    details: Etiqueta una conexión como Desarrollo, Pruebas o Producción. En Producción, todo lo que no sea de solo lectura comprobable espera a Ejecutar en Producción, y una transacción abierta muestra un aviso.
    link: /es/run/production
    linkText: Proteger Producción
  - icon: ✏️
    title: Editar datos en la cuadrícula
    details: Cambia celdas, añade y elimina filas de una tabla con clave, y aplícalo todo en una transacción. Cada instrucción debe cambiar exactamente una fila, o no se aplica nada.
    link: /es/run/edit-data
    linkText: Editar filas con seguridad
  - icon: 📊
    title: Ordenar, filtrar y graficar
    details: Ordena y filtra las filas cargadas, resume un rango y dibuja gráficos de barras, líneas, áreas, sectores y dispersión que siguen la cuadrícula, sin volver a consultar.
    link: /es/run/charts
    linkText: Graficar un resultado
  - icon: 📤
    title: Exportar todas las filas
    details: Escribe todas las filas de una consulta en CSV, Excel o JSON, no solo las de la cuadrícula. La exportación pasa por las comprobaciones habituales y la protección de Producción.
    link: /es/run/export
    linkText: Exportar un resultado
  - icon: 🧭
    title: Planes de ejecución
    details: Planes estimados y reales con advertencias como conversiones implícitas y estimaciones erróneas. Fija un plan como referencia y compara uno posterior, operador por operador.
    link: /es/performance/plans
    linkText: Leer un plan
  - icon: 📈
    title: Monitor de actividad en vivo
    details: Sesiones, cadenas de bloqueo y consultas principales, actualizadas mientras están en pantalla. Terminar una sesión la nombra primero y vuelve a preguntar en Producción.
    link: /es/explore/activity-monitor
    linkText: Vigilar el servidor
  - icon: ⚖️
    title: Comparar esquemas
    details: Compara dos bases de datos o esquemas, lee el diff de cada objeto y abre un script de sincronización que nunca se ejecuta solo. Las eliminaciones quedan comentadas.
    link: /es/explore/schema-compare
    linkText: Comparar y sincronizar
  - icon: ✨
    title: Asistente de IA
    details: Usa Codex CLI, Claude Code, Ollama o las API de OpenAI y Claude. Ctrl+K reescribe la selección como un diff, Explicar con el asistente interpreta un error y el modo Agente lee tu base de datos después de que apruebes cada tarea.
    link: /es/ai/
    linkText: Configurar el asistente
  - icon: 🕘
    title: Historial de consultas cifrado
    details: Cada script que ejecutas desde el editor, con su servidor, base de datos, duración y filas, guardado en este equipo y cifrado con una clave del almacén de credenciales del sistema.
    link: /es/run/history
    linkText: Encontrar una consulta anterior
  - icon: 🌿
    title: Panel de Git
    details: Abre, clona o crea un repositorio, abre sus archivos SQL, confirma la pestaña actual, haz pull y push. SQL Studio pregunta antes de que Git ejecute algo que defina un repositorio.
    link: /es/git
    linkText: Versionar tus scripts
---

<div class="home-shot">

![SQL Studio con el explorador de objetos, una consulta de ventas y sus resultados](/screenshots/es/overview.png)

</div>

## Prueba una consulta

Inicia SQL Studio y elige **Nueva consulta** en **Ejemplo local (SQLite)**. Pega esta consulta y pulsa **F5**:

```sql
SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY City
ORDER BY Revenue DESC;
```

El ejemplo es una base de datos en memoria con 60 ventas ficticias, así que puedes probar todo lo que no necesita un servidor. [Tu primera consulta](/es/guide/first-query) lo explica paso a paso.

## Siguientes pasos

- **¿Es tu primera vez?** [Instálalo](/es/guide/install) y sigue [Tu primera consulta](/es/guide/first-query) y [La interfaz](/es/guide/interface).
- **Conéctate a tus datos:** [SQL Server](/es/connect/), [Azure SQL y Entra ID](/es/connect/azure), [conexiones guardadas](/es/connect/saved-connections) y [etiquetas de entorno](/es/connect/environments).
- **Escribe SQL:** [el editor](/es/editor/), la [paleta de comandos](/es/editor/palette), los [fragmentos](/es/editor/snippets), el [análisis de T-SQL](/es/editor/analysis) y [Preguntar a la IA](/es/editor/ask-ai).
- **Ejecuta SQL y trabaja con los resultados:** [ejecutar scripts](/es/run/), [parámetros de consulta](/es/run/parameters), [resultados](/es/run/results), [gráficos](/es/run/charts), [editar datos](/es/run/edit-data), [exportar todas las filas](/es/run/export), [transacciones](/es/run/transactions) y la [protección de Producción](/es/run/production).
- **Explora una base de datos:** [el explorador de objetos](/es/explore/), [generar scripts](/es/explore/scripting), [informes](/es/explore/reports), el [Monitor de actividad en vivo](/es/explore/activity-monitor) y [comparar esquemas](/es/explore/schema-compare).
- **Acelera tus consultas:** [planes de ejecución](/es/performance/plans), [comparar planes](/es/performance/compare-plans), [estadísticas de E/S y tiempo](/es/performance/statistics) y [explicar con IA](/es/performance/explain).
- **Pide ayuda a la IA:** [configura el asistente](/es/ai/), [Preguntar](/es/ai/ask), [Agente](/es/ai/agent), [explicar un error](/es/ai/explain-error) y [qué recibe el proveedor](/es/ai/privacy).
- **Aprende practicando:** [tutoriales](/es/tutorials/) paso a paso, los [atajos de teclado](/es/reference/shortcuts) y las [preguntas frecuentes](/es/reference/faq).
