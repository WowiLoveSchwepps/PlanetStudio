//! Vitesses des acteurs pour le flou de mouvement (voir `post::MOTION_SHADER`).
//!
//! Comme dans le jeu, le décor tire sa vitesse de la caméra seule (sa profondeur reprojetée dans
//! l'image précédente) ; les acteurs écrivent la leur, os par os : chaque sommet est placé avec les
//! os de l'image courante et avec ceux du début de la pose (`DrawItem::prev_skin`), sous la caméra
//! de chacun des deux instants. Leur écart à l'écran est la vitesse du pixel (uv pendant la pose).
//! Une caméra qui suit un acteur le laisse donc net, le décor défilant derrière lui.
//!
//! La passe dessine les acteurs opaques, testés contre la profondeur de la scène sans l'écrire,
//! dans une image `post::VELOCITY_FORMAT` (alpha : 1 sur l'acteur), multiéchantillonnée comme la
//! scène puis résolue : un pixel du bord garde la part de l'acteur dans son alpha.

use std::collections::HashMap;

use eframe::wgpu;
use eframe::wgpu::util::DeviceExt;
use glam::Mat4;

use crate::post::VELOCITY_FORMAT;

const SHADER: &str = r#"
struct VelU {
    view_proj: mat4x4<f32>,
    // caméra au début de la pose
    prev_vp: mat4x4<f32>,
};
// os du début de la pose (même ordre que ceux de l'image)
@group(0) @binding(0) var<storage, read> prev_bones: array<mat4x4<f32>>;
@group(0) @binding(1) var<uniform> vu: VelU;
@group(1) @binding(0) var<storage, read> bones: array<mat4x4<f32>>;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) cur: vec4<f32>,
    @location(1) prev: vec4<f32>,
};

@vertex
fn vs_vel(v: VIn) -> VOut {
    let m = bones[v.joints.x] * v.weights.x
          + bones[v.joints.y] * v.weights.y
          + bones[v.joints.z] * v.weights.z
          + bones[v.joints.w] * v.weights.w;
    let pm = prev_bones[v.joints.x] * v.weights.x
           + prev_bones[v.joints.y] * v.weights.y
           + prev_bones[v.joints.z] * v.weights.z
           + prev_bones[v.joints.w] * v.weights.w;
    var o: VOut;
    o.clip = vu.view_proj * (m * vec4<f32>(v.pos, 1.0));
    o.cur = o.clip;
    o.prev = vu.prev_vp * (pm * vec4<f32>(v.pos, 1.0));
    return o;
}

@fragment
fn fs_vel(i: VOut) -> @location(0) vec4<f32> {
    let cur = i.cur.xy / i.cur.w;
    let prev = i.prev.xy / max(i.prev.w, 1e-6);
    return vec4<f32>((cur - prev) * vec2<f32>(0.5, -0.5), 0.0, 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct VelUniform {
    view_proj: [[f32; 4]; 4],
    prev_vp: [[f32; 4]; 4],
}

/// Os du début de la pose d'un acteur.
struct PrevBones {
    buf: wgpu::Buffer,
    cap: usize,
    bind: wgpu::BindGroup,
}

pub struct Velocity {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    module: wgpu::ShaderModule,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    prev: HashMap<u64, PrevBones>,
}

impl Velocity {
    /// `actor_layout` : celle des os et de l'uniforme des acteurs (groupe 1, os de l'image).
    pub fn new(device: &wgpu::Device, actor_layout: &wgpu::BindGroupLayout, samples: u32) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vitesses"),
            entries: &[
                entry(0, wgpu::BufferBindingType::Storage { read_only: true }),
                entry(1, wgpu::BufferBindingType::Uniform),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("vitesses"),
            bind_group_layouts: &[&layout, actor_layout],
            push_constant_ranges: &[],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vitesses"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = Self::pipeline(device, &pipeline_layout, &module, samples);
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("vitesses"),
            contents: bytemuck::bytes_of(&VelUniform { view_proj: Mat4::IDENTITY.to_cols_array_2d(), prev_vp: Mat4::IDENTITY.to_cols_array_2d() }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        Self { layout, pipeline_layout, module, pipeline, uniform, prev: HashMap::new() }
    }

    fn pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, module: &wgpu::ShaderModule, samples: u32) -> wgpu::RenderPipeline {
        let attrs = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint32x4, 4 => Float32x4, 5 => Float32x4,
            6 => Float32x2, 7 => Float32x2, 8 => Float32x4
        ];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vitesses"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_vel"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<forgelight::Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attrs,
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_vel"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: VELOCITY_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            // profondeur inversée : la surface visible de l'acteur passe (même calcul que la scène,
            // à l'arrondi près : léger décalage vers l'œil)
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 8, slope_scale: 1.0, clamp: 0.0 },
            }),
            multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
            multiview: None,
            cache: None,
        })
    }

    pub fn set_samples(&mut self, device: &wgpu::Device, samples: u32) {
        self.pipeline = Self::pipeline(device, &self.pipeline_layout, &self.module, samples);
    }

    pub fn pipeline_ref(&self) -> &wgpu::RenderPipeline {
        &self.pipeline
    }

    /// Caméra de l'image et du début de la pose.
    pub fn set_camera(&self, queue: &wgpu::Queue, view_proj: Mat4, prev_vp: Mat4) {
        let u = VelUniform { view_proj: view_proj.to_cols_array_2d(), prev_vp: prev_vp.to_cols_array_2d() };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    /// Os du début de la pose de l'acteur `id` : `prev`, ou ceux de l'image (`skin`) s'il n'en a
    /// pas d'autres (même nombre exigé).
    pub fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: u64, skin: &[Mat4], prev: &[Mat4]) {
        let src = if prev.len() == skin.len() { prev } else { skin };
        let mats: Vec<[[f32; 4]; 4]> =
            if src.is_empty() { vec![Mat4::IDENTITY.to_cols_array_2d()] } else { src.iter().map(|m| m.to_cols_array_2d()).collect() };
        if self.prev.get(&id).is_none_or(|p| p.cap < mats.len()) {
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("os_precedents"),
                size: (mats.len() * 64) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("vitesses"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: self.uniform.as_entire_binding() },
                ],
            });
            self.prev.insert(id, PrevBones { buf, cap: mats.len(), bind });
        }
        queue.write_buffer(&self.prev[&id].buf, 0, bytemuck::cast_slice(&mats));
    }

    pub fn bind(&self, id: u64) -> Option<&wgpu::BindGroup> {
        self.prev.get(&id).map(|p| &p.bind)
    }
}
