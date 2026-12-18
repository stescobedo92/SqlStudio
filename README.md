# Inspector gráfico con WarpUI

Esta aplicación de escritorio muestra qué adaptador eligió [WarpUI](https://github.com/warpdotdev/warp/blob/6d363ca25408de4fd165809ec2acb0e23fea8960/crates/warpui_core/README.md) para dibujar su propia ventana. Cada vista muestra el dato y la expresión de Rust que permite consultarlo.

## Ejecutarlo

Desde la carpeta del proyecto, con Rust y Cargo instalados, ejecuta

```powershell
cargo run --locked
```

La primera compilación descarga el código de Warp y sus dependencias. [Cargo.toml](Cargo.toml) fija una revisión de Git y [Cargo.lock](Cargo.lock) conserva las versiones de las dependencias. El ejemplo se probó en Windows con Rust 1.99.1 y las herramientas de compilación de Visual Studio para C++.

Puedes hacer clic en los botones o usar el teclado.

| Tecla | Qué muestra o hace |
| --- | --- |
| `1` | Nombre del adaptador que WarpUI seleccionó al abrir la ventana |
| `2` | API gráfica que usa ese adaptador para esta ventana |
| `3` | Sistema operativo y arquitectura para los que se compiló el programa |
| `Esc` | Cierra la aplicación |

Si hay varias GPU, el panel muestra la seleccionada al arrancar. La pestaña Sistema funciona aunque WarpUI no proporcione datos del adaptador.

## Del clic al redibujado

Abre [src/main.rs](src/main.rs) y sigue lo que ocurre al pulsar `2`.

1. En `main`, `AppBuilder` inicia la aplicación y `ctx.add_window` crea la ventana con una vista raíz llamada `Panel`. El callback `on_gpu_driver_selected` guarda el primer informe del adaptador.
2. `CONTROLS` asocia la tecla `2` y el botón **API gráfica** con la misma acción, `Action::Select(Tab::Api)`. El teclado usa `FixedBinding` y el ratón usa `Hoverable::on_click`.
3. `handle_action` cambia la pestaña activa y llama a `ctx.notify()` para pedir que WarpUI vuelva a dibujar la vista.
4. `View::render` consulta `Tab::reading` y arma la interfaz con `Text`, `Flex` y `Container`. La selección y el estado del ratón se conservan en `Panel` entre renderizados.

Para hacer un primer cambio, busca `tab: Tab::Gpu` dentro de `ctx.add_window`, sustitúyelo por `tab: Tab::System` y vuelve a ejecutar `cargo run --locked`. La aplicación se abrirá en la tercera pestaña y conservará los mismos controles.

## Más ejemplos para estudiar

- [Acciones de teclado en WarpUI](https://github.com/warpdotdev/warp/blob/6d363ca25408de4fd165809ec2acb0e23fea8960/crates/warpui/examples/typed_actions/root_view.rs) enseña a enviar acciones a una vista hija.
- [fterm](https://github.com/zjj/fterm) combina la interfaz de WarpUI con el núcleo de terminal de Alacritty e implementa pestañas y paneles divididos.
- [OpenWarp](https://github.com/mojomast/openwarp) es un cliente experimental de OpenCode con vistas de sesiones, mensajes y entrada de texto.

## Verificar cambios

```powershell
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```
