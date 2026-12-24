# Lobo depth lab

[Project context and restart guide](CONTEXT.md) · [Coding checklist](docs/coding-checklist.md) · [Robot architecture and experiments](docs/jetson-robot-plan.md)

Run `cargo run` with stable Rust from the repository root. Run `cargo test` to check the [lab reference pixels](docs/jetson-robot-plan.md#1-generate-a-tiny-world), invalid depths and an odd-sized frame. No camera or GPU is required.

## Follow one pixel

[The scene generator](src/main.rs) places a flat box face 1 metre in front of the camera and a wall at 2 metres. The box moves right between frames. Choose a pixel with two arguments.

| Command | First frame | Second frame |
| --- | --- | --- |
| `cargo run -- 420 240` | Wall | Box |
| `cargo run -- 220 240` | Box | Wall |
| `cargo run -- 320 240` | Wall | Wall |
| `cargo run -- 0 0` | Missing | Missing |

The pixel fixes a viewing direction. At (420, 240) the horizontal offset is 100 pixels and the focal length is 500 pixels. The visible point is therefore 100/500 of its forward depth to the right of the camera. When the box covers the wall, X goes from 0.4 to 0.2 metres. These are two different surfaces along the same ray.

## Try a change

In `scene`, change `fill(1000)` to `fill(500)`. Predict X and Z at (420, 240) before running again. The second frame should give X = 0.1 m and Z = 0.5 m.

[The geometry code](src/lib.rs) takes packed, rectified Z16 samples and converts them to metres once. The 1 mm unit and camera calibration are synthetic. A future D435 adapter must supply the actual scale and intrinsics and handle row padding. Compare against SDK deprojection on recorded frames before relying on live measurements.
