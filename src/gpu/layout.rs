use super::*;
use wgpu::{
    BindingType as Kind, SamplerBindingType as Sampler, ShaderStages as Stages,
    TextureFormat as Fmt, TextureSampleType as Sample,
};

pub(super) struct Layouts {
    pub common: wgpu::BindGroupLayout,
    pub shadows: wgpu::BindGroupLayout,
    pub one: wgpu::BindGroupLayout,
    pub two: wgpu::BindGroupLayout,
    /// A picture of the pak (painted sky, effect sprites) with its own sampler.
    pub gallery: wgpu::BindGroupLayout,
}
impl Layouts {
    pub fn new(d: &Device) -> Self {
        let create = |label: &str, types: &[(Stages, Kind)]| {
            let entries: Vec<_> = types
                .iter()
                .enumerate()
                .map(|(i, &(visibility, ty))| wgpu::BindGroupLayoutEntry {
                    binding: i as u32,
                    visibility,
                    ty,
                    count: None,
                })
                .collect();
            d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        let texture = |sample_type| {
            (
                Stages::FRAGMENT,
                Kind::Texture {
                    sample_type,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            )
        };
        let color = texture(Sample::Float { filterable: true });
        let sampler = (Stages::FRAGMENT, Kind::Sampler(Sampler::Filtering));
        let common = create(
            "sky & sea",
            &[
                (
                    Stages::VERTEX_FRAGMENT,
                    Kind::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                color,
                sampler,
                color,
                sampler,
            ],
        );
        let shadows = create(
            "shadow map",
            &[
                texture(Sample::Depth),
                (Stages::FRAGMENT, Kind::Sampler(Sampler::Comparison)),
            ],
        );
        Self {
            common,
            shadows,
            one: create("image", &[color]),
            two: create("film & light", &[color, color]),
            gallery: create("painted sky & sprites", &[color, sampler]),
        }
    }
}
pub(super) fn bind(
    d: &Device,
    layout: &wgpu::BindGroupLayout,
    values: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<_> = values
        .iter()
        .cloned()
        .enumerate()
        .map(|(i, resource)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource,
        })
        .collect();
    d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}
pub(super) struct Pipelines {
    pub shadow: Pipe,
    pub sky: Pipe,
    pub mirror: Pipe,
    pub objects: Pipe,
    pub water: Pipe,
    pub particles: Pipe,
    pub festival: Pipe,
    pub lens: Pipe,
    pub down: Pipe,
    pub blur_h: Pipe,
    pub blur_v: Pipe,
    pub text: Pipe,
}
type Pipe = wgpu::RenderPipeline;
#[cfg(any(target_arch = "wasm32", not(feature = "live-shaders")))]
const COMMON: &str = include_str!("../../shaders/common.wgsl");
#[cfg(any(target_arch = "wasm32", not(feature = "live-shaders")))]
const SUN: &str = include_str!("../../shaders/sun.wgsl");
struct Job<'a> {
    vertex: &'a str,
    fragment: Option<&'a str>,
    target: Fmt,
    depth: Option<bool>,
    blend: Option<wgpu::BlendState>,
    buffers: &'a [wgpu::VertexBufferLayout<'a>],
    groups: &'a [&'a wgpu::BindGroupLayout],
}
impl Job<'_> {
    fn pipeline(&self, d: &Device, shader: &wgpu::ShaderModule) -> Pipe {
        let label = Some(self.fragment.unwrap_or(self.vertex));
        let layouts: Vec<_> = self.groups.iter().map(|l| Some(*l)).collect();
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &layouts,
            immediate_size: 0,
        });
        let targets = [Some(wgpu::ColorTargetState {
            format: self.target,
            blend: self.blend,
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let depth_stencil = self.depth.map(|write| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: if self.fragment.is_none() {
                wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.1,
                    clamp: 0.,
                }
            } else {
                Default::default()
            },
        });
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label,
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some(self.vertex),
                buffers: self.buffers,
                compilation_options: Default::default(),
            },
            fragment: self.fragment.map(|entry| wgpu::FragmentState {
                module: shader,
                entry_point: Some(entry),
                targets: &targets,
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    }
}
impl Pipelines {
    pub fn new(d: &Device, l: &Layouts, target: Fmt) -> Self {
        #[cfg(all(not(target_arch = "wasm32"), feature = "live-shaders"))]
        let live: Vec<_> = [
            "common",
            "sun",
            "ship",
            "water",
            "sky",
            "particles",
            "film",
            "ui",
        ]
        .iter()
        .map(|name| {
            std::fs::read_to_string(format!("shaders/{name}.wgsl"))
                .expect("run the live renderer from the project root")
        })
        .collect();
        #[cfg(all(not(target_arch = "wasm32"), feature = "live-shaders"))]
        let (common_src, sun_src, ship_src, water_src, sky_src, puffs_src, film_src, ui_src) = (
            live[0].as_str(),
            live[1].as_str(),
            live[2].as_str(),
            live[3].as_str(),
            live[4].as_str(),
            live[5].as_str(),
            live[6].as_str(),
            live[7].as_str(),
        );
        #[cfg(any(target_arch = "wasm32", not(feature = "live-shaders")))]
        let (common_src, sun_src, ship_src, water_src, sky_src, puffs_src, film_src, ui_src) = (
            COMMON,
            SUN,
            include_str!("../../shaders/ship.wgsl"),
            include_str!("../../shaders/water.wgsl"),
            include_str!("../../shaders/sky.wgsl"),
            include_str!("../../shaders/particles.wgsl"),
            include_str!("../../shaders/film.wgsl"),
            include_str!("../../shaders/ui.wgsl"),
        );
        let shader = |name: &str, sources: &[&str]| {
            d.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(name),
                source: wgpu::ShaderSource::Wgsl(sources.join("\n").into()),
            })
        };
        let vessel = shader("canvas, bronze & timber", &[common_src, sun_src, ship_src]);
        let sea = shader("swell & spindrift", &[common_src, sun_src, water_src]);
        let air = shader("sunset", &[common_src, sky_src]);
        let puffs = shader("smoke & salt", &[common_src, puffs_src]);
        let film = shader("film", &[common_src, film_src]);
        let ink = shader("ink", &[common_src, ui_src]);
        use wgpu::{VertexBufferLayout as V, VertexStepMode as Mode};
        let surface = &[
            V {
                array_stride: 32,
                step_mode: Mode::Vertex,
                attributes: &wgpu::vertex_attr_array![
            0=>Float32x3,1=>Snorm8x4,2=>Uint8x4,3=>Float32x3],
            },
            V {
                array_stride: 80,
                step_mode: Mode::Instance,
                attributes: &wgpu::vertex_attr_array![
            4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4,8=>Float32x4],
            },
        ];
        let drop = &[V {
            array_stride: 48,
            step_mode: Mode::Instance,
            attributes: &wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4],
        }];
        let lights = &[V {
            array_stride: 16,
            step_mode: Mode::Instance,
            attributes: &wgpu::vertex_attr_array![0=>Float32x4],
        }];
        let tile = &[V {
            array_stride: 8,
            step_mode: Mode::Vertex,
            attributes: &wgpu::vertex_attr_array![0=>Float32x2],
        }];
        let ui = &[V {
            array_stride: 24,
            step_mode: Mode::Vertex,
            attributes: &wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Unorm8x4,3=>Float32],
        }];
        let common = &[&l.common];
        let geom = Job {
            vertex: "object_vs",
            fragment: Some("object_fs"),
            target: HDR,
            depth: Some(true),
            blend: None,
            buffers: surface,
            groups: &[&l.common, &l.shadows],
        };
        let screen = Job {
            vertex: "triangle",
            fragment: Some("sky_fs"),
            target: HDR,
            depth: None,
            blend: None,
            buffers: &[],
            groups: &[&l.common, &l.two],
        };
        Self {
            shadow: Job {
                vertex: "shade_vs",
                fragment: None,
                groups: common,
                ..geom
            }
            .pipeline(d, &vessel),
            mirror: Job {
                vertex: "mirror_vs",
                fragment: Some("mirror_fs"),
                ..geom
            }
            .pipeline(d, &vessel),
            objects: geom.pipeline(d, &vessel),
            water: Job {
                buffers: tile,
                vertex: "water_vs",
                fragment: Some("water_fs"),
                groups: &[&l.common, &l.shadows, &l.one],
                ..geom
            }
            .pipeline(d, &sea),
            festival: Job {
                buffers: lights,
                vertex: "fleet_vs",
                fragment: Some("fleet_fs"),
                depth: Some(false),
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                groups: common,
                ..geom
            }
            .pipeline(d, &puffs),
            particles: Job {
                buffers: drop,
                vertex: "puff_vs",
                fragment: Some("puff_fs"),
                depth: Some(false),
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                groups: &[&l.common, &l.gallery],
                ..geom
            }
            .pipeline(d, &puffs),
            sky: Job {
                depth: Some(false),
                groups: &[&l.common, &l.gallery],
                ..screen
            }
            .pipeline(d, &air),
            down: Job {
                fragment: Some("downsample"),
                ..screen
            }
            .pipeline(d, &film),
            blur_h: Job {
                fragment: Some("blur_x"),
                ..screen
            }
            .pipeline(d, &film),
            blur_v: Job {
                fragment: Some("blur_y"),
                ..screen
            }
            .pipeline(d, &film),
            lens: Job {
                fragment: Some("film_fs"),
                target,
                ..screen
            }
            .pipeline(d, &film),
            text: Job {
                buffers: ui,
                vertex: "ink_vs",
                fragment: Some("ink_fs"),
                target,
                groups: &[&l.common, &l.one],
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                ..screen
            }
            .pipeline(d, &ink),
        }
    }
}
