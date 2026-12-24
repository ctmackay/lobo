# Lobo coding checklist

Check off each task after verification. Add the command and a short result here when a milestone is complete. Refresh [project context](../CONTEXT.md) when the next milestone, hardware or design decisions change. The [robot plan](jetson-robot-plan.md) covers the broader design.

## Working today

- [x] Generate two synthetic 640 × 480 Z16 frames with a moving box, a wall and a missing measurement.
- [x] Convert packed depth samples to XYZ and a validity flag in [sequential Rust](../src/lib.rs).
- [x] Inspect one pixel across frames with `cargo run -- 420 240`. The point moves from (0.4, 0, 2) on the wall to (0.2, 0, 1) on the box, in metres.
- [x] Run `cargo test`. Three tests cover the reference pixels, invalid depths and a 641 × 481 frame with a different depth scale.

## Next up — compare CPU point cloud implementations

- [ ] **Build a repeatable benchmark for the existing sequential code.** Use a fixed input, warm up first, exclude frame generation and printing, and consume the output. Document one optimized-build command and report median milliseconds per frame for 640 × 480 and 1280 × 720.
- [ ] Precompute one horizontal ray factor per column and one vertical factor per row. Rebuild them when resolution or calibration changes.
- [ ] Add a Rayon implementation using a reusable thread pool. Preserve pixel order and compare one, two, four and eight workers.
- [ ] Combine Rayon with precomputed rays. Test all variants against the sequential reference on regular and odd sizes. Require identical validity flags and compare XYZ with floating-point tolerance.
- [ ] Record timings here for all four variants, including CPU, thread count and allocation strategy. Keep allocation policy consistent across comparisons. The earlier one-off thread experiment used fresh threads and did not measure Rayon.

## More work without hardware

- [ ] Visualize the cloud in 3D. Rotate the view and verify the box is 1 m in front of the wall.
- [ ] Define Protobuf messages for depth frames with dimensions, calibration, scale, capture time and frame ID. Round-trip a test frame without changing the samples.
- [ ] Connect a synthetic publisher and a Rust processor using Zenoh on localhost. Verify the received frame produces the same cloud as the local input.
- [ ] Simulate a delayed planner reply. Move the target while the planner is thinking and verify the robot rejects a stale pick.

## When hardware is available

- [ ] **D435** — capture and replay real frames. Check stride, scale and intrinsics, then compare points with RealSense SDK deprojection.
- [ ] **RTX 3090** — launch a CUDA kernel from Rust. Verify CPU parity on both 640 × 480 and 641 × 481 frames and measure kernel time separately from total transfer and compute time.
- [ ] **Jetson** — verify ARM64 camera bindings and run the same benchmarks before choosing the onboard implementation.
