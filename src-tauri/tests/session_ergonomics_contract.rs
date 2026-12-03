use std::path::{Path, PathBuf};

use ecky_cad_lib::contracts::{DesignParams, ParamValue};
use ecky_cad_lib::ecky_cad_host::source_compiler::NativeSourceCompiler;
use ecky_cad_lib::ecky_cad_host::{direct_occt_executor, direct_occt_sdk};
use ecky_cad_lib::models::PathResolver;
use ecky_render::SourceCompiler;

struct RepoPathResolver {
    data_root: PathBuf,
    resource_root: PathBuf,
}

impl PathResolver for RepoPathResolver {
    fn app_data_dir(&self) -> PathBuf {
        self.data_root.clone()
    }
    fn app_config_dir(&self) -> PathBuf {
        self.data_root.clone()
    }
    fn resource_path(&self, rel: &str) -> Option<PathBuf> {
        Some(self.resource_root.join(rel))
    }
}

fn binary_stl_metrics(stl_path: &Path) -> (f64, [f64; 3], [f64; 3]) {
    let bytes = std::fs::read(stl_path).expect("read stl");
    assert!(bytes.len() >= 84, "STL too short");
    let tri_count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    assert_eq!(bytes.len(), 84 + tri_count * 50, "binary STL size mismatch");
    let mut vol6 = 0.0f64;
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let read_f32 = |offset: usize| -> f64 {
        f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as f64
    };
    for i in 0..tri_count {
        let base = 84 + i * 50 + 12;
        let v0 = [read_f32(base), read_f32(base + 4), read_f32(base + 8)];
        let v1 = [
            read_f32(base + 12),
            read_f32(base + 16),
            read_f32(base + 20),
        ];
        let v2 = [
            read_f32(base + 24),
            read_f32(base + 28),
            read_f32(base + 32),
        ];
        for v in [v0, v1, v2] {
            for axis in 0..3 {
                min[axis] = min[axis].min(v[axis]);
                max[axis] = max[axis].max(v[axis]);
            }
        }
        let cx = v1[1] * v2[2] - v1[2] * v2[1];
        let cy = v1[2] * v2[0] - v1[0] * v2[2];
        let cz = v1[0] * v2[1] - v1[1] * v2[0];
        vol6 += v0[0] * cx + v0[1] * cy + v0[2] * cz;
    }
    ((vol6 / 6.0).abs(), min, max)
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("src-tauri under repo root")
        .to_path_buf()
}

fn render_native_metrics(
    label: &str,
    source: &str,
    params: &DesignParams,
) -> (f64, [f64; 3], [f64; 3], PathBuf) {
    let program = NativeSourceCompiler
        .compile(source)
        .unwrap_or_else(|err| panic!("compile `{label}` failed: {err}"));
    let root = repo_root();
    let runtime_root = direct_occt_sdk::bundled_occt_runtime_root_from_repo(&root);
    let layout = direct_occt_sdk::inspect_occt_runtime(&runtime_root);
    let out_dir =
        std::env::temp_dir().join(format!("ecky-ergonomics-{label}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&out_dir).expect("create temp out_dir");
    let resolver = RepoPathResolver {
        data_root: out_dir.clone(),
        resource_root: root,
    };
    let outcome = direct_occt_executor::export_core_program_step_stl_with_params_runner_first(
        &program, params, &layout, &out_dir, &resolver,
    )
    .unwrap_or_else(|err| panic!("render `{label}` failed: {err}"));
    match outcome {
        direct_occt_sdk::NativeExportOutcome::Exported {
            step_path,
            stl_path,
            ..
        } => {
            assert!(step_path.is_file(), "STEP missing for `{label}`");
            assert!(stl_path.is_file(), "STL missing for `{label}`");
            let (volume, min, max) = binary_stl_metrics(&stl_path);
            (volume, min, max, out_dir)
        }
        other => panic!("expected analytic STEP+STL export for `{label}`, got {other:?}"),
    }
}

#[test]
fn per_corner_radii_on_rounded_rect_and_rounded_polygon_render_analytic_brep() {
    let rect_src = r#"
        (model
          (part plate
            (extrude (rounded-rect 40mm 30mm :radii '(10.4mm 10.4mm 2.6mm 2.6mm)) 5mm)))
    "#;
    let (vol, min, max, dir) =
        render_native_metrics("rounded-rect-radii", rect_src, &DesignParams::new());
    let _ = std::fs::remove_dir_all(&dir);
    // Area = 40*30 - (4 - pi)/4 * (2*10.4^2 + 2*2.6^2) = 1200 - 0.2146018 * (216.32 + 13.52) ≈ 1150.68 mm^2 -> V ≈ 5753.4 mm^3
    let expected_area =
        40.0 * 30.0 - (1.0 - std::f64::consts::FRAC_PI_4) * (2.0 * 10.4 * 10.4 + 2.0 * 2.6 * 2.6);
    let expected_vol = expected_area * 5.0;
    assert!(
        (vol - expected_vol).abs() < 2.0,
        "expected volume ~{expected_vol:.2}, got {vol:.2}"
    );
    assert!((max[0] - min[0] - 40.0).abs() < 0.05);
    assert!((max[1] - min[1] - 30.0).abs() < 0.05);
    assert!((max[2] - min[2] - 5.0).abs() < 0.05);

    let poly_src = r#"
        (model
          (part pad
            (extrude
              (rounded-polygon ((0 0) (40 0) (40 20) (0 20)) :radii '(6 0 3 0))
              4mm)))
    "#;
    let (pvol, _, _, pdir) =
        render_native_metrics("rounded-poly-radii", poly_src, &DesignParams::new());
    let _ = std::fs::remove_dir_all(&pdir);
    let expected_poly_area =
        40.0 * 20.0 - (1.0 - std::f64::consts::FRAC_PI_4) * (6.0 * 6.0 + 3.0 * 3.0);
    let expected_poly_vol = expected_poly_area * 4.0;
    assert!(
        (pvol - expected_poly_vol).abs() < 2.0,
        "expected polygon volume ~{expected_poly_vol:.2}, got {pvol:.2}"
    );
}

#[test]
fn empty_primitive_acts_as_neutral_element_for_conditional_union_and_difference() {
    let source = r#"
        (model
          (params
            (number bump 0mm :min 0 :max 10)
            (toggle cut-hole #f))
          (part body
            (build
              (shape base (box 20mm 20mm 10mm))
              (shape optional-bump
                (if (> bump 0)
                  (translate 0 0 10mm (box 4mm 4mm bump))
                  (empty)))
              (shape optional-cut
                (if cut-hole
                  (translate 0 0 5mm (cylinder 3mm 12mm))
                  (empty)))
              (result (difference (union base optional-bump) optional-cut)))))
    "#;

    // OFF: volume == exact 20*20*10 = 4000
    let (vol_off, _, _, dir_off) = render_native_metrics("empty-off", source, &DesignParams::new());
    let _ = std::fs::remove_dir_all(&dir_off);
    assert!(
        (vol_off - 4000.0).abs() < 1.0,
        "expected 4000, got {vol_off}"
    );

    // ON: bump=5 adds 4*4*5 = 80 -> 4080
    let mut params_on = DesignParams::new();
    params_on.insert("bump".to_string(), ParamValue::Number(5.0));
    let (vol_on, _, _, dir_on) = render_native_metrics("empty-on", source, &params_on);
    let _ = std::fs::remove_dir_all(&dir_on);
    assert!((vol_on - 4080.0).abs() < 1.0, "expected 4080, got {vol_on}");
}

#[test]
fn two_d_sketch_booleans_and_side_wall_plane_slots_render_analytic_brep() {
    // 1. 2D boolean difference on sketches, then extrude
    let sketch_bool_src = r#"
        (model
          (part plate
            (extrude
              (difference
                (rounded-rect 40mm 20mm 3mm)
                (slot-overall 16mm 6mm))
              5mm)))
    "#;
    let (vol_2d, _, _, dir_2d) =
        render_native_metrics("2d-bool", sketch_bool_src, &DesignParams::new());
    let _ = std::fs::remove_dir_all(&dir_2d);
    let outer_area = 40.0 * 20.0 - (1.0 - std::f64::consts::FRAC_PI_4) * 4.0 * 9.0;
    let slot_area = (16.0 - 6.0) * 6.0 + std::f64::consts::PI * 9.0;
    let expected_2d_vol = (outer_area - slot_area) * 5.0;
    assert!(
        (vol_2d - expected_2d_vol).abs() < 2.0,
        "expected 2D boolean vol ~{expected_2d_vol:.2}, got {vol_2d:.2}"
    );

    // 2. Side-wall slot on YZ plane cut through a box without any manual rotation
    let yz_slot_src = r#"
        (model
          (part housing
            (difference
              (box 20mm 30mm 16mm :align '(center center center))
              (extrude (slot-overall 14mm 6mm :plane yz) 30mm :symmetric #t))))
    "#;
    let (vol_yz, min_yz, max_yz, dir_yz) =
        render_native_metrics("yz-slot", yz_slot_src, &DesignParams::new());
    let _ = std::fs::remove_dir_all(&dir_yz);
    let yz_slot_area = (14.0 - 6.0) * 6.0 + std::f64::consts::PI * 9.0;
    let expected_yz_vol = 20.0 * 30.0 * 16.0 - yz_slot_area * 20.0;
    assert!(
        (vol_yz - expected_yz_vol).abs() < 2.0,
        "expected YZ slot cut vol ~{expected_yz_vol:.2}, got {vol_yz:.2}"
    );
    assert!((max_yz[0] - min_yz[0] - 20.0).abs() < 0.05);
    assert!((max_yz[1] - min_yz[1] - 30.0).abs() < 0.05);
    assert!((max_yz[2] - min_yz[2] - 16.0).abs() < 0.05);

    // 3. :plane xz directly on extrude
    let xz_slot_src = r#"
        (model
          (part housing
            (difference
              (box 30mm 20mm 16mm :align '(center center center))
              (extrude (slot-overall 14mm 6mm) 30mm :plane xz :symmetric #t))))
    "#;
    let (vol_xz, _, _, dir_xz) =
        render_native_metrics("xz-slot", xz_slot_src, &DesignParams::new());
    let _ = std::fs::remove_dir_all(&dir_xz);
    assert!(
        (vol_xz - expected_yz_vol).abs() < 2.0,
        "expected XZ slot cut vol ~{expected_yz_vol:.2}, got {vol_xz:.2}"
    );
}
