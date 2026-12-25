use crate::Intrinsics;
pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 480;

pub fn scene(left: usize) -> Vec<u16> {
    let mut raw = vec![2000; WIDTH * HEIGHT];
    for row in raw.chunks_exact_mut(WIDTH).skip(180).take(120) {
        row[left..left + 100].fill(1000);
    }
    raw[0] = 0; // Simulate a missing measurement.
    raw
}

pub const K: Intrinsics = Intrinsics {
    fx: 500.,
    fy: 500.,
    cx: 320.,
    cy: 240.,
};
