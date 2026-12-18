//! A cube drawn with wgpu into the live view's target: six faces in the theme's series hues,
//! one light, a depth buffer of its own; turned by the camera the page moves.

use trellis::egui::live::gpu::FORMAT;
use trellis::egui::live::gpu::egui_wgpu::wgpu;

/// The shader, in WGSL.
const SHADER: &str = include_str!("cube.wgsl");
/// The depth buffer's format.
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Floats a vertex: its position, normal and colour.
const FLOATS: usize = 9;
/// Vertices: two triangles a face.
const VERTICES: usize = 36;
/// The uniforms' bytes: two 4 × 4 matrices.
const UNIFORM_BYTES: u64 = 128;

/// A 4 × 4 matrix, column by column (as WGSL reads it).
type Matrix = [[f32; 4]; 4];

/// Where the camera looks from: turned about the vertical and across, at a distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The turn about the vertical, in radians.
    pub yaw: f32,
    /// The tilt, in radians, held short of straight up or down.
    pub pitch: f32,
    /// The distance from the cube's centre.
    pub distance: f32,
}

impl Default for Camera {
    /// Three faces in view.
    fn default() -> Self {
        Self { yaw: 0.6, pitch: 0.45, distance: 6.0 }
    }
}

impl Camera {
    /// Turned by a drag of `delta` points and moved by a scroll of `scroll` points; whether it
    /// moved.
    pub fn moved(&mut self, delta: egui::Vec2, scroll: f32) -> bool {
        let before = *self;
        self.yaw += delta.x * 0.01;
        self.pitch = (self.pitch + delta.y * 0.01).clamp(-1.4, 1.4);
        self.distance = (self.distance - scroll * 0.005).clamp(3.5, 12.0);
        *self != before
    }
}

/// The cube's pipeline, buffers, and depth buffer at the last size drawn.
pub struct Cube {
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    depth: Option<(wgpu::TextureView, [u32; 2])>,
}

impl Cube {
    /// The cube's pipeline and buffers on `device`, drawing into the live view's [`FORMAT`].
    pub fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gallery-cube"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gallery-cube-uniforms"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gallery-cube-vertices"),
            size: (VERTICES * FLOATS * 4) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gallery-cube"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gallery-cube"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let pipeline = pipeline(device, &module, &layout);
        Self { pipeline, vertices, uniforms, bind_group, depth: None }
    }

    /// The cube seen from `camera`, its faces in `faces` (sRGB-encoded) on `ground`, drawn
    /// into `target` of `size` pixels and submitted to `queue`.
    pub fn render(&mut self, frame: Target<'_>, camera: Camera, faces: [[f32; 3]; 6], ground: wgpu::Color) {
        let Target { device, queue, view, size } = frame;
        let depth = self.depth(device, size);
        queue.write_buffer(&self.vertices, 0, &bytes(&vertices(faces)));
        let aspect = size[0] as f32 / size[1].max(1) as f32;
        let model = multiply(&rotate_x(camera.pitch), &rotate_y(camera.yaw));
        let view_matrix = translate_z(-camera.distance);
        let mvp = multiply(&perspective(0.7, aspect, 0.1, 50.0), &multiply(&view_matrix, &model));
        let uniforms: Vec<f32> = mvp.iter().chain(model.iter()).flatten().copied().collect();
        queue.write_buffer(&self.uniforms, 0, &bytes(&uniforms));
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("gallery-cube") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gallery-cube"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(ground), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.draw(0..VERTICES as u32, 0..1);
        }
        queue.submit([encoder.finish()]);
    }

    /// The depth buffer at `size`, made again when the size changed.
    fn depth(&mut self, device: &wgpu::Device, size: [u32; 2]) -> wgpu::TextureView {
        if let Some((view, made)) = &self.depth
            && *made == size
        {
            return view.clone();
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gallery-cube-depth"),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.depth = Some((view.clone(), size));
        view
    }
}

/// Where a frame of the cube goes: the device and queue, the target and its size.
pub struct Target<'a> {
    /// The device.
    pub device: &'a wgpu::Device,
    /// Its queue.
    pub queue: &'a wgpu::Queue,
    /// The live view's target.
    pub view: &'a wgpu::TextureView,
    /// Its size in pixels.
    pub size: [u32; 2],
}

/// The cube's render pipeline: one vertex buffer, the uniforms, depth tested, no culling (the
/// depth buffer hides the far faces).
fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("gallery-cube"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("gallery-cube"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: (FLOATS * 4) as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// The 36 vertices of a cube two units across, each face's two triangles in its colour.
fn vertices(faces: [[f32; 3]; 6]) -> Vec<f32> {
    // Each face: its normal, and two axes across it whose cross product is the normal.
    const AXES: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ];
    const CORNERS: [(f32, f32); 6] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let mut out = Vec::with_capacity(VERTICES * FLOATS);
    for ((normal, across, up), colour) in AXES.iter().zip(faces) {
        for (a, b) in CORNERS {
            let position: [f32; 3] = std::array::from_fn(|i| normal[i] + a * across[i] + b * up[i]);
            out.extend(position.iter().chain(normal).chain(&colour));
        }
    }
    out
}

/// `values` as bytes in the machine's order (what the GPU reads).
fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_ne_bytes()).collect()
}

/// `a` × `b`.
fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|column| std::array::from_fn(|row| (0..4).map(|k| a[k][row] * b[column][k]).sum()))
}

/// A turn of `angle` about the vertical.
fn rotate_y(angle: f32) -> Matrix {
    let (sin, cos) = angle.sin_cos();
    [[cos, 0.0, -sin, 0.0], [0.0, 1.0, 0.0, 0.0], [sin, 0.0, cos, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

/// A tilt of `angle` about the horizontal.
fn rotate_x(angle: f32) -> Matrix {
    let (sin, cos) = angle.sin_cos();
    [[1.0, 0.0, 0.0, 0.0], [0.0, cos, sin, 0.0], [0.0, -sin, cos, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

/// A move of `z` along the view's depth.
fn translate_z(z: f32) -> Matrix {
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, z, 1.0]]
}

/// A right-handed perspective of `fov` radians high, depth from 0 at `near` to 1 at `far`
/// (wgpu's clip space).
fn perspective(fov: f32, aspect: f32, near: f32, far: f32) -> Matrix {
    let f = 1.0 / (fov / 2.0).tan();
    let depth = far / (near - far);
    [[f / aspect, 0.0, 0.0, 0.0], [0.0, f, 0.0, 0.0], [0.0, 0.0, depth, -1.0], [0.0, 0.0, near * depth, 0.0]]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The matrices: the identity leaves a point, the projection puts the near plane at depth
    /// 0 and the far at 1; each face's corners lie on its side of the cube.
    #[test]
    fn the_cube_and_its_matrices_are_where_they_should_be() {
        let identity = translate_z(0.0);
        assert_eq!(multiply(&identity, &rotate_y(0.0)), identity);
        let project = |m: &Matrix, z: f32| {
            let clip: [f32; 4] = std::array::from_fn(|row| m[2][row] * z + m[3][row]);
            clip[2] / clip[3]
        };
        let lens = perspective(0.8, 1.5, 0.1, 50.0);
        assert!(project(&lens, -0.1).abs() < 1e-5 && (project(&lens, -50.0) - 1.0).abs() < 1e-5);
        let cube = vertices([[0.5; 3]; 6]);
        assert_eq!(cube.len(), VERTICES * FLOATS);
        for vertex in cube.chunks(FLOATS) {
            let (position, normal) = (&vertex[0..3], &vertex[3..6]);
            let on_face = (0..3).filter(|&i| normal[i] != 0.0).all(|i| position[i] == normal[i]);
            assert!(on_face, "{vertex:?}");
        }
    }
}
