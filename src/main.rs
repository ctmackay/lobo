use lobo_depth::{
    point_cloud,
    synthetic::{HEIGHT, K, WIDTH, scene},
};

fn main() -> Result<(), &'static str> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let usage = "Expected pixel coordinates, e.g. cargo run -- 420 240";
    let (u, v): (usize, usize) = match args.as_slice() {
        [] => (420, 240),
        [x, y] => (x.parse().map_err(|_| usage)?, y.parse().map_err(|_| usage)?),
        _ => return Err(usage),
    };
    if u >= WIDTH || v >= HEIGHT {
        return Err("Pixel outside image. Use x = 0..639 and y = 0..479.");
    }
    let i = v * WIDTH + u;
    println!("Synthetic 640x480 | pixel ({u}, {v}) | 1 raw unit = 1 mm");
    for (frame, left) in [(1, 170), (2, 370)] {
        let raw = scene(left);
        let points = point_cloud(&raw, WIDTH, 0.001, &K);
        let [x, y, z, valid] = points[i];
        print!("Frame {frame} | box left edge {left} | raw {} | ", raw[i]);
        if valid == 0.0 {
            println!("missing depth");
        } else {
            println!("XYZ ({x:.3}, {y:.3}, {z:.3}) m");
        }
    }
    Ok(())
}
