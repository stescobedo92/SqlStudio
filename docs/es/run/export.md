---
title: Exportar todas las filas
description: Ejecuta un script y escribe todas las filas de todos los conjuntos de resultados en un archivo CSV, Excel (.xlsx) o JSON, sin el límite de 1.000 filas. Aprende qué escribe cada formato, cómo se crea el archivo de forma segura y cómo se aplican la protección de Producción y el historial de consultas.
---

# Exportar todas las filas

La cuadrícula de resultados conserva las primeras 1.000 filas de cada conjunto de resultados. **Exportar todas las filas** ejecuta tu script y escribe **todas** las filas de **todos** los conjuntos de resultados directamente en un archivo, mientras la cuadrícula sigue mostrando las primeras filas como siempre.

**Lo que aprenderás**

- Cómo exportar a CSV, Excel o JSON.
- Qué escribe cada formato y cómo el texto que parece una fórmula sigue siendo texto.
- Cómo crea SQL Studio el archivo y qué ocurre cuando cancelas.
- Por qué una exportación es una ejecución normal: se aplican la comprobación previa a la ejecución, la protección de Producción, el historial de consultas y la comprobación de transacciones.

::: tip ¿Exportar todas las filas o CSV?
El botón **CSV** de la barra de resultados y **Consulta → Exportar a CSV…** guardan las filas ya cargadas en la cuadrícula, sin volver a ejecutar nada. **Exportar todas las filas** ejecuta el script y escribe todas las filas que devuelve.
:::

## Exportar una consulta

1. Escribe la consulta o selecciona la parte del script que quieres.
2. Pulsa **Ctrl+Shift+E** o elige **Consulta → Exportar todas las filas…**.
3. Elige un formato: **CSV (.csv)**, **Libro de Excel (.xlsx)** o **JSON (.json)**. SQL Studio recuerda tu elección hasta que lo cierras.
4. Elige **Elegir archivo…** y escoge un nombre y una carpeta. Si el archivo ya existe, el diálogo de guardar pregunta si quieres reemplazarlo.
5. El script se ejecuta. La barra de resultados y la barra de estado muestran cuántas filas se han escrito hasta el momento.

![El diálogo Exportar todas las filas con los formatos CSV, Libro de Excel y JSON](/screenshots/es/export-dialog.png)

No se ejecuta nada antes de que elijas el archivo. **Cancelar**, o **Esc** en el diálogo, lo cierra y deja tu script intacto.

### Mientras se exporta

La barra de resultados muestra el nombre del archivo, las filas escritas y el tamaño hasta el momento, por ejemplo *Exportando a LineasDePedido.xlsx · 112.000 filas escritas · 4.1 MB*. La cuadrícula se llena con las primeras filas como en cualquier ejecución.

![Una exportación en curso, con las filas escritas hasta el momento en la barra de resultados](/screenshots/es/export-progress.png)

Pulsa **Esc** o el botón de cancelar (cuadrado rojo) de la barra de herramientas para cancelar. SQL Studio detiene la consulta y borra el archivo parcial: no se escribe nada.

### Al terminar

La barra de resultados y la barra de estado muestran el total, por ejemplo *Se exportaron 400.000 filas · LineasDePedido.xlsx · 15.2 MB*. **Mensajes** muestra la ruta completa, las filas y el tamaño de cada archivo.

![Una exportación terminada con su número de filas, su archivo y su tamaño en la barra de resultados](/screenshots/es/export-done.png)

## Formatos

| Formato | Un conjunto de resultados | Varios conjuntos de resultados |
| --- | --- | --- |
| **CSV** | `Pedidos.csv` | Un archivo por conjunto: `Pedidos.csv`, `Pedidos-2.csv`, `Pedidos-3.csv`… |
| **Libro de Excel** | Una hoja | Una hoja por conjunto en el mismo libro |
| **JSON** | `Pedidos.json` | Un archivo por conjunto: `Pedidos.json`, `Pedidos-2.json`… |

Un archivo adicional como `Pedidos-2.csv` nunca reemplaza un archivo que ya existe. Si ese nombre está ocupado, SQL Studio usa el siguiente libre, como `Pedidos-2 (2).csv`, y **Mensajes** lo indica.

### CSV

Los archivos CSV siguen exactamente las reglas de **Copiar** y del botón **CSV**:

- UTF-8 sin marca de orden de bytes, y CRLF después de cada fila.
- La primera fila contiene los nombres de las columnas.
- Cada campo va entre comillas dobles, y una comilla dentro de un valor se duplica.
- `NULL` se escribe como el texto `NULL`.
- El texto que una hoja de cálculo evaluaría empieza con un apóstrofo: un valor que, sin contar los espacios y las comillas iniciales, empieza con `=`, `+`, `-` o `@` y no es un número. `=HYPERLINK("…")` se convierte en `'=HYPERLINK("…")`, mientras que `-32` y `+1.5` siguen siendo números. Los nombres de columna reciben el mismo trato.

### Libro de Excel (.xlsx)

- Cada conjunto de resultados tiene su propia hoja, con el nombre del archivo, como `Pedidos` y `Pedidos (2)`. Los caracteres que Excel no admite en un nombre de hoja se convierten en `_`.
- La primera fila contiene los nombres de las columnas en negrita y queda visible al desplazarte.
- **El texto nunca es una fórmula.** Cada valor de texto se guarda como texto, así que Excel muestra `=1+1` tal cual y nunca lo evalúa. SQL Studio no escribe ninguna fórmula.
- Los números se guardan como números cuando Excel puede conservarlos exactos, hasta 15 dígitos significativos. Los valores más largos, como un `decimal(38, 10)` o un `bigint` grande, se guardan como texto para no perder ningún dígito.
- Los valores `bit` se guardan como VERDADERO y FALSO.
- Las fechas y horas se guardan como texto, con el mismo formato que la cuadrícula, por ejemplo `2026-12-18 09:30:00.0000000`.
- `NULL` deja la celda vacía.
- Una hoja admite hasta 1.048.576 filas. Un conjunto de resultados mayor continúa en otra hoja con los mismos nombres de columna.
- Una celda admite hasta 32.767 caracteres. Un valor más largo se recorta a esa longitud y **Mensajes** indica cuántos se recortaron. CSV y JSON conservan completos los valores largos.

### JSON

El archivo tiene la misma estructura que **Copiar JSON**: un arreglo con un objeto por fila, con sangría de dos espacios.

- Los números y los valores `bit` conservan su tipo: `12.50`, `true`, `false`. Los decimales conservan todos sus dígitos.
- `NULL` se convierte en `null`. Las fechas, las horas, los valores `uniqueidentifier` y los valores binarios (`0x…`) son cadenas.
- Cuando dos columnas tienen el mismo nombre, la segunda pasa a llamarse `nombre_2`, la tercera `nombre_3`, y así sucesivamente.

## Cómo se escribe el archivo

1. Antes de ejecutar nada, el controlador comprueba que la ruta sea la ruta completa de un archivo en una carpeta que existe.
2. Durante la ejecución, las filas van a un archivo temporal oculto **en la misma carpeta**, con un nombre como `.Pedidos.csv.<aleatorio>.sqlstudio-partial`.
3. Solo cuando toda la ejecución termina bien, SQL Studio mueve el archivo a su lugar con el nombre que elegiste. El diálogo de guardar ya preguntó antes de reemplazar un archivo existente.
4. Si la ejecución falla, la cancelas o el script no devuelve conjuntos de resultados, SQL Studio borra los archivos temporales y no escribe nada. **Mensajes** lo indica.

Si el propio SQL Studio se detiene durante una exportación, por ejemplo porque pulsaste **Esc** dos veces y cerraste la sesión, borra el archivo parcial en cuanto lo detecta. Un archivo oculto `.sqlstudio-partial` que quede tras un cierre inesperado se puede borrar sin problema.

## Una exportación es una ejecución

Exportar todas las filas ejecuta tu SQL exactamente igual que **Ejecutar**:

- En SQL Server, el [análisis de T-SQL](/es/editor/analysis) lee antes el script. Un `UPDATE` o un `DELETE` sin `WHERE` pregunta **¿Ejecutar sin WHERE?**, y un script que no puede leer pregunta **¿Ejecutar sin comprobar?**. Si cancelas, no se exporta nada. Consulta [UPDATE o DELETE sin WHERE](/es/run/production#update-or-delete-without-where).
- En una conexión de **Producción**, SQL Studio revisa antes el script. Salvo que todas las instrucciones solo lean, pregunta **¿Ejecutar en Producción?**, y la exportación empieza solo después de **Ejecutar en Producción**. Si cancelas esa pregunta, no se exporta nada. Consulta [Protección de Producción](/es/run/production).
- Un script que usa `@variables` que nunca declara pide antes sus valores, y el archivo contiene solo las filas que eligen. Los valores llegan al servidor como parámetros, nunca como SQL. Si cancelas, no se exporta nada. Consulta [Parámetros de consulta](/es/run/parameters#export-all-rows-and-refresh).
- La ejecución se registra en el [historial de consultas](/es/run/history).
- Después, SQL Studio lee `@@TRANCOUNT`, así que una transacción abierta muestra su distintivo como siempre. Consulta [Transacciones](/es/run/transactions).
- **Incluir plan real** y **Estadísticas de E/S y tiempo** siguen funcionando.
- Mientras hay [cambios de la cuadrícula](/es/run/edit-data) esperando en la pestaña, la exportación se rechaza con **Aplica o revierte primero los cambios de la cuadrícula.**, igual que **Ejecutar**.
- El archivo contiene exactamente las columnas que devuelve la consulta: las columnas de clave ocultas que SQL Server agrega para que la cuadrícula pueda [editar filas](/es/run/edit-data) nunca llegan a él.

Una exportación está ligada exactamente a las instrucciones para las que la elegiste, que son las que la comprobación previa y la protección de Producción revisan y dejan pasar. Solo la ejecución que inicia Exportar todas las filas la lleva: pulsar **F5** más tarde, **Actualizar** en la cuadrícula, ejecutar otro script o una consulta desde el chat de IA nunca escribe en el archivo de la exportación, aunque la ejecución propia de la exportación no haya llegado a empezar.

**Limitar SELECT \* simple** nunca se aplica a una exportación: un `SELECT * FROM tabla` simple escribe todas sus filas.

## Ejemplo

En un servidor de pruebas, por ejemplo [LocalDB](/es/tutorials/localdb), ejecuta esto una vez con **F5**. Crea 50.000 pedidos en una tabla temporal que desaparece al terminar la sesión (`GENERATE_SERIES` requiere SQL Server 2022 o posterior):

```sql
CREATE TABLE #Orders (Id int NOT NULL PRIMARY KEY, OrderDate date NOT NULL,
    Status varchar(12) NOT NULL, Total decimal(10, 2) NOT NULL);
INSERT INTO #Orders (Id, OrderDate, Status, Total)
SELECT value, DATEADD(day, -(value % 365), '2026-12-18'),
    CASE WHEN value % 4 = 0 THEN 'Shipped' ELSE 'Delivered' END, 10 + value % 990
FROM GENERATE_SERIES(1, 50000);
```

Después escribe la consulta que vas a exportar en una pestaña nueva:

```sql
SELECT Id, OrderDate, Status, Total
FROM #Orders
ORDER BY Id;
```

Pulsa **Ctrl+Shift+E**, elige **Libro de Excel (.xlsx)**, luego **Elegir archivo…** y guarda `Pedidos.xlsx`. La cuadrícula muestra las primeras 1.000 filas y el libro contiene las 50.000.

## Solución de problemas

| Mensaje | Qué significa |
| --- | --- |
| **Elige un archivo para exportar.** | La ruta no es la ruta completa de un archivo. Vuelve a elegir el archivo. |
| **La carpeta de exportación no existe.** | La carpeta se borró o cambió de nombre después de elegirla. |
| **El script no devolvió conjuntos de resultados, así que no se exportó nada.** | El script solo modificó datos o imprimió mensajes. |
| **La exportación se detuvo antes de terminar, así que SQL Studio borró el archivo parcial. No se escribió nada.** | La ejecución falló o la cancelaste. **Mensajes** muestra el error. |
| **Espera a que termine la consulta en curso.** | La conexión está ejecutando una consulta. Cada conexión ejecuta una operación a la vez. |

## Siguientes pasos

- [Trabajar con resultados](/es/run/results)
- [Protección de Producción](/es/run/production)
- [Límites](/es/reference/limits)
