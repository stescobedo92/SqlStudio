---
title: Graficar resultados
description: Convierte las filas cargadas de un resultado en un gráfico de barras, líneas, área, circular o de dispersión que sigue el orden y el filtro de la cuadrícula, con totales exactos, una lectura de cada valor y Copiar datos del gráfico.
---

# Graficar resultados

La pestaña **Gráfico** dibuja el conjunto de resultados actual como gráfico de barras, barras horizontales, líneas, área, circular o de dispersión. Lee las filas que la cuadrícula ya cargó, en el orden y con el filtro que muestra la pestaña **Resultados**, así que nunca vuelve a consultar el servidor. Los totales son decimales exactos, igual que el resumen de un rango en la cuadrícula.

**Lo que aprenderás**

- Cómo abrir un gráfico y elegir su tipo, sus columnas y su agregación.
- Cómo sigue el gráfico a la cuadrícula y qué deja fuera.
- Cómo leer los valores, copiar los datos del gráfico y dónde están los límites.

**Requisitos previos**

- Una consulta cuyo resultado tenga al menos una columna numérica. Sirve cualquier conexión, incluido el ejemplo SQLite.

## Abre un gráfico

1. Ejecuta una consulta, por ejemplo en el ejemplo:

   ```sql
   SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
   FROM Sales
   GROUP BY City
   ORDER BY Revenue DESC;
   ```

2. Haz clic en la pestaña **Gráfico**, junto a **Resultados**, **JSON**, **Mensajes** y **Plan**, o elige **Ver → Gráfico**.
3. Elige las columnas en la barra que hay sobre el gráfico. Aquí, **Y** es **Revenue**.

![Ingresos por ciudad como barras, con la lectura de la primera ciudad](/screenshots/es/chart-bar.png)

El primer gráfico pone en **X** la primera columna de texto y en **Y** la primera columna numérica. Si los valores de X se repiten, los suma; si son fechas, dibuja una línea.

## Elige el gráfico

La barra sobre el gráfico tiene cuatro menús:

| Menú | Opciones |
| --- | --- |
| Tipo de gráfico | **Barras**, **Barras horizontales**, **Líneas**, **Área**, **Circular**, **Dispersión** |
| **X** | Cualquier columna: texto, números o fechas |
| **Y** | Una o varias columnas numéricas. El menú sigue abierto para que elijas varias. |
| Agregación | **Sin agregación**, **Suma**, **Promedio**, **Recuento**, **Mínimo**, **Máximo** |

![El menú del tipo de gráfico sobre un gráfico de barras](/screenshots/es/chart-options.png)

| Tipo | Sirve para | Notas |
| --- | --- | --- |
| **Barras** | Comparar categorías | Las barras crecen desde cero y miden como máximo 24 píxeles de ancho. Varias columnas Y van una al lado de otra. |
| **Barras horizontales** | Categorías con nombres largos | Los nombres se leen a la izquierda. |
| **Líneas** | Cambios a lo largo de una secuencia, como fechas | En un eje X de números o fechas, cada punto se sitúa según su valor y se unen de izquierda a derecha. |
| **Área** | Una línea cuya distancia a cero importa | El área empieza en cero. |
| **Circular** | Partes de un todo | Una columna Y y solo valores positivos. Con más de 8 porciones avisa y agrupa las más pequeñas en **Otros**. |
| **Dispersión** | Dos columnas numéricas | Hasta tres columnas Y, para que cada color se distinga de los demás. |

Todas las columnas Y comparten un único eje de valores. Si dos columnas tienen tamaños muy distintos, como un recuento y unos ingresos, grafícalas por separado.

### Agregación

Cuando varias filas comparten un valor de X, la agregación las convierte en un solo punto:

| Agregación | Valor de cada punto |
| --- | --- |
| **Sin agregación** | Cada fila es un punto. |
| **Suma** | La suma exacta de los valores de Y. |
| **Promedio** | El promedio exacto, con hasta seis decimales más que los valores. |
| **Recuento** | Cuántos valores de Y son números. |
| **Mínimo** / **Máximo** | El valor de Y más pequeño o más grande, tal como está escrito. |

Las sumas y los promedios son decimales exactos: `10.10` más `1E+2` da `110.10`, nunca `110.09999`. Un total demasiado grande para sumarlo con exactitud, de más de 38 dígitos, queda fuera y se indica sobre el gráfico.

## El gráfico sigue a la cuadrícula

El gráfico usa las filas que muestra la pestaña **Resultados**, en su orden:

- **Ordena** una columna en **Resultados** y las categorías siguen el nuevo orden. En un eje de números o fechas, cada punto conserva su lugar según su valor.
- **Filtra las filas cargadas** y solo se grafican las que coinciden.
- Un gráfico nunca vuelve a consultar el servidor. Usa solo las filas cargadas, como máximo 1000 por conjunto de resultados: si un resultado se cortó en 1000 filas, el gráfico lo indica.

Sobre el gráfico, una línea cuenta las filas que usó y lo que dejó fuera:

| Nota | Significado |
| --- | --- |
| **valores omitidos: NULL o no numéricos** | Celdas de Y que son NULL o que el controlador no devolvió como números. |
| **filas sin X omitidas** | Filas cuyo valor de X es NULL. |
| **valores de cero o menos fuera del gráfico circular** | Una porción no puede mostrarlos. Usa barras. |
| **solo se cargaron las primeras 1000 filas** | El resultado se truncó. Agrega en el servidor para tener totales completos. |

Cada conjunto de resultados conserva su gráfico mientras sus columnas no cambien. Otra consulta empieza con un primer gráfico.

## Lee los valores

Señala una barra, un punto o una porción para ver su lectura: el valor de X y luego cada serie con su valor exacto. Haz clic para dejar la lectura visible y vuelve a hacer clic para ocultarla. Con el gráfico seleccionado, **←** y **→** pasan de un punto a otro, e **Inicio** y **Fin** saltan a los extremos. En un gráfico circular, la leyenda muestra cada porción con su valor y su porcentaje.

![Ingresos diarios y su promedio de 7 días como dos líneas sobre un eje de fechas](/screenshots/es/chart-line.png)

Las etiquetas y las marcas siguen el idioma de la interfaz: `12,345.6` en inglés, `12 345,6` en español, y valores compactos como `25K` o `25 mil` cuando un eje llega a 10 000. Las fechas aparecen como `Nov 4` o `4 nov`.

Los colores vienen de una paleta comprobada para deficiencias de visión del color en ambos temas y se asignan en un orden fijo. Una leyenda nombra las series siempre que hay dos o más, y la lectura y **Copiar datos del gráfico** dan cada valor como texto, así que ningún valor depende solo del color.

## Copia los datos del gráfico

**Copiar datos del gráfico**, a la derecha de las pestañas, copia lo que el gráfico representa: la columna X y luego una columna por serie, con valores exactos y `NULL` donde un punto no tiene valor. Con el gráfico seleccionado, **Ctrl+C** hace lo mismo, y **Consulta → Exportar a CSV…** guarda la misma tabla como `Resultados.csv`.

La copia usa el mismo generador de tablas que **Copiar** y **CSV**, así que el texto con aspecto de fórmula se neutraliza para las hojas de cálculo. Consulta [Exportaciones](/es/security#exportaciones).

**Guardar como PNG** no está disponible: la ventana no puede dibujar un gráfico fuera de pantalla. Haz una captura, o copia los datos y grafícalos en una hoja de cálculo.

## Siguientes pasos

- [Trabajar con resultados](/es/run/results): ordena, filtra y resume la cuadrícula que sigue el gráfico.
- [Límites](/es/reference/limits#graficos): cuántas series, porciones y categorías dibuja un gráfico.
