//! Slice the strip-set mold halves by height ranges into encrypted CTB files for the Saturn
//! 4 Ultra 16K: 100 µm layers with a long rest before each cure, and one 50 µm layer where
//! an exact depth matters (the bottom's parting face, the top's ridge tips). 3DRS Platinum
//! Cure Cast Clear, with the motion from Chitubox Pro's files for this resin.
//!
//!   cargo run --release -p scion-slicer-core --example mold_halves -- bottom|top part.stl part.ctb
//!
//! Prints each layer's range, z and settings, and compares the lit area with the STL's own
//! cross-section at a few heights.

use std::path::Path;

use scion_slicer_core::ranges::{slice_ranges_to_ctb, HeightRange, RangeProfile};
use scion_slicer_core::slice::SliceOptions;
use scion_slicer_core::stl::{self, Mesh};
use scion_slicer_ctb::{LayerSettings, Motion, ResinInfo};
use scion_slicer_goo::Machine;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [half, stl_path, out_path] = &args[..] else {
        return Err("usage: mold_halves bottom|top part.stl part.ctb".into());
    };
    let normal_motion = Motion {
        lift_mm: 0.05,
        lift_speed_mm_min: 60.0,
        lift2_mm: 4.5,
        lift2_speed_mm_min: 240.0,
        retract_speed_mm_min: 240.0,
        retract2_mm: 2.0,
        retract2_speed_mm_min: 60.0,
    };
    let bottom_motion = Motion {
        lift_speed_mm_min: 45.0,
        lift2_mm: 4.0,
        ..normal_motion
    };
    // Rests: 2 s before lift (release), 1.5 s after it, 10 s after retract (before cure).
    let thick = LayerSettings {
        exposure_s: 5.0,
        light_off_s: 0.0,
        rest_before_lift_s: 2.0,
        rest_after_lift_s: 1.5,
        rest_after_retract_s: 10.0,
        pwm: 255,
        motion: normal_motion,
    };
    let thin = LayerSettings {
        exposure_s: 3.1,
        ..thick
    };
    let range =
        |up_to_mm: Option<f64>, layer_height_mm: f64, settings: LayerSettings| HeightRange {
            up_to_mm,
            layer_height_mm,
            settings,
        };
    let ranges = match half.as_str() {
        // 0-5.20 at 100 µm, the parting face 5.20-5.25 at 50 µm, the keying pins above it.
        "bottom" => vec![
            range(Some(5.2), 0.1, thick),
            range(Some(5.25), 0.05, thin),
            range(
                None,
                0.1,
                LayerSettings {
                    rest_after_retract_s: 5.0,
                    ..thick
                },
            ),
        ],
        // 0-4.00 plate, 4.00-5.70 ridges at 100 µm, 5.70-5.75 the ridge tips at 50 µm.
        "top" => vec![
            range(Some(4.0), 0.1, thick),
            range(Some(5.7), 0.1, thick),
            range(None, 0.05, thin),
        ],
        other => return Err(format!("{other}: expected bottom or top")),
    };
    let profile = RangeProfile {
        bottom_layers: 5,
        transition_layers: 0,
        bottom: LayerSettings {
            motion: bottom_motion,
            ..thick
        },
        ranges,
        resin: ResinInfo {
            resin_type: "Platinum Silicone Casting".into(),
            resin_name: "3DRS Platinum Cure Cast Clear".into(),
            profile_name: "3DRS - Platinum Cure Cast Clear - 50um - On-Plate Normal".into(),
            density_g_ml: 1.11,
            price_per_kg: 144.1,
            color: [255, 255, 255, 0],
        },
        anti_alias_level: 4,
        drop_blank_last_layer: false,
        coverage: None,
    };
    let machine = Machine::saturn_4_ultra_16k();
    let mesh = stl::load(Path::new(stl_path))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (bytes, report) =
        slice_ranges_to_ctb(&mesh, &machine, &profile, &SliceOptions::default(), now)?;
    std::fs::write(out_path, &bytes).map_err(|e| e.to_string())?;
    println!(
        "{out_path}: {} layers, {} bytes, print time {} s, {:.3} ml, {:.2} g",
        report.layers.len(),
        report.bytes,
        report.print_time_s,
        report.volume_ml,
        report.weight_g
    );
    let pitch = [
        machine.display_width_mm as f64 / machine.resolution_x as f64,
        machine.display_height_mm as f64 / machine.resolution_y as f64,
    ];
    println!("layer range z_mm sample_mm exposure before_lift after_lift after_retract lift lit_mm2 stl_mm2");
    for (l, lit) in report.layers.iter().zip(&report.lit_pixels) {
        let s = &l.settings;
        let lit_mm2 = *lit as f64 * pitch[0] * pitch[1];
        let stl_mm2 = section_area(&mesh, mesh.bbox_min[2] + l.sample_z_mm);
        println!(
            "{:>3} {} {:.7} {:.3} {} {} {} {} {}+{}@{}/{} {:.2} {:.2}",
            l.index,
            l.range + 1,
            l.z_mm,
            l.sample_z_mm,
            s.exposure_s,
            s.rest_before_lift_s,
            s.rest_after_lift_s,
            s.rest_after_retract_s,
            s.motion.lift_mm,
            s.motion.lift2_mm,
            s.motion.lift_speed_mm_min,
            s.motion.lift2_speed_mm_min,
            lit_mm2,
            stl_mm2
        );
    }
    Ok(())
}

/// The area of a closed mesh's cross-section at height `z`, from the segments where its
/// triangles cross the plane, each oriented by its triangle's normal (shoelace formula).
fn section_area(mesh: &Mesh, z: f64) -> f64 {
    let mut twice = 0.0;
    for t in &mesh.triangles {
        let p = [t.a, t.b, t.c].map(|v| [v.x as f64, v.y as f64, v.z as f64]);
        let mut cut = Vec::with_capacity(2);
        for i in 0..3 {
            let (a, b) = (p[i], p[(i + 1) % 3]);
            if (a[2] < z) != (b[2] < z) {
                let f = (z - a[2]) / (b[2] - a[2]);
                cut.push([a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])]);
            }
        }
        if cut.len() != 2 {
            continue;
        }
        let (u, w) = (
            [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]],
            [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]],
        );
        let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2]];
        // Walk with the outside on the right: along (-ny, nx).
        let (mut a, mut b) = (cut[0], cut[1]);
        if (b[0] - a[0]) * -n[1] + (b[1] - a[1]) * n[0] < 0.0 {
            std::mem::swap(&mut a, &mut b);
        }
        twice += a[0] * b[1] - b[0] * a[1];
    }
    (twice / 2.0).abs()
}
