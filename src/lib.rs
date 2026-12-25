pub mod synthetic;

/// Rectified camera model. Focal lengths and principal point are in pixels.
pub struct Intrinsics {
    pub fx: f32,
    pub fy: f32,
    pub cx: f32,
    pub cy: f32,
}

/// Camera coordinates in metres, with X right, Y down and Z forward.
/// The fourth component is 1 for valid points and 0 for missing depth.
pub fn deproject(u: usize, v: usize, z: f32, k: &Intrinsics) -> [f32; 4] {
    if !z.is_finite() || z <= 0.0 {
        return [0.0; 4];
    }
    let x = (u as f32 - k.cx) * z / k.fx;
    let y = (v as f32 - k.cy) * z / k.fy;
    [x, y, z, 1.0]
}

/// One tightly packed, row-major Z16 image. A camera adapter supplies the
/// actual stream calibration and scale and removes any row padding.
pub fn point_cloud(
    raw: &[u16],
    width: usize,
    metres_per_unit: f32,
    k: &Intrinsics,
) -> Vec<[f32; 4]> {
    assert!(width > 0 && raw.len() % width == 0);
    assert!(metres_per_unit.is_finite() && metres_per_unit > 0.0);
    raw.iter()
        .enumerate()
        .map(|(i, &sample)| {
            let z = sample as f32 * metres_per_unit;
            deproject(i % width, i / width, z, k)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const K: Intrinsics = Intrinsics {
        fx: 500.,
        fy: 500.,
        cx: 320.,
        cy: 240.,
    };

    #[test]
    fn lab_reference_pixels() {
        assert_eq!(deproject(320, 240, 2., &K), [0., 0., 2., 1.]);
        assert_eq!(deproject(420, 240, 2., &K), [0.4, 0., 2., 1.]);
        assert_eq!(deproject(320, 190, 2., &K), [0., -0.2, 2., 1.]);
        assert_eq!(deproject(420, 240, 1., &K), [0.2, 0., 1., 1.]);
    }

    #[test]
    fn missing_depth_has_no_point() {
        for z in [0., -1., f32::INFINITY, f32::NAN] {
            assert_eq!(deproject(0, 0, z, &K), [0.; 4]);
        }
    }

    #[test]
    fn odd_image_uses_supplied_scale_and_reaches_last_pixel() {
        let mut raw = vec![0; 641 * 481];
        raw[480 * 641 + 640] = 4000;
        let points = point_cloud(&raw, 641, 0.0005, &K);
        assert_eq!(points.len(), raw.len());
        assert_eq!(points[0], [0.; 4]);
        assert_eq!(points[raw.len() - 1], [1.28, 0.96, 2., 1.]);
    }
}
