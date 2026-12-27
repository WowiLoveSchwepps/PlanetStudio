//! Dessin des effets animés du décor (`fx.wgsl`) : un appel par émetteur, une instance par
//! particule de chaque objet proche de la caméra.

use super::defs::RandomArea;
use super::{Anchor, Ground};
use glam::{Mat4, Quat, Vec3};
use eframe::wgpu;
use std::collections::HashMap;
use eframe::wgpu::util::DeviceExt;

/// Objets d'un effet dessinés au plus (les plus proches de la caméra).
const MAX_ANCHORS: usize = 256;

/// Durée (s) d'un effet lancé au hasard autour de la caméra.
const RANDOM_LIFE: f32 = 4.0;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ViewUniform {
    inv_view_proj: [[f32; 4]; 4],
    wind: [f32; 4],
}

struct GpuEmitter {
    verts: u32,
    count: u32,
    visible: f32,
    /// décale l'image derrière lui (distorsion de chaleur)
    distorts: bool,
    bind: wgpu::BindGroup,
    /// instances à dessiner à cette image : les objets sont rangés du plus loin au plus proche, et
    /// un émetteur ne prend que les plus proches
    range: std::ops::Range<u32>,
}

struct GpuEffect {
    file: String,
    emitters: Vec<GpuEmitter>,
    anchors: Vec<Anchor>,
    buf: wgpu::Buffer,
    /// distance du plus proche objet (ordre de dessin)
    near: f32,
}

/// Ce que l'image demande aux effets.
pub struct View {
    pub eye: Vec3,
    pub view_proj: Mat4,
    /// relèvement du sol du décor depuis son chargement
    pub lift: f32,
    /// temps de la timeline (s)
    pub time: f32,
    /// force et direction (degrés) du vent réglées pour les particules
    pub wind: f32,
    pub wind_dir: f32,
    /// particules d'ambiance affichées : les zones n'ajoutent pas la même neige ou le même sable
    pub ambient: Option<crate::particles::Kind>,
}

/// Débuts des fichiers qu'une particule d'ambiance du studio remplace déjà.
fn covered(k: Option<crate::particles::Kind>) -> &'static [&'static str] {
    match k {
        Some(crate::particles::Kind::Neige) => &["snow_"],
        Some(crate::particles::Kind::Sable) => &["sand", "dust"],
        _ => &[],
    }
}

pub struct FxRenderer {
    layout: wgpu::BindGroupLayout,
    view_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    common: String,
    sampler: wgpu::Sampler,
    view_buf: wgpu::Buffer,
    /// image derrière les effets quand aucun ne la déforme
    no_copy: wgpu::TextureView,
    effects: Vec<GpuEffect>,
    random: Vec<RandomArea>,
    ground: Ground,
    wind: Vec3,
}

fn tex_entry(binding: u32, sample_type: wgpu::TextureSampleType, multisampled: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled },
        count: None,
    }
}

fn buf_entry(binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

impl FxRenderer {
    /// `common` : déclarations communes des shaders de la scène (groupe 0).
    pub fn new(device: &wgpu::Device, globals: &wgpu::BindGroupLayout, common: &str, samples: u32) -> Self {
        use wgpu::{BufferBindingType as B, ShaderStages as S};
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let storage = B::Storage { read_only: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effets"),
            entries: &[
                buf_entry(0, S::VERTEX_FRAGMENT, B::Uniform),
                tex_entry(1, float, false),
                tex_entry(2, float, false),
                buf_entry(3, S::VERTEX, storage),
                tex_entry(4, float, false),
                // particules-maillages : triangles déroulés
                buf_entry(5, S::VERTEX, storage),
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("effets"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let view_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("effets : vue"),
            size: std::mem::size_of::<ViewUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let no_copy = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("effets : sans copie"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::post::HDR_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let (view_layout, pipeline) = Self::build(device, globals, &layout, common, samples);
        Self {
            layout,
            view_layout,
            pipeline,
            common: common.to_string(),
            sampler,
            view_buf,
            no_copy,
            effects: Vec::new(),
            random: Vec::new(),
            ground: Ground::default(),
            wind: Vec3::ZERO,
        }
    }

    /// Le type de la profondeur relue dépend de l'anticrénelage : liaisons, shader et pipeline avec.
    fn build(
        device: &wgpu::Device,
        globals: &wgpu::BindGroupLayout,
        layout: &wgpu::BindGroupLayout,
        common: &str,
        samples: u32,
    ) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
        let ms = samples > 1;
        let view_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effets : vue"),
            entries: &[
                tex_entry(0, wgpu::TextureSampleType::Float { filterable: true }, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                tex_entry(2, wgpu::TextureSampleType::Depth, ms),
                buf_entry(3, wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform),
            ],
        });
        let depth = if ms { "texture_depth_multisampled_2d" } else { "texture_depth_2d" };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("effets"),
            source: wgpu::ShaderSource::Wgsl(format!("{common}\n{}", include_str!("fx.wgsl").replace("__DEPTH_TYPE__", depth)).into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("effets"),
            bind_group_layouts: &[globals, layout, &view_layout],
            push_constant_ranges: &[],
        });
        let pipeline = crate::render::Renderer::particle_pipeline(device, &shader, &pl, samples, ["vs_fx", "fs_fx"]);
        (view_layout, pipeline)
    }

    pub fn set_samples(&mut self, device: &wgpu::Device, globals: &wgpu::BindGroupLayout, samples: u32) {
        (self.view_layout, self.pipeline) = Self::build(device, globals, &self.layout, &self.common, samples);
    }

    pub fn clear(&mut self) {
        self.effects.clear();
        self.random.clear();
    }

    /// Remplace les effets par ceux d'un décor. `textures` : (nom en minuscules, données) → vue ;
    /// `white` : texture blanche, à la place de celles qui manquent.
    pub fn set(
        &mut self,
        device: &wgpu::Device,
        fx: &super::Effects,
        textures: &HashMap<(String, bool), wgpu::TextureView>,
        white: &wgpu::TextureView,
    ) {
        self.random = fx.random.clone();
        self.ground = fx.ground.clone();
        self.wind = Vec3::from(fx.wind);
        self.effects = fx
            .files
            .iter()
            .map(|f| {
                let buf = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("effet : objets"),
                    size: (MAX_ANCHORS * std::mem::size_of::<Anchor>()) as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let emitters = f
                    .emitters
                    .iter()
                    .map(|e| {
                        let view = |n: Option<&String>, data: bool| {
                            n.and_then(|n| textures.get(&(n.to_ascii_lowercase(), data))).unwrap_or(white)
                        };
                        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("émetteur"),
                            contents: bytemuck::bytes_of(&e.u),
                            usage: wgpu::BufferUsages::UNIFORM,
                        });
                        let none = [[0.0f32; 8]];
                        let mesh = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("émetteur : maillage"),
                            contents: bytemuck::cast_slice(if e.mesh_verts.is_empty() { &none } else { &e.mesh_verts[..] }),
                            usage: wgpu::BufferUsages::STORAGE,
                        });
                        let tex = |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
                        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("émetteur"),
                            layout: &self.layout,
                            entries: &[
                                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                                tex(1, view(Some(&e.color_tex), false)),
                                tex(2, view(e.bump_tex.as_ref(), true)),
                                wgpu::BindGroupEntry { binding: 3, resource: buf.as_entire_binding() },
                                tex(4, view(e.mask_tex.as_ref(), true)),
                                wgpu::BindGroupEntry { binding: 5, resource: mesh.as_entire_binding() },
                            ],
                        });
                        GpuEmitter {
                            verts: e.verts.max(3),
                            count: e.count.max(1),
                            visible: e.visible,
                            distorts: e.u.fx4[0] > 0.0,
                            bind,
                            range: 0..0,
                        }
                    })
                    .collect();
                GpuEffect { file: f.file.clone(), emitters, anchors: f.anchors.clone(), buf, near: f32::MAX }
            })
            .collect();
    }

    /// Place les effets joués une seule fois (tirs) de l'image : fichier → repères (voir
    /// [`super::once`]).
    pub fn place(&mut self, at: &HashMap<String, Vec<Anchor>>) {
        for fx in &mut self.effects {
            fx.anchors.clear();
            if let Some(a) = at.get(&fx.file) {
                fx.anchors.extend_from_slice(a);
            }
        }
    }

    /// Choisit les objets proches de la caméra et les envoie au GPU. Rend (quelque chose à
    /// dessiner, une copie de la scène est nécessaire).
    pub fn prepare(&mut self, queue: &wgpu::Queue, v: &View) -> (bool, bool) {
        if self.effects.is_empty() {
            return (false, false);
        }
        let up = Vec3::Y * v.lift;
        let mut around: HashMap<&str, Vec<Anchor>> = HashMap::new();
        let skip = covered(v.ambient);
        for (i, a) in self.random.iter().enumerate() {
            let shown = |f: &str| !skip.iter().any(|s| f.starts_with(s));
            if !a.effects.iter().any(|(f, _)| shown(f)) {
                continue;
            }
            for (m, seed) in random_places(i as u32, a, &self.ground, v.eye - up, v.time) {
                for (file, local) in a.effects.iter().filter(|(f, _)| shown(f)) {
                    around.entry(file).or_default().push(super::anchor(m * *local, seed));
                }
            }
        }
        let (mut any, mut copy) = (false, false);
        for fx in &mut self.effects {
            let dynamic = around.remove(fx.file.as_str()).unwrap_or_default();
            let reach = fx.emitters.iter().map(|e| e.visible).fold(0.0f32, f32::max);
            // (distance ramenée à l'échelle de l'objet : un effet agrandi se voit de plus loin)
            let mut near: Vec<(f32, Anchor)> = fx
                .anchors
                .iter()
                .chain(&dynamic)
                .filter_map(|a| {
                    let p = Vec3::new(a[3][0], a[3][1] + v.lift, a[3][2]);
                    let scale = Vec3::new(a[0][0], a[0][1], a[0][2]).length().max(1.0);
                    // projectile : au plus près de son trajet (sa traînée reste derrière lui)
                    let path = if a[2][3] > 0.0 {
                        Vec3::new(a[2][0], a[2][1], a[2][2]).normalize_or_zero() * a[3][3] * a[1][3]
                    } else {
                        Vec3::ZERO
                    };
                    let along = ((v.eye - p).dot(path) / path.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    let d = (p + path * along).distance(v.eye) / scale;
                    let mut a = *a;
                    a[3][1] = p.y;
                    (d <= reach + 20.0).then_some((d, a))
                })
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            near.truncate(MAX_ANCHORS);
            // du plus loin au plus proche : les fumées se recouvrent dans le bon ordre
            near.reverse();
            fx.near = near.last().map_or(f32::MAX, |n| n.0);
            let total = near.len() as u32;
            for e in &mut fx.emitters {
                let skip = near.partition_point(|n| n.0 > e.visible + 20.0) as u32;
                e.range = skip * e.count..total * e.count;
                any |= !e.range.is_empty();
                copy |= e.distorts && !e.range.is_empty();
            }
            if total > 0 {
                let data: Vec<Anchor> = near.iter().map(|n| n.1).collect();
                queue.write_buffer(&fx.buf, 0, bytemuck::cast_slice(&data));
            }
        }
        if any {
            self.effects.sort_by(|a, b| b.near.total_cmp(&a.near).then_with(|| a.file.cmp(&b.file)));
            let wind = Quat::from_rotation_y(-v.wind_dir.to_radians()) * self.wind * v.wind.max(0.0);
            let u = ViewUniform { inv_view_proj: v.view_proj.inverse().to_cols_array_2d(), wind: wind.extend(0.0).to_array() };
            queue.write_buffer(&self.view_buf, 0, bytemuck::bytes_of(&u));
        }
        (any, copy)
    }

    /// Dessine les effets préparés. La passe lit la profondeur `depth` sans l'écrire ; `copy` : la
    /// scène déjà dessinée, si [`Self::prepare`] l'a demandée. Le groupe 0 est en place.
    pub fn draw(&self, device: &wgpu::Device, pass: &mut wgpu::RenderPass, depth: &wgpu::TextureView, copy: Option<&wgpu::TextureView>) {
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("effets : vue"),
            layout: &self.view_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(copy.unwrap_or(&self.no_copy)) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 3, resource: self.view_buf.as_entire_binding() },
            ],
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(2, &bind, &[]);
        for fx in &self.effects {
            for e in fx.emitters.iter().filter(|e| !e.range.is_empty()) {
                pass.set_bind_group(1, &e.bind, &[]);
                pass.draw(0..e.verts, e.range.clone());
            }
        }
    }
}

/// Tirage (0 à 1) propre à une case, un lancement et un rang.
fn hash(parts: [u32; 5]) -> f32 {
    let mut h = 0x811c_9dc5u32;
    for p in parts {
        h = (h ^ p).wrapping_mul(0x0100_0193);
        h ^= h >> 13;
        h = h.wrapping_mul(0x5bd1_e995);
        h ^= h >> 15;
    }
    (h >> 8) as f32 / 16_777_216.0
}

/// Effets qu'une zone lance autour de la caméra (`RandomEffect`) à cet instant : repère et graine.
///
/// Le jeu en lance `freq` par seconde entre `min_dist` et `max_dist` de la caméra. Ici le sol de la
/// zone est découpé en cases fixes, chacune lançant un effet tous les [`RANDOM_LIFE`] à une place
/// tirée au hasard : la densité est la même, mais une image ne dépend que de la caméra et du temps
/// de la timeline (pas des images vues avant), et la place d'un effet ne suit pas la caméra. Il
/// grandit et rapetisse aux bords de ces distances et de sa durée.
///
/// Zone `at_center` : une rafale à la fois près de son centre, tant que la caméra est dans la zone.
fn random_places(area: u32, a: &RandomArea, ground: &Ground, eye: Vec3, time: f32) -> Vec<(Mat4, f32)> {
    let mut out = Vec::new();
    let (dx, dz) = (eye.x - a.center.x, eye.z - a.center.z);
    if dx.hypot(dz) > a.radius + a.max_dist {
        return out;
    }
    if a.at_center {
        let slot = (time * a.freq).floor() as i32;
        for k in slot - (RANDOM_LIFE * a.freq).ceil() as i32 - 1..=slot {
            let h = |n: u32| hash([area, k as u32, n, 0, 0]);
            // écart entre deux lancements : de 0,3 à 1,7 fois la moyenne (3 à 15 s pour 9)
            let age = time - (k as f32 + 0.7 * h(0)) / a.freq;
            let size = (age / 0.5).min((RANDOM_LIFE - age) / 0.5).min(1.0);
            if size <= 0.0 {
                continue;
            }
            let (sin, cos) = (h(1) * std::f32::consts::TAU).sin_cos();
            let d = a.min_dist + (a.max_dist - a.min_dist).max(0.0) * h(2);
            let (x, z) = (a.center.x + sin * d, a.center.z + cos * d);
            let y = if a.on_ground { ground.at(x, z) } else { Some(a.center.y) };
            let Some(y) = y else { continue };
            let rot = Quat::from_rotation_y(h(3) * std::f32::consts::TAU);
            out.push((Mat4::from_scale_rotation_translation(Vec3::splat(size), rot, Vec3::new(x, y, z)), (h(4) * 8_388_607.0).floor()));
        }
        return out;
    }
    // effets en même temps, et part du tour où le jeu les pose
    let live = (a.freq * RANDOM_LIFE).clamp(1.0, 12.0);
    let sector = if a.in_front { 1.2 } else { std::f32::consts::PI };
    let min = a.min_dist.clamp(0.0, a.max_dist * 0.9);
    let cell = ((a.max_dist * a.max_dist - min * min) * sector / live).sqrt().max(1.0);
    let n = (a.max_dist / cell).ceil() as i32 + 1;
    let (ci, cj) = ((eye.x / cell).floor() as i32, (eye.z / cell).floor() as i32);
    let ramp = |x: f32| x.clamp(0.0, 1.0);
    for i in ci - n..=ci + n {
        for j in cj - n..=cj + n {
            let h = |epoch: i32, k: u32| hash([area, i as u32, j as u32, epoch as u32, k]);
            let t = time / RANDOM_LIFE + h(-1, 0);
            let (epoch, age) = (t.floor() as i32, t.fract() * RANDOM_LIFE);
            let (x, z) = ((i as f32 + h(epoch, 1)) * cell, (j as f32 + h(epoch, 2)) * cell);
            if (x - a.center.x).hypot(z - a.center.z) > a.radius {
                continue;
            }
            let d = (x - eye.x).hypot(z - eye.z);
            let size = ramp(age / 0.5)
                * ramp((RANDOM_LIFE - age) / 0.5)
                * ramp((a.max_dist - d) / (0.15 * a.max_dist))
                * if min > 0.0 { ramp((d - min) / (0.15 * a.max_dist)) } else { 1.0 };
            if size <= 0.0 {
                continue;
            }
            // hauteur : le sol, sinon le plancher de la zone, ou un peu sous la caméra quand elle est
            // plus haut
            let y = if a.on_ground { ground.at(x, z) } else { Some(a.center.y.max(eye.y - 5.0)) };
            let Some(y) = y else { continue };
            let rot = Quat::from_rotation_y(h(epoch, 3) * std::f32::consts::TAU);
            out.push((Mat4::from_scale_rotation_translation(Vec3::splat(size), rot, Vec3::new(x, y, z)), (h(epoch, 4) * 8_388_607.0).floor()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> RandomArea {
        RandomArea {
            center: Vec3::ZERO,
            radius: 500.0,
            min_dist: 10.0,
            max_dist: 60.0,
            freq: 1.5,
            at_center: false,
            in_front: false,
            on_ground: false,
            effects: Vec::new(),
        }
    }

    #[test]
    fn random_effects_depend_on_time_and_camera_only() {
        let a = area();
        let eye = Vec3::new(12.0, 3.0, -40.0);
        let one = random_places(0, &a, &Ground::default(), eye, 7.3);
        random_places(0, &a, &Ground::default(), eye, 99.0);
        assert_eq!(one, random_places(0, &a, &Ground::default(), eye, 7.3));
        assert!(!one.is_empty());
        for (m, _) in &one {
            let d = (m.w_axis.x - eye.x).hypot(m.w_axis.z - eye.z);
            assert!((10.0..=60.0).contains(&d), "{d}");
        }
        // hors de la zone : rien
        assert!(random_places(0, &a, &Ground::default(), Vec3::new(900.0, 0.0, 0.0), 7.3).is_empty());
    }

    #[test]
    fn area_relative_effects_stay_at_the_center() {
        let a = RandomArea { center: Vec3::new(50.0, 7.0, 0.0), radius: 150.0, min_dist: 1.0, max_dist: 5.0, freq: 1.0 / 9.0, at_center: true, ..area() };
        let at = |k: i32| random_places(0, &a, &Ground::default(), Vec3::new(120.0, 0.0, 0.0), k as f32 * 0.5);
        let n: usize = (0..4000).map(|k| at(k).len()).sum();
        // une rafale de 4 s toutes les 9 s
        assert!((n as f32 / 4000.0 - 4.0 / 9.0).abs() < 0.05, "{n}");
        for (m, _) in (0..400).flat_map(at) {
            assert!((1.0..=5.001).contains(&(m.w_axis.truncate() - a.center).length()));
        }
    }

    #[test]
    fn random_effects_keep_the_game_density() {
        let a = area();
        let n: usize = (0..400).map(|k| random_places(0, &a, &Ground::default(), Vec3::new(k as f32 * 0.7, 0.0, 0.0), k as f32 * 0.9).len()).sum();
        let mean = n as f32 / 400.0;
        // 1,5 lancement par seconde × 4 s = 6 en même temps
        assert!((mean - 6.0).abs() < 1.0, "{mean}");
    }
}
