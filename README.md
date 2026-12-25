# Lobo

Lobo is a Rust-first home robotics project. The goal is a mobile robot that can follow spoken requests, remember where it saw objects and check that a target is still there before reaching for it.

[Project context and restart guide](CONTEXT.md) · [Coding checklist](docs/coding-checklist.md) · [Robot architecture and experiments](docs/jetson-robot-plan.md)

**Working today** — The [depth lab](#depth-lab) turns synthetic depth frames into 3D points. It includes a CPU benchmark and two interactive viewers. The camera, network and robot control components below are planned.

## Planned architecture

The **Jetson Orin Nano** keeps track of the scene and decides whether a movement is safe to start or continue. The **RTX 3090 server** interprets requests and proposes the next action.

```mermaid
flowchart TD
    subgraph robot["Robot"]
        camera["RealSense D435<br/>Onboard stereo depth"]
        capture["Jetson Orin Nano<br/>Rust and librealsense"]
        scene["3D geometry and object tracking"]
        check["Check target, reach and clearance"]
        motion["Execute and verify locally"]
        camera -->|USB · RGB and depth| capture
        capture --> scene
        scene -->|Current observations| check
        check -->|Approved step| motion
    end
    subgraph server["Home server · RTX 3090"]
        inference["Speech and visual reasoning"]
        planner["Task planning"]
        memory[("Spatial memory")]
        inference --> planner
        memory <--> planner
    end
    scene -->|Zenoh · Voice and scene| inference
    planner -->|Zenoh · Skill and target ID| check
    motion -->|Local commands| motors["Motor controller<br/>Watchdog and physical cutoff"]
```

**Across Wi-Fi**, Zenoh will carry Protobuf messages between the robot and server. Continuous depth frames and motor commands stay on the robot. The server receives speech, selected images and object track IDs. It returns a proposal tied to a specific request and scene.

For example, suppose someone swaps two similar toys while the server is deciding which one to pick. The Jetson checks the latest track and depth before moving. If the identity is uncertain, Lobo asks for clarification. It rejects stale or duplicate proposals and can stop locally if the connection drops.

### Where the code runs

| Component | Responsibility |
| --- | --- |
| RealSense D435 | Compute stereo depth. A Rust adapter on the Jetson reads the depth scale, calibration and synchronized color and depth frames. |
| Jetson Orin Nano | Convert depth into XYZ coordinates, track objects and validate motion in Rust. Compare CPU and CUDA implementations on the device. ROS 2 is an option for integrating Nav2 and MoveIt. |
| RTX 3090 server | Coordinate tasks and memory in Rust. Run speech and vision models in Python. Use recorded scenes for replay, simulation and training. |
| Motor controller | Drive the base and arm with an independent watchdog and physical emergency stop. |

**Next experiment** — Run a synthetic camera publisher and a Rust depth processor on one machine. Send a Protobuf frame over Zenoh and verify that the resulting point cloud matches the direct Rust calculation.

## Depth lab

Run `cargo run` with stable Rust from the repository root. Run `cargo test` to check the [lab reference pixels](docs/jetson-robot-plan.md#1-generate-a-tiny-world), invalid depths and an odd-sized frame. No camera or GPU is required.

### Explore and measure

For a touch-friendly demo, open [examples/mobile.html](examples/mobile.html) in a browser. It recreates the same scene in JavaScript without a Rust build. Drag to rotate, tap to select a pixel and press Play.

Run `cargo run --locked --release --example viewer` and open `target/lobo.html` in a browser. The file works offline. Drag to rotate, scroll to zoom and click a point to select a sampled pixel. Play the sequence or scrub from the first frame to the last. The white line follows the same pixel as the visible surface changes. Rust computes the full cloud and exports every fifth row and column for display.

Run `cargo bench --locked --bench depth` for the sequential CPU baseline. See the [measurement notes](docs/coding-checklist.md) before comparing machines.

### Follow one pixel
[The scene generator](src/synthetic.rs) places a flat box face 1 metre in front of the camera and a wall at 2 metres. The box moves right between frames. Choose a pixel with two arguments.

| Command | First frame | Second frame |
| --- | --- | --- |
| `cargo run -- 420 240` | Wall | Box |
| `cargo run -- 220 240` | Box | Wall |
| `cargo run -- 320 240` | Wall | Wall |
| `cargo run -- 0 0` | Missing | Missing |

The pixel fixes a viewing direction. At (420, 240) the horizontal offset is 100 pixels and the focal length is 500 pixels. The visible point is therefore 100/500 of its forward depth to the right of the camera. When the box covers the wall, X goes from 0.4 to 0.2 metres. These are two different surfaces along the same ray.

### Try a change

In `scene`, change `fill(1000)` to `fill(500)`. Predict X and Z at (420, 240) before running again. The second frame should give X = 0.1 m and Z = 0.5 m.

[The geometry code](src/lib.rs) takes packed, rectified Z16 samples and converts them to metres once. The 1 mm unit and camera calibration are synthetic. A future D435 adapter must supply the actual scale and intrinsics and handle row padding. Compare against SDK deprojection on recorded frames before relying on live measurements.
