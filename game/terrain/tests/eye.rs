//! The terrain shader's view vector points at the camera (LLP 1228.003 D1:
//! GGX shading matching `Solids`, whose `lit_eye` finds the camera the same way).
use exact_game_core::math::{Pose, Quat, Vec3};
use exact_game_core::*;
use exact_game_render_core::ViewMath;
use exact_gpu_device::*;
use exact_gpu_wgpu::WgpuDevice;

const SHADER: &str = include_str!("../src/terrain.wgsl");
const POINTS: [Vec3; 3] = [
    Vec3::new(0.0, 0.0, -4.0),
    Vec3::new(-6.0, 0.6, 0.0),
    Vec3::new(8.0, 0.6, -60.0),
];

fn h<K>(i: u32) -> Handle<K> {
    Handle::new(i, 1)
}

/// `terr_toward_eye` at each of `POINTS`, run on the GPU under `matrix`.
fn toward_eye(matrix: &[f32; 16]) -> Vec<Vec3> {
    let start = SHADER.find("fn terr_det(").expect("terr_det");
    let end = start + SHADER[start..].find("fn terr_hash(").expect("terr_hash");
    let src = format!(
        "struct G {{ view_proj: mat4x4f, }}\nvar<private> exact_globals: G;\n\
         @group(0) @binding(0) var<storage, read_write> io: array<vec4f, 7>;\n{}\n\
         @compute @workgroup_size(1) fn main() {{\n\
           exact_globals.view_proj = mat4x4f(io[0], io[1], io[2], io[3]);\n\
           for (var i = 4u; i < 7u; i++) {{ io[i] = vec4f(terr_toward_eye(io[i].xyz), 0.0); }}\n\
         }}\n",
        &SHADER[start..end]
    );
    let mut init: Vec<u8> = matrix.iter().flat_map(|v| v.to_le_bytes()).collect();
    for p in POINTS {
        init.extend([p.x, p.y, p.z, 1.0].iter().flat_map(|v| v.to_le_bytes()));
    }
    let mut frame = Frame {
        commands: vec![],
        bytes: vec![],
    };
    let mut push = |bytes: &[u8]| {
        let offset = frame.bytes.len() as u32;
        frame.bytes.extend_from_slice(bytes);
        ByteRange {
            offset,
            length: bytes.len() as u32,
        }
    };
    let (wgsl, entry, init) = (push(src.as_bytes()), push(b"main"), push(&init));
    frame.commands = vec![
        Command::CreateBuffer(
            h(0),
            BufferDesc {
                size: 112,
                usage: BufferUsage::STORAGE | BufferUsage::COPY_DST | BufferUsage::COPY_SRC,
            },
        ),
        Command::WriteBuffer {
            buffer: h(0),
            offset: 0,
            bytes: init,
        },
        Command::CreateShaderModule(h(0), wgsl, Capabilities::default()),
        Command::CreateBindGroupLayout(
            h(0),
            vec![BindingLayout {
                binding: 0,
                visibility: Stages::Compute,
                kind: BindingKind::StorageReadWrite,
            }],
        ),
        Command::CreateBindGroup(
            h(0),
            h(0),
            vec![Binding {
                binding: 0,
                resource: BindingResource::Buffer(h(0), 0, 112),
            }],
        ),
        Command::CreatePipelineLayout(h(0), vec![h(0)]),
        Command::CreateComputePipeline(
            h(0),
            ComputePipelineDesc {
                layout: h(0),
                shader: h(0),
                entry,
            },
        ),
        Command::BeginComputePass(ComputePassDesc {
            reads: vec![],
            writes: vec![],
            pass: 1,
        }),
        Command::SetComputePipeline(h(0)),
        Command::SetComputeBindGroup(0, h(0)),
        Command::DispatchWorkgroups(1, 1, 1),
        Command::EndComputePass,
        Command::ReadBuffer {
            buffer: h(0),
            offset: 64,
            size: 48,
            into: 7,
        },
    ];
    let mut dev = pollster::block_on(WgpuDevice::new(Capabilities::default())).expect("wgpu");
    dev.submit(SubmissionId(1), &frame);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        for reply in dev.poll() {
            match reply.body {
                ReplyBody::BufferReadback { id: 7, bytes } => {
                    let f: Vec<f32> = bytes
                        .chunks_exact(4)
                        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                        .collect();
                    return f
                        .chunks_exact(4)
                        .map(|c| Vec3::new(c[0], c[1], c[2]))
                        .collect();
                }
                ReplyBody::Refused(r) => panic!("refused {}: {}", r.command_index, r.reason),
                ReplyBody::Fault { reason, .. } => panic!("fault: {reason}"),
                _ => {}
            }
        }
        assert!(std::time::Instant::now() < deadline, "GPU watchdog");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn the_terrain_view_vector_points_at_the_camera() {
    let at = Vec3::new(3.0, 4.0, 10.0);
    let pitched = Quat::from_axis_angle(Vec3::X, -0.35);
    for (translation, rotation, lens) in [
        (
            Vec3::new(0.0, 2.2, 6.0),
            Quat::IDENTITY,
            Lens::perspective(1.0, 0.2),
        ),
        (at, pitched, Lens::perspective(1.0, 0.1)),
        (at, pitched, Lens::orthographic(20.0)),
    ] {
        let pose = Pose {
            translation,
            rotation,
            ..Pose::IDENTITY
        };
        let orthographic = matches!(lens, Lens::Orthographic { .. });
        let view = ViewMath::of(&Camera::new(pose, lens), [256, 256]);
        for (world, v) in POINTS.into_iter().zip(toward_eye(view.matrix())) {
            // An orthographic camera has no point: the vector is its backward axis.
            let expected = if orthographic {
                rotation.rotate(Vec3::Z)
            } else {
                (translation - world).normalize_or_zero()
            };
            assert!(
                v.dot(expected) > 0.9999,
                "camera at {translation:?}, point {world:?}: {v:?}, expected {expected:?}"
            );
        }
    }
}
