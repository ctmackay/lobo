# A Rust-first home robot on Jetson Orin Nano

Planning notes · 17 December 2026 · Research and proposed experiments

## Handoff for the main chat

I have a home server with an idle RTX 3090. I want to learn Rust and CUDA by building a voice-controlled mobile robot with stereo vision, persistent spatial memory and a gripper. Use the Jetson Orin Nano for sensing and execution, and the 3090 for visual reasoning, training and replay. Start on the server with recorded scenes and a simulated robot. My first two experiments are a planner that handles a moving target and a CUDA depth kernel launched from Rust. The hardware design and model choices below are proposals. No benchmarks have been run.

**The first demo** should work before buying a chassis. Put two similar yellow toys on a desk, name one, hide it, then ask where it is. While the server is thinking, move the other toy into its place. The interesting moment is when the robot says “I saw it next to the mug, but I can’t tell which one is there now.” That tests memory, language, geometry and the ability to recognize when an answer has gone stale.

[Two-machine design](#two-machines-one-robot) · [Worked example](#one-command-from-voice-to-verification) · [CUDA lab](#first-rust-and-cuda-lab) · [Build order](#build-order-and-acceptance-tests)

## What success looks like

“Where’s Lux?” should produce an answer that distinguishes a current observation from a last-known location. “Pick up that toy banana” should trigger a clarification if two objects match. The robot should check whether the grasp worked and update its plan if the object moved.

For the first end-to-end test, use a stuffed animal as a named destination and place a toy banana in a basket nearby. Keep testing physically separated from Lux. Exclude autonomous approaches to the baby, direct handoffs and food delivery. A person’s identity or a model’s confidence must never authorize movement. Plan for independent motor cutoff, physical emergency stop and a watchdog. A software collision monitor is only an additional layer. See [Nav2 Collision Monitor](https://docs.nav2.org/rolling/configuration_and_development/configuration_guide/core_servers/collision_monitor/configuring_collision_monitor_node/).

## Two machines, one robot

The 3090 changes the first purchase decision. Keep the Nano as the target and defer the Orin NX decision until the local workload has been measured. The [RTX 3090 has 24 GB of dedicated VRAM](https://www.nvidia.com/en-us/geforce/graphics-cards/30-series/rtx-3090-3090ti/). The assumed Nano has 8 GB shared by Linux, applications and GPU work. Each machine has its own memory budget. A network request has to carry whatever information the other machine needs.

```text
Robot                                                   Home server
┌──────────────────────────────┐             ┌─────────────────────────────┐
│ Jetson Orin Nano             │             │ RTX 3090                    │
│                              │  question   │                             │
│ cameras → depth → tracks     │  + evidence │ speech and visual reasoning │
│                     ↓        ├────────────►│ reference resolution        │
│ current scene + task state   │             │ skill selection             │
│                     ↓        │◄────────────┤                             │
│ validate proposed skill      │  proposal   │ replay and training         │
│          ↓          ↑        │             │ run separately from live AI │
│ local controller → verify    │             └─────────────────────────────┘
└──────────────┬───────────────┘
               ↓
   independent motor controller
   watchdog and physical cutoff
```

### Where each decision belongs

| Question | Owner | What crosses the network |
|---|---|---|
| Is the path still clear? | Jetson and local control hardware | Nothing required for the decision |
| Which yellow thing did I mean? | 3090 visual-language model, with a human clarification if needed | Utterance, candidate IDs, a context image and selected crops |
| Where is it right now? | Jetson | The server selects an ID. The robot measures a fresh pose locally. |
| How do I close the gripper? | Local controller or validated local manipulation policy | For experiments, a remote policy can predict actions for replay comparison. |
| What happened earlier today? | Local event log, optionally indexed on the server | Selected observation events with timestamps and evidence references |
| Would a different policy have grasped better? | 3090 offline evaluation | Recorded episodes, calibration, policy versions and outcomes |

There are two distinct uses of the GPU server. **During a task** it answers occasional questions about a scene. **Between tasks** it can run slower models over the same recordings, compare outputs, label candidate failures and train a policy. Schedule those jobs separately at first. A saturated GPU can leave a perfectly healthy network waiting seconds for a reply.

### How much video should travel over Wi-Fi?

At 1280 × 720 and 30 frames per second, an uncompressed RGB stream uses 82.94 MB/s. A registered 16-bit depth stream adds 55.30 MB/s. Together that is **1.11 Gbit/s before overhead**, even without a wrist camera. This is why the first design keeps the continuous stream on the robot.

For comparison, assume one 200 KB compressed context frame plus two 50 KB crops per query. At two queries per second that is about 4.8 Mbit/s. Those sizes are illustrative. Record actual payloads and test whether compression obscures small details. Send the full context when a phrase depends on spatial relationships such as “the one behind the cup.” Keep calibrated depth local for precise measurement.

Start with one request and response over the private LAN. A Rust client and a Python inference endpoint can exchange structured metadata and JPEG attachments over HTTP. Add streaming or gRPC when a measured need emerges. Keep ROS 2 traffic on the robot initially. Authenticate the endpoint, restrict access to the intended devices, and disable image logging by default. Use toy-only recordings while building the system.

### How to size a model for the 3090

Start with a small instruction-following vision-language model on a set of saved frames. For a rough lower bound, a 7-billion-parameter model at two bytes per parameter needs about 14 GB of weights. At four bits it needs roughly 3.5 GB before quantization metadata. The visual encoder, intermediate activations, attention cache, runtime and other processes also consume VRAM. Training adds gradients and optimizer state. Benchmark one workload at a time before assuming a model will fit alongside speech or another policy.

Try the same 20 scenes with two model sizes. Grade target selection, sensible requests for clarification and response time. Include absent objects and swapped positions. A larger model earns its place if it resolves more of the hard cases without making its answers too old to use.

## One command from voice to verification

> “Put that toy banana in the basket by the bear.”

1. **Hear.** The Jetson records the utterance. For the first demo, use push-to-talk and let the server transcribe. Keep a local cancel path independent of speech recognition.
2. **Ground the words.** The scene contains two yellow objects and two baskets. The robot sends a wide image with numbered candidates. If neither speech nor the image distinguishes the toy, ask “The one beside the mug?” A pointing gesture would require its own evidence.
3. **Resolve the reference.** The server returns a proposed skill and observation IDs. Its output is restricted to the skills the robot advertises.
4. **Check the scene again.** The robot confirms the selected track is still visible, the observation is fresh and the target still has usable depth. Resolve the current pose in the robot frame. If the object moved, update the approach. If identity is ambiguous, ask again.
5. **Execute one step.** In simulation, approach the target and switch to the wrist camera for the last part of the grasp. Check reachability, joint limits and clearance locally. An unreachable counter should produce an explanation.
6. **Verify.** If the gripper closes but the toy remains on the table, record a failed grasp. If the toy disappears, gather another view. Confirm placement by observing it inside the correct basket after release.

### A minimal interface between Rust and the model

Example request metadata, with image bytes sent separately.

```json
{
  "request_id": "r42",
  "scene": 183,
  "utterance": "Put the toy banana beside the mug in the basket by the bear",
  "allowed_skills": ["inspect", "pick", "clarify"],
  "candidates": [
    {"id": "t9", "label": "toy banana", "near": "mug"},
    {"id": "t12", "label": "toy banana", "near": "book"},
    {"id": "b4", "label": "basket", "near": "bear"}
  ]
}
```

Example reply for the next step.

```json
{"request_id":"r42","scene":183,"skill":"pick","target":"t9","destination":"b4"}
```

The Rust side stores the capture time using its own monotonic clock. It checks the request ID, cancellation state, skill, candidate IDs, target age and current evidence. The proposed skill goes through the local state machine. A duplicate reply cannot trigger a second pick. An unrelated change elsewhere in the room need not invalidate the task if the relevant observations still check out.

### The failure cases worth demonstrating

| Injected fault | Expected behavior |
|---|---|
| Server returns a convincing but nonexistent target | Reject the unknown ID and request another observation. |
| A toy moves while the model is thinking | Discard stale geometry. Reacquire the target or ask for help. |
| Wi-Fi drops before a new step | Expire the request. Pause server-dependent steps and preserve local collision monitoring. |
| Wi-Fi drops while carrying an object | Use a tested, local, task-specific stop or hold procedure. Never assume opening the gripper is safe. |
| A late reply arrives after cancellation or reconnect | Ignore it. Require a new task decision from fresh evidence. |
| Training occupies the 3090 | Bound the queue, discard expired requests and report that reasoning is unavailable. |

Measure **capture-to-decision age** on the Jetson, including encoding, queuing, inference and the return trip. As an example, an object moving at 0.4 m/s travels 20 cm in half a second. A fluent answer can be geometrically useless. Derive freshness limits from measured motion and tolerances for each skill.

## Memory that survives a change of body

Separate a single observation, a short-lived track and a named entity. A track can disappear behind the sofa. A named toy can remain in memory for years. The relation between the two is a hypothesis that can be corrected.

```text
Entity   toy-17     “yellow banana”       confirmed by owner
Event    10:03:01   seen beside mug       track t9, map v3
Event    10:03:04   occluded              no current position
Event    10:03:11   possible match        track t21, needs confirmation
```

Keep observations in an append-only SQLite event table and derive the current scene from them. Save map and calibration versions so old coordinates do not silently migrate into a new map. Support deletion of personal observations and derived embeddings. For “Where’s Lux?” a last-seen answer includes when and where, and never implies continuous monitoring.

The same history can follow the robot from a desk camera to wheels and eventually to a quadruped. Each body declares its available skills, reach and sensors. Camera calibrations, grasp policies and control limits must be established for each body.

## Architecture and rationale

| Responsibility | Proposed implementation | Why |
|---|---|---|
| World model, task execution, sensor timing, recording and replay | Rust | Typed coordinate frames and explicit ownership help catch mistakes across concurrent components. |
| Device drivers, navigation and arm planning | Vendor drivers, ROS 2, Nav2 and MoveIt | Reuse existing components over messages and actions. Verify support for the selected arm and base. |
| GPU inference | TensorRT through a small C++ adapter | Keep engine loading, buffers, streams and error handling behind one tested interface. |
| Custom GPU work | CUDA kernels launched from Rust via cudarc | Useful for measured bottlenecks such as depth projection or voxel filtering. |
| Training and initial model evaluation | Python, PyTorch and LeRobot | Establish a working reference before attempting export or optimization. |
| Debugging | Rerun and timestamped recordings | Replay the same scene against different models without moving hardware. |

AI coding tools can help generate adapters, tests and refactors. Verify the parts the compiler cannot check, especially calibration, units, timestamps, GPU buffer lifetimes, synchronization and physical behavior. Keep unsafe code inside small reviewed modules.

### How the pieces communicate

1. Capture synchronized color and depth, camera intrinsics, calibration version and robot pose at capture time. If using an OAK camera with onboard stereo, use its depth output first.
2. Detect or segment the target. Reject unreliable depth. Transform coordinates from camera to robot to map. Represent each frame with a separate Rust type.
3. Store each track’s ID, class, optional confirmed name, position, uncertainty, observation time and evidence. A tracker ID is temporary. Keep family data local and deletable. Start with named toys.
4. Convert speech into a sequence of skills such as find, navigate, grasp, inspect and place. Each skill reports success, failure or uncertainty. Reobserve before acting on stale information.
5. Keep high-bandwidth images close to inference. Pass compact observations to Rust and use ROS 2 actions for longer tasks, including cancellation. Record raw frames selectively for debugging.

## Jetson deployment decisions

Assume the [Orin Nano Super Developer Kit](https://www.nvidia.com/en-us/autonomous-machines/embedded-systems/jetson-orin/nano-super-developer-kit/) with 8 GB until the exact module is confirmed. CPU and GPU share physical DRAM. Copies and synchronization can still cost time. Measure them before investing in zero-copy integration. See [CUDA for Tegra](https://docs.nvidia.com/cuda/archive/13.4.3/pdf/CUDA-For-Tegra-AppNote.pdf).

Pin a compatible JetPack, CUDA, TensorRT, ROS 2 and ARM64 dependency set after a device smoke test. Record the exact versions with benchmark results. Use the [JetPack archive](https://developer.nvidia.com/embedded/jetpack-archive) and [TensorRT prerequisites](https://docs.nvidia.com/deeplearning/tensorrt/latest/installing-tensorrt/prerequisites.html). Confirm each model’s export path, numerical agreement and latency independently. Keep a Python reference available if a policy cannot run efficiently in TensorRT.

### Working memory budget

**All-onboard comparison.** With the 3090 available, move the language model and speech to the server first. That removes 2,400 MB from the provisional local allocations. Keep the VLA on the server during replay experiments as well, freeing a further nominal 1,500 MB. Measure the resulting baseline before committing the headroom.

These figures preserve the initial design exercise. They are **unmeasured targets**, not evidence that all models will fit.

| Allocation | Target MB |
|---|---:|
| Headless OS and services | 1,200 |
| Rust runtime and world model | 300 |
| Camera and depth buffers | 400 |
| Detection | 500 |
| Visual embeddings | 400 |
| Speech recognition | 400 |
| Small vision-language-action policy | 1,500 |
| Quantized language model | 2,000 |
| Runtime overhead and headroom | 1,300 |
| **Total** | **8,000** |

Measure peak system memory during overlapping workloads, including model loading, inference workspaces and language model caches. Prioritize perception and control. Schedule speech, reasoning and manipulation as needed. Compare cold starts against keeping models resident.

If memory is tight, try a smaller model or move complex reasoning to a home GPU server. Keep essential control local and test loss of connectivity. Consider Orin NX 16 GB if fully onboard operation matters and measurements justify the upgrade.

## First Rust and CUDA lab

**Question to answer:** Can I turn a depth image into a 3D point cloud, prove the geometry is right, and identify when GPU acceleration pays off? Start on the 3090 with generated data. The only hardware dependency for the GPU portion is a working CUDA environment. The CPU reference can run anywhere.

### 1. Generate a tiny world

Imagine a flat wall two metres in front of the lens. A depth image stores the optical-axis depth of each pixel in metres. For this exercise the image is rectified, tightly packed and has no distortion. The camera looks along positive Z, with X right and Y down. Use the intrinsics of the depth image, especially after aligning, cropping or resizing.

For pixel (u, v) at depth z, the pinhole equations are **x = (u − cx) z / fx** and **y = (v − cy) z / fy**. A camera reporting radial range needs a different conversion. Convert millimetres to metres exactly once.

Use a 640 × 480 image with fx = fy = 500 pixels, cx = 320 and cy = 240. Fill it with 2.0, then add a patch at 1.0 and a few invalid pixels. Keep the following test points outside the patch.

| Pixel | Depth | Expected XYZ in metres |
|---|---:|---|
| (320, 240) | 2 | (0, 0, 2) |
| (420, 240) | 2 | (0.4, 0, 2) |
| (320, 190) | 2 | (0, −0.2, 2) |
| (420, 240) in a second frame | 1 | (0.2, 0, 1) |
| Any | Zero, negative, infinity or NaN | Invalid |

### 2. Write the reference in Rust

The fourth component is a validity flag. A flat four-float layout keeps the CPU and GPU representations easy to compare.

```rust
struct Intrinsics { fx: f32, fy: f32, cx: f32, cy: f32 }

fn project(u: usize, v: usize, z: f32, k: &Intrinsics) -> [f32; 4] {
    if !z.is_finite() || z <= 0.0 {
        return [0.0; 4];
    }
    [(u as f32 - k.cx) * z / k.fx,
     (v as f32 - k.cy) * z / k.fy, z, 1.0]
}
```

Validate finite intrinsics and positive focal lengths once per calibration. Enumerate the depth slice with u = index % width and v = index / width. Save this implementation as the correctness test even if the GPU later handles every frame.

### 3. Give each CUDA thread one pixel

```cpp
#include <math.h>
extern "C" __global__
void depth_to_points(const float* depth, float* out,
                     int width, int height,
                     float fx, float fy, float cx, float cy) {
    int u = blockIdx.x * blockDim.x + threadIdx.x;
    int v = blockIdx.y * blockDim.y + threadIdx.y;
    if (u >= width || v >= height) return;
    int i = v * width + u;
    float z = depth[i];
    float* p = out + 4 * i;
    if (!isfinite(z) || z <= 0.0f) {
        p[0] = p[1] = p[2] = p[3] = 0.0f;
        return;
    }
    p[0] = (u - cx) * z / fx;
    p[1] = (v - cy) * z / fy;
    p[2] = z;
    p[3] = 1.0f;
}
```

A 16 × 16 block contains 256 threads. At 640 × 480, launch a grid of 40 × 30 blocks. Also test 641 × 481, which needs 41 × 31 blocks. The last block on each axis will contain threads outside the image. That is what the early return protects.

### 4. Launch it from Rust

The kernel is CUDA C++. Rust owns compilation, buffers and execution. Use [cudarc’s driver examples](https://docs.rs/cudarc/latest/cudarc/driver/) and match the crate features to the installed toolkit. The following is a wiring sketch, intended for a function returning a Result. It assumes a validated depth slice, positive i32 dimensions and the intrinsics above. It has not been compiled or benchmarked.

```rust
use cudarc::driver::{CudaContext, LaunchConfig, PushKernelArg};
use cudarc::nvrtc::compile_ptx;

let ctx = CudaContext::new(0)?;
let stream = ctx.default_stream();
let ptx = compile_ptx(include_str!("depth.cu"))?;
let module = ctx.load_module(ptx)?;
let kernel = module.load_function("depth_to_points")?;
let input = stream.clone_htod(depth)?;
let mut output = stream.alloc_zeros::<f32>(4 * depth.len())?;
let cfg = LaunchConfig {
    grid_dim: ((width as u32).div_ceil(16), (height as u32).div_ceil(16), 1),
    block_dim: (16, 16, 1),
    shared_mem_bytes: 0,
};
let mut args = stream.launch_builder(&kernel);
args.arg(&input).arg(&mut output).arg(&width).arg(&height)
    .arg(&k.fx).arg(&k.fy).arg(&k.cx).arg(&k.cy);
unsafe { args.launch(cfg)?; }
let points = stream.clone_dtoh(&output)?;
```

Before launch, require width × height to equal the input length using checked arithmetic. Limit the pixel count to i32::MAX / 4 for this kernel’s signed indexing. Verify argument order, allocation size and types. The compiler cannot check the CUDA signature across this boundary. In the live version, compile once, reuse buffers and wait for GPU completion before another frame reuses them.

### 5. Find out what actually got faster

Run both paths in release mode. Verify every validity flag exactly and valid coordinates within 0.00001 m on the synthetic scene. That tolerance checks arithmetic agreement, not camera accuracy. Warm up the GPU, then collect at least 100 frames per configuration. Use CUDA events for GPU work and a host timer around the synchronized end-to-end operation. Record cold startup separately.

| Path | 3090 median / p95 | Nano median / p95 | What it measures |
|---|---|---|---|
| Rust CPU reference | Pending | Pending | Baseline |
| CUDA kernel with resident buffers | Pending | Pending | Projection cost |
| Upload, project, read all points | Pending | Pending | End-to-end cost |
| Project and reduce to object position on GPU | Pending | Pending | Value of avoiding a full readback |

At 1280 × 720, each pixel reads 4 bytes and writes 16 bytes. That is about 18.4 MB of buffer traffic per frame for very little arithmetic. A 3090 can finish the projection quickly and still lose to the CPU once the application copies every point back. On the Nano, shared physical memory changes the costs. Run all four tests on both devices.

**The next experiment is more useful to the robot.** Given a segmentation mask, reject invalid samples and estimate the toy’s visible surface position from the remaining points. Compare a robust median with the depth at the box center, which can land in empty space inside a curved banana. Keep the CPU reference for this operation too. A surface estimate still needs a grasp planner to choose a contact pose.

### 6. Move the experiment to the Jetson

The [NVIDIA compute capability table](https://developer.nvidia.com/cuda/gpus) lists the RTX 3090 at 8.6 and Orin Nano at 8.7. Share source, test vectors and expected results. Build the Rust executable for the target CPU and compile the kernel for the appropriate GPU. For model inference, rebuild and validate TensorRT engines on the target using compatible exported models. Check [TensorRT portability constraints](https://docs.nvidia.com/deeplearning/tensorrt/latest/getting-started/support-matrix.html).

## From a planner to a learned manipulation policy

A visual-language planner can select “pick t9.” A vision-language-action policy consumes camera observations, joint state and an instruction and predicts a sequence of actions. The second job is much more sensitive to delay. Treat them as separate experiments.

1. **Record on the robot.** Capture front and wrist images, joint positions and commands, gripper state, instruction and timestamps from the same episode. Keep camera order, units and joint order explicit. Record failed attempts separately for evaluation.
2. **Train on the 3090.** Begin with a deterministic pick-and-place baseline. Compare ACT or SmolVLA on the same held-out placements. Start with a small batch, log peak VRAM and adjust precision or freeze layers if needed. A 24 GB card does not guarantee every fine-tuning recipe will fit.
3. **Run a remote policy in replay.** The [LeRobot remote inference documentation](https://huggingface.co/docs/lerobot/main/remote_inference) gives a starting point for a client and server. Compare predicted actions against recorded demonstrations and measure observation age. Recorded frames cannot show how the scene would have reacted to a different action.
4. **Test closed-loop behavior in simulation.** Inject network delay and dropped observations. At a hypothetical 20 actions per second, a 10-action chunk covers 500 ms. A reply delayed by 300 ms has used six control intervals. Test expiry and rejection before considering physical motion.
5. **Choose deployment by evidence.** Prefer a local policy if it meets the latency and memory budget. Otherwise keep high-level interpretation on the 3090 and use local scripted manipulation while investigating a smaller policy. Evaluate full task success, retries and safe aborts in supervised trials.

## First three work sessions

| Session | What to build | Stop when |
|---|---|---|
| 1 · Server only | Rust reference and CUDA kernel on synthetic depth | The odd-sized image passes and you can explain the timing difference between kernel and round trip. |
| 2 · Server plus simulated robot | Run a Rust client and a Python planner as separate processes. Begin with canned replies, then substitute a vision model on the 3090. | Delayed, duplicated and fabricated replies cannot cause a simulated pick. |
| 3 · Recorded or live camera | Add object tracks, one voice question and a Rerun timeline. | You can rewind a wrong answer and isolate perception, timing, memory or reference selection as the cause. |

## Build order and acceptance tests

| Stage | Experiment | Evidence to collect |
|---|---|---|
| 1. Robot eyes | Stationary stereo camera, mug and toy banana at measured distances | Compare estimates with a tape measure. Log depth errors, dropped frames, peak RAM and median and 95th-percentile capture-to-observation latency. |
| 2. Memory | Move, hide and reintroduce the toy. Add a similar toy. | Replay shows when the robot saw each object, when it lost track and when it needed clarification. |
| 3. Voice | Ask which object is closer and where the missing one was last seen. | Answers use measured positions and clearly distinguish past observations. |
| 4. Manipulation | Teleoperate a fixed arm with a wrist camera. Record synchronized images, joint state, gripper and actions. | Compare a scripted baseline with a fine-tuned policy on unseen layouts. Count grasp, transport and placement failures separately. |
| 5. Mobility | Map a controlled area, then combine navigation with basket delivery. | Verify cancellation, blocked paths, stale sensors, dropped network and emergency stops in isolation before combined trials. |

Start with [SmolVLA](https://huggingface.co/docs/lerobot/main/smolvla) as a candidate for tabletop manipulation. LeRobot suggests roughly 50 demonstrations as a starting point for a simple task. Vary object pose, lighting and background and reserve separate evaluation scenes. Running a full policy on the Nano remains an experiment. Other candidates from the discussion include ACT, Diffusion Policy, OpenVLA, π₀ and GR00T.

## Reference shelf

- **Hardware** — [LeKiwi mobile manipulator](https://huggingface.co/docs/lerobot/lekiwi), SO-101 arm, wrist camera and [Luxonis stereo spatial tracking](https://docs.luxonis.com/software-v3/depthai/examples/object_tracker/object_tracker). Check minimum depth range, arm reach, payload and stability before buying. Consider LiDAR for navigation.
- **Interoperability** — [ROS 2 Rust client](https://github.com/ros2-rust/ros2_rust), [MoveIt actions and services](https://moveit.picknik.ai/main/doc/concepts/move_group.html), [DepthAI C++ and Python APIs](https://docs.luxonis.com/software-v3/depthai), [CXX](https://cxx.rs/).
- **GPU and inference** — [cudarc](https://docs.rs/crate/cudarc/latest), [ONNX Runtime Rust bindings](https://github.com/pykeio/ort). Explore [Candle](https://github.com/huggingface/candle), [Burn](https://github.com/tracel-ai/burn) or [CubeCL](https://github.com/tracel-ai/cubecl) if native Rust ML becomes a learning goal.
- **Rust runtime** — Tokio for coordination, nalgebra for transforms, rusqlite for persistence, tracing for diagnostics and [Rerun](https://rerun.io/) for visual inspection.

## Open decisions

- Which Jetson module and camera will be used, and what OS and NVIDIA driver are on the 3090 server?
- Must every command work offline, or can a home server handle complex reasoning?
- What are the required working distances, object sizes, payload and acceptable response times?
- Which components can remain resident together under sustained load?

The first hardware milestone is a replayable recording and benchmark from stage 1. Use it to decide where GPU optimization and hardware spending will help.
