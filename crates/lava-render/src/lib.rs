pub mod camera;
pub mod geometry;
use bytemuck::{Pod, Zeroable};
pub use camera::Camera;
use glam::Vec3;
use lava_core::{Project, effects};
use std::collections::BTreeSet;
use wgpu::util::DeviceExt;

const LINE_ATTRIBUTES: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x4,2=>Float32x2];
const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x4,2=>Float32];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    color: [f32; 4],
    uv: [f32; 2],
}
fn vertex(p: Vec3, color: [f32; 4]) -> Vertex {
    Vertex {
        position: p.to_array(),
        color,
        uv: [-1.0; 2],
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    position: [f32; 3],
    color: [f32; 4],
    size: f32,
}

pub struct Renderer {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    depth: wgpu::TextureView,
    size: [u32; 2],
    lines: wgpu::RenderPipeline,
    particles: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    capacity: u64,
    pub particle_count: usize,
    pub upload_bytes: usize,
    instances_buffer: wgpu::Buffer,
    line_vertices: Vec<Vertex>,
    points: Vec<effects::Particle>,
    instances: Vec<Instance>,
}

impl Renderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("scene.wgsl"));
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Camera"),
            contents: bytemuck::cast_slice(&[0_f32; 24]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Camera layout"),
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
            label: Some("Camera"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Scene"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let make_pipeline = |topology, write_depth, instanced| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Studio scene"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(if instanced { "vs_particles" } else { "vs_main" }),
                    compilation_options: Default::default(),
                    buffers: &[if instanced {
                        wgpu::VertexBufferLayout {
                            array_stride: size_of::<Instance>() as u64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &INSTANCE_ATTRIBUTES,
                        }
                    } else {
                        wgpu::VertexBufferLayout {
                            array_stride: size_of::<Vertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &LINE_ATTRIBUTES,
                        }
                    }],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: write_depth,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let lines = make_pipeline(wgpu::PrimitiveTopology::LineList, true, false);
        let particles = make_pipeline(wgpu::PrimitiveTopology::TriangleList, false, true);
        let (texture, view, depth) = targets(device, [1, 1]);
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Dynamic scene geometry"),
            size: 4096,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instances_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Particle instances"),
            size: (effects::PARTICLE_BUDGET * size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            instances_buffer,
            line_vertices: Vec::with_capacity(4096),
            points: Vec::with_capacity(effects::PARTICLE_BUDGET),
            instances: Vec::with_capacity(effects::PARTICLE_BUDGET),
            upload_bytes: 0,
            texture,
            view,
            depth,
            size: [1, 1],
            lines,
            particles,
            uniform,
            bind_group,
            vertices,
            capacity: 4096,
            particle_count: 0,
        }
    }
    pub fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) -> bool {
        let size = [size[0].clamp(1, 4096), size[1].clamp(1, 4096)];
        if size == self.size {
            return false;
        }
        (self.texture, self.view, self.depth) = targets(device, size);
        self.size = size;
        true
    }
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: &Project,
        camera: &Camera,
        time: f32,
        selected: &BTreeSet<u64>,
    ) {
        let mut v = std::mem::take(&mut self.line_vertices);
        v.clear();
        let mut line = |a, b, c| {
            v.push(vertex(a, c));
            v.push(vertex(b, c));
        };
        for n in -40..=40 {
            let c = if n % 5 == 0 {
                [0.18, 0.21, 0.25, 1.0]
            } else {
                [0.095, 0.115, 0.14, 1.0]
            };
            line(
                Vec3::new(n as f32, 0.0, -40.0),
                Vec3::new(n as f32, 0.0, 40.0),
                c,
            );
            line(
                Vec3::new(-40.0, 0.0, n as f32),
                Vec3::new(40.0, 0.0, n as f32),
                c,
            );
        }
        line(
            Vec3::new(-40.0, 0.01, 0.0),
            Vec3::new(40.0, 0.01, 0.0),
            [0.55, 0.18, 0.20, 1.0],
        );
        line(
            Vec3::new(0.0, 0.01, -40.0),
            Vec3::new(0.0, 0.01, 40.0),
            [0.15, 0.3, 0.6, 1.0],
        );
        for o in &project.objects {
            if !o.enabled {
                continue;
            }
            let color = if selected.contains(&o.id) {
                [1.0, 0.65, 0.26, 1.0]
            } else if o.locked {
                [0.3, 0.32, 0.36, 1.0]
            } else {
                [0.4, 0.48, 0.58, 1.0]
            };
            geometry::wire_segments(o, time, |a, b| line(a, b, color));
        }
        let line_count = v.len() as u32;
        effects::sample_into(project, time, &mut self.points);
        self.particle_count = self.points.len();
        let eye = camera.eye();
        self.points.sort_unstable_by(|a, b| {
            b.position
                .distance_squared(eye)
                .total_cmp(&a.position.distance_squared(eye))
        });
        self.instances.clear();
        self.instances.extend(self.points.iter().map(|p| Instance {
            position: p.position.to_array(),
            color: p.color,
            size: p.size,
        }));
        let instance_bytes = bytemuck::cast_slice(&self.instances);
        if !instance_bytes.is_empty() {
            queue.write_buffer(&self.instances_buffer, 0, instance_bytes);
        }
        self.upload_bytes = v.len() * size_of::<Vertex>() + instance_bytes.len();
        let bytes = bytemuck::cast_slice(&v);
        if bytes.len() as u64 > self.capacity {
            self.capacity = (bytes.len() as u64).next_power_of_two();
            self.vertices = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Scene vertices"),
                size: self.capacity,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&self.vertices, 0, bytes);
        let mut uniform = [0_f32; 24];
        uniform[..16].copy_from_slice(
            &camera
                .matrix(self.size[0] as f32 / self.size[1] as f32)
                .to_cols_array(),
        );
        uniform[16..20].copy_from_slice(&camera.right().extend(0.0).to_array());
        uniform[20..24].copy_from_slice(&camera.up().extend(0.0).to_array());
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&uniform));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Local preview"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Viewport"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.026,
                            g: 0.034,
                            b: 0.045,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_pipeline(&self.lines);
            pass.draw(0..line_count, 0..1);
            pass.set_pipeline(&self.particles);
            pass.set_vertex_buffer(0, self.instances_buffer.slice(..));
            pass.draw(0..6, 0..self.particle_count as u32);
        }
        queue.submit([encoder.finish()]);
        self.line_vertices = v;
    }
}

fn targets(
    device: &wgpu::Device,
    size: [u32; 2],
) -> (wgpu::Texture, wgpu::TextureView, wgpu::TextureView) {
    let extent = wgpu::Extent3d {
        width: size[0],
        height: size[1],
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Studio viewport"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let depth = device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Viewport depth"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default());
    (texture, view, depth)
}
