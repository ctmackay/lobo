use lobo_depth::{
    point_cloud,
    synthetic::{HEIGHT, K, WIDTH, scene},
};
use std::{fmt::Write, fs, io};

fn main() -> io::Result<()> {
    // Keep every fifth row and column, including the lab pixel (420, 240).
    let mut frames = String::new();
    for left in (170..=370).step_by(10) {
        let cloud = point_cloud(&scene(left), WIDTH, 0.001, &K);
        frames.push('[');
        for v in (0..HEIGHT).step_by(5) {
            for u in (0..WIDTH).step_by(5) {
                let [x, y, z, valid] = cloud[v * WIDTH + u];
                if valid > 0. {
                    write!(frames, "[{u},{v},{x:.3},{y:.3},{z:.3}],").unwrap();
                }
            }
        }
        frames.push_str("],\n");
    }
    fs::create_dir_all("target")?;
    let path = "target/lobo.html";
    fs::write(
        path,
        include_str!("viewer.html").replace("/*FRAMES*/", &frames),
    )?;
    println!("Open {} in a browser", fs::canonicalize(path)?.display());
    Ok(())
}
