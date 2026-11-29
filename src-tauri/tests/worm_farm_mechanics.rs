use ecky_cad_lib::{
    contracts::{DesignParams, GeometryBackend, ModelManifest, ParamValue},
    models::PathResolver,
    services::{render::render_cli_ecky, structural_verification::verify_structure},
};
use std::{fs, path::PathBuf};

struct Fixture(PathBuf);
impl PathResolver for Fixture {
    fn app_config_dir(&self) -> PathBuf {
        self.0.join("config")
    }
    fn app_data_dir(&self) -> PathBuf {
        self.0.join("data")
    }
    fn resource_path(&self, _: &str) -> Option<PathBuf> {
        None
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn component_count(source: &str, params: &DesignParams) -> u32 {
    let fixture =
        Fixture(std::env::temp_dir().join(format!("ecky-book-fit-{}", uuid::Uuid::new_v4())));
    let bundle =
        render_cli_ecky(source, params, GeometryBackend::EckyRust, None, &fixture).unwrap();
    let manifest: ModelManifest =
        serde_json::from_slice(&fs::read(&bundle.manifest_path).unwrap()).unwrap();
    let verified = verify_structure(&bundle, &manifest);
    assert_eq!(verified.metrics.model_stl_non_manifold_edge_count, Some(0));
    verified.metrics.model_stl_component_count.unwrap()
}

#[test]
#[ignore = "requires the prepared native OCCT runtime"]
fn articulated_chain_joint_moves_without_fusing_and_collision_control_is_detected() {
    let chain = include_str!("../../docs/books/ecky-ir/examples/craft/06-articulated-chain.ecky");
    let component = chain.split("\n(model").next().unwrap();
    for (yaw, pitch, expected) in [
        (0, 0, 2),
        (30, 0, 2),
        (-30, 0, 2),
        (0, 16, 2),
        (0, -16, 2),
        (90, 0, 1),
    ] {
        let source = format!(
            "{component}\n(model (part pair (union
          (chain-link :has_socket false)
          (translate 11.5mm 0 5.4mm (rotate 0 {pitch}deg {yaw}deg
            (translate 12.5mm 0 -5.4mm (chain-link :has_ball false)))))))"
        );
        assert_eq!(
            component_count(&source, &DesignParams::new()),
            expected,
            "yaw={yaw}, pitch={pitch}"
        );
    }
}

#[test]
#[ignore = "requires the prepared native OCCT runtime"]
fn assembled_threaded_case_retains_two_separate_pieces() {
    let source = include_str!("../../docs/books/ecky-ir/examples/craft/05-threaded-case.ecky");
    let mut params = DesignParams::new();
    params.insert("print_layout".into(), ParamValue::Boolean(false));
    assert_eq!(component_count(source, &params), 2);
}

#[test]
#[ignore = "requires the prepared native OCCT runtime"]
fn valet_tray_retains_two_separate_pieces_in_both_layouts() {
    let source = include_str!("../../docs/books/ecky-ir/examples/craft/02-valet-tray.ecky");
    for print_layout in [false, true] {
        let mut params = DesignParams::new();
        params.insert("print_layout".into(), ParamValue::Boolean(print_layout));
        assert_eq!(component_count(source, &params), 2);
    }
}
