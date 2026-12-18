use super::*;
use warpui::rendering::GPUDeviceType;

#[test]
fn displays_the_selected_adapter_and_its_backend() {
    let gpu = GPUDeviceInfo {
        device_name: "GPU de prueba".into(),
        device_type: GPUDeviceType::VirtualGpu,
        backend: GPUBackend::Dx12,
        driver_name: String::new(),
        driver_info: String::new(),
    };

    assert_eq!(Tab::Gpu.reading(Some(&gpu)).1, "GPU de prueba");
    assert_eq!(Tab::Api.reading(Some(&gpu)).1, "Direct3D 12 (Dx12)");
}

#[test]
fn system_info_is_available_even_without_an_adapter_report() {
    for tab in [Tab::Gpu, Tab::Api] {
        assert_eq!(tab.reading(None).1, "Sin información del adaptador");
    }
    assert_eq!(Tab::System.reading(None).1, format!("{OS} / {ARCH}"));
}
