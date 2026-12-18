# SQL Studio

Cliente de escritorio para SQL Server con la distribución de SQL Server Management Studio. La interfaz y el editor están escritos en Rust con [WarpUI](https://github.com/warpdotdev/warp/tree/6d363ca25408de4fd165809ec2acb0e23fea8960/crates/warpui). Cada conexión utiliza un proceso local de .NET con Microsoft.Data.SqlClient. Las pestañas de una conexión comparten la base activa, las tablas temporales y las transacciones de esa sesión.

![Ventana de SQL Studio con el explorador a la izquierda, una consulta de ventas y su resultado](docs/studio.png)

## Primera consulta

1. Si usas el paquete compilado, extrae su contenido completo. Conserva `driver/` junto a `sql-studio.exe` en Windows o `sql-studio` en Linux. Debes tener el [runtime de .NET](https://dotnet.microsoft.com/download/dotnet/10.0) 10 o superior y el comando `dotnet` en el PATH.
2. Abre la aplicación. La conexión **Ejemplo local (SQLite)** carga 60 ventas ficticias en memoria. Prueba la consulta siguiente en **Nueva consulta** y pulsa **F5**. Al cerrar la sesión de ejemplo se descartan sus datos.
3. Para trabajar con SQL Server, pulsa **Conectar**, elige el método de autenticación e indica el servidor. Si dejas la base en blanco, se usa la predeterminada de la cuenta. Verifica el servidor y la base seleccionados antes de ejecutar. El formulario abre una pestaña con una consulta de identificación que puedes revisar antes de pulsar **F5**.

```sql
-- Ejecutar en Ejemplo local
SELECT Ciudad, COUNT(*) AS Pedidos, ROUND(SUM(Total), 2) AS Importe
FROM Ventas
GROUP BY Ciudad
ORDER BY Importe DESC;
```

## Conectarse a SQL Server

| Método | Qué indicar |
| --- | --- |
| Windows | Servidor o `servidor\instancia`. Usa la identidad de la sesión de Windows. En Linux y macOS la autenticación integrada requiere Kerberos configurado y un ticket válido. Consulta los [requisitos de Microsoft](https://learn.microsoft.com/en-us/sql/connect/ado-net/sql/authentication-sql-server). |
| SQL Server | Servidor, nombre de inicio de sesión SQL y contraseña. El servidor debe admitir este método. |
| Microsoft Entra ID | Servidor compatible y, si hace falta, base de datos. La cuenta es opcional. Completa la [autenticación interactiva de Microsoft](https://learn.microsoft.com/en-us/sql/connect/ado-net/sql/azure-active-directory-authentication) en el navegador, incluida la verificación adicional si se solicita. |

El controlador solicita cifrado y valida el certificado de forma predeterminada. **Confiar en el certificado del servidor** omite la validación y se reserva para entornos de prueba controlados con una instancia conocida. La opción está desactivada para Entra ID. El programa envía la contraseña por la entrada privada del proceso y la retira del formulario al enviarla. No guarda las credenciales en archivos ni en los argumentos del proceso.

Las consultas se ejecutan con los permisos de la cuenta. Revisa los scripts antes de ejecutarlos. **Esc** solicita la cancelación. Una segunda pulsación durante la cancelación cierra la sesión. La cancelación no revierte los cambios que el servidor ya confirmó.

## Cómo se construye cada vista

1. **Ventana y distribución.** [main.rs](src/main.rs) carga las fuentes y registra la vista raíz de WarpUI. En [ui/mod.rs](src/ui/mod.rs), `Metrics` calcula el ancho del explorador y las alturas del editor y los resultados. Arrastra los separadores para ajustar esos tamaños.
2. **Menús y herramientas.** [chrome.rs](src/ui/chrome.rs) dibuja Archivo, Editar, Ver, Consulta, Conexión y Ayuda. Los botones, el teclado y los menús envían los mismos comandos a [actions.rs](src/actions.rs).
3. **Conexiones.** [popup.rs](src/ui/popup.rs) muestra los campos del método elegido y enmascara la contraseña. [studio.rs](src/studio.rs) mantiene las sesiones y las pestañas. [db.rs](src/db.rs) intercambia solicitudes JSON con [Program.cs](driver/Program.cs) por tuberías sin abrir un puerto local.
4. **Explorador izquierdo.** [explorer.rs](src/ui/explorer.rs) muestra las bases accesibles y agrupa tablas, vistas y procedimientos de la base activa. Solo prepara las filas visibles. Al elegir una tabla se abre una consulta `SELECT TOP (100)` para revisar. Usa **Conexión → Actualizar catálogo** después de cambiar la estructura. Al pulsar un servidor desconectado puedes volver a conectarte y conservar las pestañas.
5. **Editor superior.** [query.rs](src/ui/query.rs) dibuja pestañas, líneas, selección y cursor. [editor.rs](src/editor.rs) maneja la edición, el resaltado y los separadores `GO` en su propia línea para SQL Server. **F5** o **Ctrl+Enter** ejecuta la selección si existe y, en otro caso, todo el documento. Se procesa una operación por conexión a la vez.
6. **Resultados inferiores.** [results.rs](src/ui/results.rs) muestra la cuadrícula o los mensajes de SQL Server. Las flechas junto a las pestañas cambian de resultado. Selecciona una celda y usa **Ctrl+C** para copiarla. **Copiar** copia la tabla y **CSV** exporta el resultado activo mediante [files.rs](src/actions/files.rs).

| Tecla | Acción |
| --- | --- |
| Ctrl+N, Ctrl+O, Ctrl+S | Crear una pestaña, abrir un archivo SQL UTF-8 o guardar como |
| Ctrl+Tab, Ctrl+W | Cambiar de pestaña o cerrar la activa |
| Ctrl+Z, Ctrl+Y | Deshacer o rehacer |
| F8, Ctrl+R | Mostrar u ocultar el explorador o los resultados |
| Mayús + rueda | Desplazar horizontalmente el editor o la tabla |

## Límites de esta versión

- El editor admite archivos de hasta 4 MiB. El controlador asigna a cada comando SQL un tiempo de espera de 60 segundos.
- Se muestran hasta 32 resultados por ejecución, 1 000 filas por resultado, 256 columnas y 8 192 unidades UTF-16 por celda de texto o 4 096 bytes en binario. Hay un presupuesto adicional de unos cuatro millones de caracteres para el conjunto de filas. Usa paginación en la consulta para recorrer tablas mayores.
- El indicador **(límite)** avisa de resultados recortados. Consulta **Mensajes** para ver avisos. Copiar y exportar usan los datos cargados. El CSV representa los nulos como `NULL` y antepone una comilla simple a textos que podrían interpretarse como fórmulas.
- Se validaron la interfaz y las consultas de ejemplo en Windows x64 y Ubuntu 26.04 x64 bajo WSL. Se probaron Windows y SQL Server Authentication con LocalDB en Windows. La prueba del proveedor de Entra se ejecuta sin iniciar sesión. Quedan pendientes la validación con un tenant real, Kerberos en Linux y la compilación en macOS.

## Compilar y probar

Instala Rust estable con Cargo, Git, las herramientas nativas de compilación y el SDK de .NET 10 o superior. Se usó Rust 1.99. En Windows se requieren las herramientas de C++ de Visual Studio, Windows SDK y libclang. En Linux se necesitan un escritorio gráfico, fontconfig con `fc-list` y una fuente monoespaciada como DejaVu Sans Mono. En Ubuntu, las dependencias nativas de desarrollo incluyen `build-essential clang libclang-dev pkgconf libfontconfig-dev libfreetype-dev libx11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libwayland-dev libxkbcommon-dev libssl-dev fonts-dejavu-core`.

```sh
cargo run --locked
cargo build --release --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

[build.rs](build.rs) publica el controlador en el directorio del perfil. Si cambias su código en Windows, cierra las sesiones antes de recompilar para liberar las DLL. Las versiones se fijan en [Cargo.lock](Cargo.lock) y [packages.lock.json](driver/packages.lock.json). Para abrir el ejemplo anterior de WarpUI usa `cargo run --locked --example gpu`.

### Pruebas opcionales

- Para la prueba integrada, define `SQLSTUDIO_TEST_SERVER` con el nombre de una instancia de prueba a la que puedas acceder con autenticación integrada. Ejecuta `cargo test --locked --all-targets -- --include-ignored`. Verifica metadatos, tipos, mensajes, cancelación y cambio de base a `tempdb`. Para LocalDB, la prueba confía en su certificado local.
- Para capturar las vistas, usa `cargo run --locked --features visual-test -- --check-ui` con un adaptador que permita copiar la superficie. Se probó con `WGPU_BACKEND=vulkan`. En Windows ejecuta la prueba desde una consola de desarrollo con encabezados de C y libclang disponibles. Las capturas de datos ficticios se guardan en `target/frames`.
- Si el servidor de prueba es LocalDB, la prueba gráfica también abre el formulario de Windows y ejecuta la consulta inicial. Si se proporcionan `SQLSTUDIO_TEST_LOCAL_USER` y `SQLSTUDIO_TEST_LOCAL_PASSWORD` de una cuenta temporal, repite el recorrido con autenticación SQL. Las capturas se generan antes de abrir las conexiones reales.

[Licencia de WarpUI](docs/WarpUI-LICENSE-MIT.txt) · [Licencia de los iconos Lucide](assets/icons/LICENSE)
