---
title: Trabajar con Git
description: Abre, clona o inicializa un repositorio Git, conecta un origin, confirma el script actual, haz pull por fast-forward y push, y entiende cuándo SQL Studio te pide confiar en un repositorio.
---

# Trabajar con Git

SQL Studio puede guardar tus scripts SQL en un repositorio Git. El panel de Git lista los archivos `.sql` del repositorio con su estado, los abre en pestañas y confirma el script que estás editando. **Pull** y **Push** lo mantienen sincronizado con un remoto llamado `origin`. Antes de que Git toque un repositorio que podría ejecutar programas propios, SQL Studio te dice qué encontró y te pregunta.

**Requisitos previos**

- [Git](https://git-scm.com/) instalado y disponible en tu `PATH`.
- Tu identidad de Git configurada una vez:

  ```sh
  git config --global user.name "Tu Nombre"
  git config --global user.email "tu@example.com"
  ```

- Un asistente de credenciales para remotos HTTPS, como Git Credential Manager. SQL Studio nunca muestra un aviso de terminal para Git: Git tiene que encontrar tus credenciales por su cuenta.

::: info Mensajes en inglés
Los mensajes de error que genera el código de repositorios de SQL Studio (por ejemplo *Use an HTTPS URL without credentials.*, *Destination already exists.*, *Add a remote named origin.* o *Git timed out. Check the repository status.*) aparecen siempre en inglés, también con la interfaz en español. En esta página los verás tal cual.
:::

## Abrir el panel de Git

Usa cualquiera de estas opciones:

- **Seleccionar repositorio** a la derecha de la barra de estado. Cuando ya hay un repositorio abierto, muestra el nombre de la carpeta y la rama.
- El menú **Git**.
- **Ver → Repositorio Git**.

![El panel de Git con un repositorio, su rama, los botones de acción y los archivos SQL](/screenshots/es/git-panel.png)

| Parte del panel | Qué hace |
| --- | --- |
| **Abrir repositorio** | Elige una carpeta con un repositorio existente. |
| **Clonar…** | Clona un repositorio HTTPS en la carpeta que elijas. |
| **Crear repositorio Git…** | Aparece cuando no hay repositorio abierto: ejecuta `git init` en una carpeta. |
| Icono de actualizar | Vuelve a leer el estado (también con **Git → Actualizar estado**). |
| Nombre del repositorio y rama | El nombre de la carpeta y la rama actual (`HEAD` si está desacoplada). |
| **Confirmar**, **Pull**, **Push** | Confirma el script actual, actualiza por fast-forward y publica tus commits. |
| **Archivos SQL · N** | Los archivos `.sql` del repositorio, primero los modificados, cada uno con su código de estado de Git, como `M` o `??`. |
| Línea de avisos | El progreso (**Procesando…**), **Repositorio actualizado** o un error. |

## Elegir, clonar o crear un repositorio

### Abrir un repositorio existente

1. Haz clic en **Abrir repositorio** (o **Git → Seleccionar repositorio…**).
2. Elige la carpeta del repositorio o cualquier carpeta dentro de él. SQL Studio abre la carpeta raíz del repositorio.
3. Si el repositorio define programas que Git podría ejecutar, SQL Studio te pregunta antes (consulta [La pregunta de confianza](#the-trust-prompt)).
4. El panel lista los archivos `.sql`: los que tienen seguimiento y los nuevos que `.gitignore` no excluye.

Haz clic en un archivo para abrirlo en una pestaña nueva. SQL Studio abre archivos normales dentro del repositorio de hasta 4 MiB.

### Clonar un repositorio HTTPS

1. Haz clic en **Clonar…** (o **Git → Clonar repositorio…**).
2. En **Clonar repositorio**, pega la **HTTPS URL**, por ejemplo `https://github.com/stescobedo92/SqlStudio.git`, y haz clic en **Siguiente** (el diálogo te recuerda: *Elige la carpeta de destino. Git gestiona el acceso.*).
3. Elige la carpeta contenedora. SQL Studio clona en una subcarpeta nueva con el nombre del repositorio (aquí, `SqlStudio`).

La URL tiene que empezar por `https://` y no puede llevar credenciales, parámetros de consulta ni fragmentos (*Use an HTTPS URL without credentials.*). La subcarpeta todavía no debe existir (*Destination already exists.*). Git gestiona el inicio de sesión con tu asistente de credenciales.

### Inicializar un repositorio nuevo

1. Elige **Git → Crear repositorio Git…**, o **Crear repositorio Git…** en el panel.
2. El diálogo dice *Elige una carpeta para iniciar con git init.* Haz clic en **Elegir** y selecciona una carpeta. SQL Studio ejecuta ahí `git init`.

### Conectar un origin

Un repositorio nuevo no tiene remoto. Para poder hacer push:

1. Elige **Git → Conectar remoto…**.
2. Pega la **HTTPS URL** de un repositorio remoto vacío y haz clic en **Conectar**.

SQL Studio ejecuta `git remote add origin ‹URL›`. Los remotos que ya existen se conservan (*Agrega origin al repositorio y conserva los remotos existentes.*). Si ya hay un remoto llamado `origin`, Git se niega.

Los repositorios que clonas o creas desde SQL Studio no necesitan la pregunta de confianza: todavía no tienen nada de terceros.

## La pregunta de confianza {#the-trust-prompt}

Un repositorio Git puede traer ajustes y hooks que hacen que Git ejecute programas: un script hook al confirmar, un filtro al extraer archivos, una herramienta de diff personalizada, un comando para vigilar archivos, etcétera. Si abres un repositorio que preparó otra persona, esos programas se ejecutarían con tu cuenta. Por eso SQL Studio revisa antes de que Git use un repositorio que no creó él mismo.

### Qué la activa

SQL Studio lee los ajustes locales del repositorio y lista su carpeta de hooks, algo que no ejecuta nada. Te pregunta cuando encuentra cualquiera de estas cosas:

| Hallazgo | Ejemplos |
| --- | --- |
| Un ajuste local fuera de una lista corta de ajustes descriptivos | `core.hooksPath`, `core.fsmonitor`, `core.sshCommand`, `filter.*`, `diff.*`, `alias.*`, `include.path`, `credential.*`, `gc.recentObjectsHook` |
| Un hook | Cualquier archivo de la carpeta de hooks que no termine en `.sample`, como `hooks/pre-commit` |
| Un clon parcial | `remote.origin.promisor`, `remote.origin.partialclonefilter` o `extensions.partialclone`. En un clon parcial, Git descargaría los objetos que faltan desde un servidor que eligió el repositorio. |
| Un `origin` que hace push a este equipo | Una URL de push que es una ruta de carpeta, una URL `file://` o un transport helper. Un push a un repositorio en disco ejecuta los hooks de ese repositorio. Aparece como `remote origin (local)`. |

Los ajustes habituales, como `core.autocrlf`, `user.name`, `remote.origin.url` y `branch.*`, no activan la pregunta.

### Responderla

![El diálogo ¿Confiar en este repositorio? con los ajustes y hooks que encontró](/screenshots/es/git-trust.png)

**¿Confiar en este repositorio?** dice *Sus ajustes o hooks de Git pueden ejecutar programas aquí.* y nombra en rojo los primeros hallazgos, con `+N` cuando hay más.

- **Confiar** deja que Git use el repositorio y continúa la operación que empezaste. Elígelo solo para un origen que conozcas.
- **Cancelar** se detiene. El panel dice **No se tocó el repositorio.**

Mientras esperas para responder, el panel muestra **Esperando tu decisión sobre este repositorio.** y Git no ejecuta nada de ese repositorio. Si hay otro diálogo abierto cuando llega la pregunta, SQL Studio no lo tapa: el panel dice **Este repositorio requiere tu revisión. Inténtalo de nuevo.**

::: info Cuánto dura la confianza
La confianza dura hasta que cierras SQL Studio. La próxima vez que lo abras, el mismo repositorio se revisa otra vez.
:::

Para ver tú mismo los hallazgos, ejecuta en el repositorio:

```sh
git config --local --list --name-only
```

## Confirmar el script actual

**Confirmar** hace commit del archivo de la pestaña actual, y solo de ese archivo.

1. Abre un archivo `.sql` desde el panel, o guarda una pestaña dentro de la carpeta del repositorio con **Archivo → Guardar como…** (**Ctrl+S**).
2. Guarda tus últimos cambios. Una pestaña con cambios sin guardar no se puede confirmar (**Primero guarda la pestaña en el repositorio.**).
3. Haz clic en **Confirmar** (o **Git → Confirmar script actual…**). El diálogo **Confirmar script actual** muestra la ruta del archivo y *Confirma solo el archivo SQL guardado que se indica.*
4. Escribe un **Mensaje** y haz clic en **Confirmar**.

SQL Studio ejecuta `git add -- ‹archivo›` y después `git commit --only -m ‹mensaje› -- ‹archivo›`. Los demás cambios, aunque estén en el área de preparación, quedan fuera del commit. El archivo tiene que terminar en `.sql` y estar dentro del repositorio abierto. El commit usa tu identidad de Git configurada y ejecuta los hooks del propio repositorio, que es uno de los motivos de la pregunta de confianza.

## Pull (fast-forward)

1. Haz clic en **Pull** (o **Git → Pull (fast-forward)…**).
2. **Hacer pull (fast-forward)** muestra *Actualiza los archivos locales. Vuelve a abrir las pestañas.* y la rama con el host del que trae los cambios, por ejemplo `main → github.com`.
3. Haz clic en **Pull**.

SQL Studio ejecuta `git pull --ff-only`. Si tu rama y la remota divergieron, Git se niega en lugar de fusionar: resuélvelo fuera de SQL Studio. Las pestañas abiertas conservan el texto que tenían. Vuelve a abrir un script desde el panel para ver la versión que ahora está en disco.

## Push

1. Haz clic en **Push** (o **Git → Push…**).
2. **Hacer push** muestra *Publica la rama actual y sus commits en origin.* y a dónde van.
3. Haz clic en **Push**.

SQL Studio ejecuta `git push --set-upstream origin HEAD`. Necesita un remoto llamado `origin` (*Add a remote named origin.*).

Los diálogos nombran los destinos solo por su host, sin el esquema, el nombre de usuario ni la contraseña. Cuando `origin` tiene más de una URL de push, **Push** las lista todas con su número primero, por ejemplo `main → 2 destinos: github.com + git.example.com`, porque Git hace push a cada una.

## Lo que SQL Studio nunca hace con Git

- **Nunca entra en submódulos.** El estado, el pull y el push se ejecutan sin recorrer submódulos, porque la revisión de confianza solo cubre el repositorio principal, nunca los ajustes y hooks de uno anidado.
- **Nunca descarga mientras mira.** Leer el estado y las listas de archivos nunca trae objetos que falten ni arranca programas de vigilancia de archivos, ni siquiera en un repositorio de confianza.
- **Nunca trata como repositorio bare una carpeta que solo lo parece.**
- **Nunca pide ni guarda credenciales de Git**, y nunca las pone en las URL. Si un mensaje de error de Git contiene una URL o una `@`, SQL Studio lo sustituye por *Git ‹comando› failed. Check credentials, permissions and remote.*
- **Nunca espera para siempre.** Cada comando de Git se detiene a los 180 segundos (*Git timed out. Check the repository status.*).

## Un ejemplo completo

1. **Crea** una carpeta para tus scripts y elige **Git → Crear repositorio Git…** sobre ella.
2. **Escribe** un script en una pestaña nueva:

   ```sql
   -- Ingresos por ciudad
   SELECT City, ROUND(SUM(Total), 2) AS Revenue
   FROM Sales
   GROUP BY City
   ORDER BY Revenue DESC;
   ```

3. **Guárdalo** en la carpeta del repositorio como `ingresos-por-ciudad.sql` (**Ctrl+S**). Aparece en el panel con el estado `??`.
4. **Confírmalo** con **Confirmar** y el mensaje `Agrega ingresos por ciudad`.
5. **Conecta** un remoto HTTPS vacío con **Git → Conectar remoto…**.
6. **Publícalo** con **Push**. El diálogo muestra `main → github.com` (o tu host).
7. Más adelante, en otro equipo, **clona** el repositorio con **Clonar…**, abre el script desde el panel y usa **Pull** para traer los commits nuevos.

## Solución de problemas

| Mensaje o problema | Qué hacer |
| --- | --- |
| *Install Git and make it available on PATH.* | Instala Git y reinicia SQL Studio. |
| *Use an HTTPS clone URL.* / *Use an HTTPS URL without credentials.* | Usa una URL `https://` sin nombre de usuario, token, `?` ni `#`. |
| *Git push failed. Check credentials, permissions and remote.* | Git no pudo autenticarse o fue rechazado. Revisa tu asistente de credenciales y tu acceso al remoto. |
| **Primero guarda la pestaña en el repositorio.** | Guarda la pestaña, dentro de la carpeta del repositorio, antes de confirmar. |
| *Select a SQL file.* | Desde SQL Studio solo se pueden confirmar archivos `.sql`. |
| *Enter a commit message.* | Escribe un mensaje. |
| *Add a remote named origin.* | Usa **Conectar remoto…**. |
| El pull falla con un error de no fast-forward | Las ramas divergieron. Fusiona o haz rebase fuera de SQL Studio. |
| Un archivo cambió en disco pero la pestaña muestra el texto viejo | Las pestañas no se recargan. Vuelve a abrir el archivo desde el panel. |
| La pregunta de confianza aparece cada vez | La confianza dura hasta que cierras la app. Quita del repositorio los ajustes o hooks que no necesites. |

## Próximos pasos

- Sigue el tutorial [Versionar scripts con Git](/es/tutorials/git-scripts).
- Lee el [modelo completo de seguridad y privacidad](/es/security#git-trust).
- [Genera scripts de objetos](/es/explore/scripting) desde el Explorador de objetos y guárdalos en archivos.
