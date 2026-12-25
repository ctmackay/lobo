# Lobo project context

Lobo is a home robot project for learning Rust, CUDA and robotics by building a voice-controlled mobile manipulator with spatial memory. The first demo can run before we have a chassis. Name one of two similar toys, hide it, then move the other into its place while the planner is thinking. The robot should remember the last sighting and ask for clarification before acting on uncertain identity.

## Resume on Ubuntu

**Next task — define and round-trip a Protobuf depth frame before connecting two local Zenoh processes.** The [coding checklist](docs/coding-checklist.md) records the sequential benchmark and viewer results. Defer CPU optimization until after messaging. No camera, GPU or running server is needed.

With GitHub SSH access, a C linker and stable Rust supporting edition 2024, run the following on a fresh machine.

```sh
git clone git@github.com:ctmackay/lobo.git
cd lobo
cargo test --locked
cargo run --locked --release -- 420 240
```

The last command should print two XYZ positions in metres, (0.4, 0, 2) and (0.2, 0, 1). The Windows toolchain and temporary experiments under `target/` are local build files. Install Rust separately on Ubuntu.

For a new coding session, ask “Read CONTEXT.md and docs/coding-checklist.md. Check the current source, then walk me through the next unchecked task.”

## What works today

The repository contains a dependency-free Rust depth lab. [synthetic.rs](src/synthetic.rs) generates two 640 × 480 frames of a box moving across a wall. [lib.rs](src/lib.rs) converts each packed Z16 image into a row-major cloud of four floats per pixel, [X, Y, Z, valid]. Three tests cover reference points, invalid depth and an odd-sized image with a different scale. The lab has been tested on Windows. Ubuntu and hardware integration remain unverified.

### Geometry we've covered

- The camera origin is (0, 0, 0). Imagine one laser ray per pixel. Calibration fixes each ray's direction. Depth Z measures distance along the forward axis, which differs from distance along an angled ray.
- In the simulation, (320, 240) looks straight ahead. At (420, 240), the ray points right by (420 − 320) / 500 = 0.2 metres per metre forward. X halves when a box at 1 m covers the wall at 2 m.
- For rectified images, X = (u − cx) Z / fx and Y = (v − cy) Z / fy. X points right and Y down. Focal lengths in pixels relate image offsets to angles. Recompute ray factors when calibration or image geometry changes.
- Each pixel can be processed independently. Object identification comes later, using aligned color and depth to locate a selected object.

### Preliminary CPU measurements

A temporary optimized Windows experiment measured 101 frames per configuration at 640 × 480, including allocation and fresh worker creation. Outputs matched the sequential reference.

| CPU threads | Median ms/frame |
| ---: | ---: |
| 1 | 2.998 |
| 2 | 1.878 |
| 4 | 1.597 |
| 8 | 1.480 |

The harness was never committed and the CPU model was not recorded. Treat these numbers as exploratory. Use the sequential benchmark in `benches/depth.rs` when comparing precomputed rays, pooled Rayon workers and their combination. Later, time CUDA kernel execution and end-to-end processing separately.

## Hardware and design direction

The [original robot plan](docs/jetson-robot-plan.md) contains broader experiments. The D435 and Zenoh choices below supersede its OAK and HTTP examples for our next prototypes. The sequential lab, benchmark and offline viewer are implemented.

| Component | Intended role and rationale |
| --- | --- |
| Owned RealSense D435 | The camera computes stereo depth. Read Z16 frames through librealsense behind a Rust adapter. Use actual scale, stride and intrinsics. Record frames for replay and compare XYZ against SDK deprojection. |
| Owned RTX 3090 server | Move development to native Ubuntu, with 24.04 LTS proposed. Run speech, vision-language reasoning, planning, memory search, simulation and training here. |
| Target Jetson Orin Nano | Keep capture, geometry, tracking, collision checks and action validation local so the robot can stop safely if Wi-Fi fails. Confirm the module, JetPack version and ARM64 camera bindings on hardware. |
| Rust on both machines | Share geometry, message types and tests. Use narrow native adapters for SDKs, CUDA C++ for kernels and Python for model work when useful. |
| Zenoh and Protobuf | Prototype publish/subscribe and planner queries with typed payloads on localhost. Keep raw streams near the camera and send selected evidence over Wi-Fi. Consider ROS 2 locally for Nav2 or MoveIt. |

The server proposes skills. The robot must reject expired, duplicated or unknown requests and recheck identity, depth and reachability before motion. Start in simulation with toys. Physical deployment needs an independent watchdog, motor cutoff and emergency stop.

## How to work together

Explain the theory alongside the Rust code. Use small numerical examples, diagrams and experiments where we predict the result before running it. Keep the sequential implementation as the correctness reference. Choose the production processing path after measuring on the target device.

Keep task status, commands and verified results in the checklist. Update this file when the next milestone or a design decision changes so another session can resume without the original chat.
