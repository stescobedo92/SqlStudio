use std::{env, path::PathBuf, process::Command};

fn main() {
    for file in [
        "Program.cs",
        "Sample.cs",
        "SqlBridge.csproj",
        "packages.lock.json",
    ] {
        println!("cargo:rerun-if-changed=driver/{file}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR de Cargo"));
    let target = out
        .ancestors()
        .nth(3)
        .expect("directorio de perfil de Cargo");
    let status = Command::new("dotnet")
        .args([
            "publish",
            "driver/SqlBridge.csproj",
            "-c",
            "Release",
            "-p:RestoreLockedMode=true",
            "--nologo",
            "-o",
        ])
        .arg(target.join("driver"))
        .status()
        .expect("Instala el SDK de .NET 10 o superior para compilar el controlador SQL");
    assert!(status.success(), "Falló la publicación del controlador SQL");
}
