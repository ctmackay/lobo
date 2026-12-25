use lobo_depth::{Intrinsics, point_cloud};
use std::{hint::black_box, time::Instant};

fn main() {
    for (width, height) in [(640usize, 480usize), (1280, 720)] {
        let k = Intrinsics {
            fx: width as f32 * 500. / 640.,
            fy: width as f32 * 500. / 640.,
            cx: width as f32 / 2.,
            cy: height as f32 / 2.,
        };
        // Fixed depth ramp from 1 to 3 m with regular gaps.
        let raw: Vec<u16> = (0..width * height)
            .map(|i| {
                if i % 97 == 0 {
                    0
                } else {
                    1000 + (i % 2001) as u16
                }
            })
            .collect();
        let run = || {
            point_cloud(
                black_box(&raw),
                black_box(width),
                black_box(0.001),
                black_box(&k),
            )
        };
        for _ in 0..10 {
            black_box(run());
        }
        let mut samples = Vec::with_capacity(101);
        for _ in 0..101 {
            let start = Instant::now();
            let cloud = black_box(run());
            samples.push(start.elapsed());
            drop(cloud);
        }
        samples.sort_unstable();
        let ms = samples[50].as_secs_f64() * 1000.;
        println!(
            "{width}x{height}  median {ms:.3} ms/frame  ({:.1}% of 30 FPS budget)",
            ms * 3.
        );
    }
}
