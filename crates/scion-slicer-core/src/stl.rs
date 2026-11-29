//! Loading binary STL files into the engine's triangle type.

use std::path::Path;

use dragonfruit_slicing_engine::geometry::{parse_triangles, Triangle};

/// A loaded mesh and its bounding box in mm.
pub struct Mesh {
    pub triangles: Vec<Triangle>,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
}

impl Mesh {
    /// The area of the mesh's cross-section at height `z` (in the STL's own coordinates),
    /// in mm², from the segments where its triangles cross the plane, each oriented by its
    /// triangle's normal (shoelace formula). Exact for a closed mesh; at a height where a
    /// horizontal face lies, the answer depends on which side each triangle rounds to.
    pub fn section_area_mm2(&self, z: f64) -> f64 {
        let mut twice = 0.0;
        for t in &self.triangles {
            let p = [t.a, t.b, t.c].map(|v| [v.x as f64, v.y as f64, v.z as f64]);
            let mut cut = [[0.0f64; 2]; 2];
            let mut n_cut = 0;
            for i in 0..3 {
                let (a, b) = (p[i], p[(i + 1) % 3]);
                if (a[2] < z) != (b[2] < z) && n_cut < 2 {
                    let f = (z - a[2]) / (b[2] - a[2]);
                    cut[n_cut] = [a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])];
                    n_cut += 1;
                }
            }
            if n_cut != 2 {
                continue;
            }
            let u = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
            let w = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
            let (nx, ny) = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2]);
            // Walk with the outside on the right: along (-ny, nx).
            let [mut a, mut b] = cut;
            if (b[0] - a[0]) * -ny + (b[1] - a[1]) * nx < 0.0 {
                std::mem::swap(&mut a, &mut b);
            }
            twice += a[0] * b[1] - b[0] * a[1];
        }
        (twice / 2.0).abs()
    }
}

/// Load a binary STL. ASCII STL is not supported yet.
pub fn load(path: &Path) -> Result<Mesh, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let flat = parse_binary(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut bbox_min = [f64::INFINITY; 3];
    let mut bbox_max = [f64::NEG_INFINITY; 3];
    for v in flat.chunks_exact(3) {
        for i in 0..3 {
            bbox_min[i] = bbox_min[i].min(v[i] as f64);
            bbox_max[i] = bbox_max[i].max(v[i] as f64);
        }
    }
    Ok(Mesh {
        triangles: parse_triangles(&flat),
        bbox_min,
        bbox_max,
    })
}

/// Vertex positions of a binary STL as a flat list (x, y, z of each corner of each
/// triangle in turn).
pub fn parse_binary(bytes: &[u8]) -> Result<Vec<f32>, String> {
    if bytes.len() < 84 {
        return Err("too short to be a binary STL".into());
    }
    let count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
    let expected = 84 + count * 50;
    if bytes.len() < expected {
        if bytes.starts_with(b"solid") {
            return Err("ASCII STL is not supported yet; export it as binary".into());
        }
        return Err(format!(
            "header says {count} triangles but the file holds fewer"
        ));
    }
    if count == 0 {
        return Err("the mesh has no triangles".into());
    }
    let mut flat = Vec::with_capacity(count * 9);
    for t in 0..count {
        let o = 84 + t * 50 + 12; // skip the facet normal
        for k in 0..9 {
            let at = o + k * 4;
            flat.push(f32::from_le_bytes([
                bytes[at],
                bytes[at + 1],
                bytes[at + 2],
                bytes[at + 3],
            ]));
        }
    }
    Ok(flat)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_short_and_ascii_files() {
        assert!(parse_binary(b"solid x").is_err());
        let mut ascii = b"solid cube\n".to_vec();
        ascii.resize(84, b' ');
        ascii[80..84].copy_from_slice(&5u32.to_le_bytes());
        assert!(parse_binary(&ascii).unwrap_err().contains("ASCII"));
    }

    #[test]
    fn section_area_subtracts_holes() {
        // A 10 × 10 × 6 box with a 4 × 4 cavity from z 2 to 4 (faces turned inward).
        let mut flat = Vec::new();
        for (lo, hi, inward) in [
            ([0.0f32, 0.0, 0.0], [10.0f32, 10.0, 6.0], false),
            ([3.0, 3.0, 2.0], [7.0, 7.0, 4.0], true),
        ] {
            let c = |i: usize| {
                [
                    if i & 1 == 0 { lo[0] } else { hi[0] },
                    if i & 2 == 0 { lo[1] } else { hi[1] },
                    if i & 4 == 0 { lo[2] } else { hi[2] },
                ]
            };
            for f in [
                [0, 2, 3, 1],
                [4, 5, 7, 6],
                [0, 1, 5, 4],
                [2, 6, 7, 3],
                [0, 4, 6, 2],
                [1, 3, 7, 5],
            ] {
                let mut q = f.map(c);
                if inward {
                    q.reverse();
                }
                for v in [q[0], q[1], q[2], q[0], q[2], q[3]] {
                    flat.extend_from_slice(&v);
                }
            }
        }
        let mesh = Mesh {
            triangles: parse_triangles(&flat),
            bbox_min: [0.0; 3],
            bbox_max: [10.0, 10.0, 6.0],
        };
        assert!((mesh.section_area_mm2(1.0) - 100.0).abs() < 1e-9);
        assert!((mesh.section_area_mm2(3.0) - 84.0).abs() < 1e-9);
        assert_eq!(mesh.section_area_mm2(7.0), 0.0);
    }

    #[test]
    fn reads_one_triangle() {
        let mut b = vec![0u8; 84];
        b[80..84].copy_from_slice(&1u32.to_le_bytes());
        b.extend_from_slice(&[0u8; 12]);
        for v in [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[0, 0]);
        assert_eq!(
            parse_binary(&b).unwrap(),
            vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]
        );
    }
}
