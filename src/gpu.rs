//! One renderer for WebGPU, DX12 and Vulkan. Text and film use the size of
//! the presentation target. All lighting and reflections stay in linear HDR.
use crate::{
    assets,
    world::{self, Picture, Stage, Stats},
};
use std::ops::Range;
use wgpu::{
    BindGroup, BindingResource::TextureView as Image, Buffer, BufferUsages as Use, Device, Queue,
    TextureFormat as Format, TextureUsages as Usage, TextureView as View, util::DeviceExt,
};
mod coast;
mod layout;
use coast::Coast;
use layout::{Layouts, Pipelines, bind};
const HDR: Format = Format::Rgba16Float;
const DEPTH: Format = Format::Depth32Float;
const MAX_INK: usize = 220_000;
pub struct Context {
    pub device: Device,
    pub queue: Queue,
    pub adapter: wgpu::Adapter,
}
impl Context {
    pub async fn request(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                force_fallback_adapter: false,
            })
            .await
            .map_err(|e| e.to_string())?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Yoibi"),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        Ok(Self {
            device,
            queue,
            adapter,
        })
    }
    pub fn configure(
        &self,
        surface: &wgpu::Surface<'_>,
        w: u32,
        h: u32,
        vsync: bool,
    ) -> Result<wgpu::SurfaceConfiguration, String> {
        let caps = surface.get_capabilities(&self.adapter);
        let fmt = caps
            .formats
            .iter()
            .copied()
            .find(|v| !v.is_srgb())
            .or(caps.formats.first().copied())
            .ok_or("surface has no color format")?;
        let mut config = surface
            .get_default_config(&self.adapter, w, h)
            .ok_or("incompatible surface")?;
        config.format = fmt;
        config.present_mode = if vsync {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        config.desired_maximum_frame_latency = 2;
        surface.configure(&self.device, &config);
        Ok(config)
    }
}
pub fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env())
}
pub fn target(
    d: &Device,
    name: &str,
    w: u32,
    h: u32,
    format: Format,
    usage: Usage,
) -> wgpu::Texture {
    d.create_texture(&wgpu::TextureDescriptor {
        label: Some(name),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}
fn image(d: &Device, q: &Queue, w: u32, h: u32, data: &[u8]) -> View {
    let tex = target(
        d,
        "palette",
        w,
        h,
        Format::Rgba8Unorm,
        Usage::TEXTURE_BINDING | Usage::COPY_DST,
    );
    upload(q, &tex, 0, 0, w, h, data);
    tex.create_view(&Default::default())
}
fn upload(q: &Queue, tex: &wgpu::Texture, x: u32, y: u32, w: u32, h: u32, data: &[u8]) {
    q.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * 4),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
}
fn texture(d: &Device, format: Format, w: u32, h: u32) -> View {
    target(
        d,
        "frame",
        w,
        h,
        format,
        Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING,
    )
    .create_view(&Default::default())
}
struct Passes {
    width: u32,
    height: u32,
    color: View,
    depth: View,
    mirror: View,
    reflection_depth: View,
    glow: View,
    intermediate: View,
    mirror_image: BindGroup,
    scene: BindGroup,
    spark: BindGroup,
    scratch: BindGroup,
    combined: BindGroup,
}
impl Passes {
    fn new(d: &Device, l: &Layouts, w: u32, h: u32) -> Self {
        let color = texture(d, HDR, w, h);
        let depth = texture(d, DEPTH, w, h);
        let mirror = texture(d, HDR, w.div_ceil(2), h.div_ceil(2));
        let reflection_depth = texture(d, DEPTH, w.div_ceil(2), h.div_ceil(2));
        let reduced = || texture(d, HDR, w.div_ceil(4), h.div_ceil(4));
        let glow = reduced();
        let intermediate = reduced();
        let two = |a, b| bind(d, &l.two, &[Image(a), Image(b)]);
        let mirror_image = bind(d, &l.one, &[Image(&mirror)]);
        let scene = two(&color, &color);
        let spark = two(&glow, &glow);
        let scratch = two(&intermediate, &intermediate);
        let combined = two(&color, &glow);
        Self {
            width: w,
            height: h,
            color,
            depth,
            mirror,
            reflection_depth,
            glow,
            intermediate,
            mirror_image,
            scene,
            spark,
            scratch,
            combined,
        }
    }
}
pub struct Renderer {
    l: Layouts,
    p: Pipelines,
    targets: Passes,
    globals: Buffer,
    common: BindGroup,
    shadow: View,
    lighting: BindGroup,
    plates: wgpu::Texture,
    art: BindGroup,
    /// The pak's painted sky and effect sprites, or a clear pixel that keeps them procedural.
    painted_sky: BindGroup,
    sprites: BindGroup,
    mesh: Buffer,
    index: Buffer,
    instances: Buffer,
    coast: Coast,
    ranges: Vec<Range<u32>>,
    grid: Buffer,
    faces: Buffer,
    cells: u32,
    fireflies: Buffer,
    effects: Buffer,
    ink: Buffer,
    stage: Stage,
    srgb: bool,
}
impl Renderer {
    pub fn new(ctx: &Context, output: Format, w: u32, h: u32, m: world::Meshes) -> Self {
        let d = &ctx.device;
        let q = &ctx.queue;
        let l = Layouts::new(d);
        let p = Pipelines::new(d, &l, output);
        let targets = Passes::new(d, &l, w, h);
        let buf = |label, usage, contents| {
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                usage,
                contents,
            })
        };
        let empty = |label, usage, size| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: usage | Use::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let globals = empty("scene", Use::UNIFORM, size_of::<world::Globals>());
        let noise = image(d, q, 512, 512, &assets::noise(512));
        let (fw, fh, font) = assets::atlas();
        let glyph = image(d, q, fw, fh, &font);
        let filter = |mode| {
            d.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        let repeat = filter(wgpu::AddressMode::Repeat);
        let linear = filter(wgpu::AddressMode::ClampToEdge);
        let common = bind(
            d,
            &l.common,
            &[
                globals.as_entire_binding(),
                Image(&noise),
                wgpu::BindingResource::Sampler(&repeat),
                Image(&glyph),
                wgpu::BindingResource::Sampler(&linear),
            ],
        );
        let shadow = texture(d, DEPTH, 2048, 2048);
        let compare = d.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let lighting = bind(
            d,
            &l.shadows,
            &[Image(&shadow), wgpu::BindingResource::Sampler(&compare)],
        );
        let plates = target(
            d,
            "song cards",
            2048,
            2048,
            Format::Rgba8Unorm,
            Usage::TEXTURE_BINDING | Usage::COPY_DST,
        );
        let art = bind(
            d,
            &l.one,
            &[Image(&plates.create_view(&Default::default()))],
        );
        let picture =
            |label: &str, plate: Option<&world::plates::Plate>, sampler: &wgpu::Sampler| {
                let (w, h, data) =
                    plate.map_or((1, 1, &[0u8; 4][..]), |p| (p.width, p.height, &p.rgba[..]));
                let tex = target(
                    d,
                    label,
                    w,
                    h,
                    Format::Rgba8UnormSrgb,
                    Usage::TEXTURE_BINDING | Usage::COPY_DST,
                );
                upload(q, &tex, 0, 0, w, h, data);
                bind(
                    d,
                    &l.gallery,
                    &[
                        Image(&tex.create_view(&Default::default())),
                        wgpu::BindingResource::Sampler(sampler),
                    ],
                )
            };
        let around = d.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let painted_sky = picture("painted sky", m.sky.as_ref(), &around);
        let sprites = picture("effect sprites", m.sprites.as_ref(), &linear);
        let mesh = buf("models", Use::VERTEX, bytemuck::cast_slice(&m.verts));
        let index = buf(
            "triangles",
            Use::INDEX | Use::COPY_SRC,
            bytemuck::cast_slice(&m.indices),
        );
        let coast = Coast::new(d, &m.spans);
        let stage = Stage::new(m.fit);
        let ranges = m.spans;
        let instances = empty(
            "lod",
            Use::VERTEX,
            size_of::<world::Instance>() * (world::MAX_SHIPS + 256),
        );
        let (verts, indices) = world::ocean_grid(320);
        let grid = buf("current", Use::VERTEX, bytemuck::cast_slice(&verts));
        let faces = buf("seabed", Use::INDEX, bytemuck::cast_slice(&indices));
        let cells = indices.len() as u32;
        let fireflies = empty("ten thousand lamps", Use::VERTEX, 16 * world::MAX_SHIPS);
        let effects = empty(
            "sparks",
            Use::VERTEX,
            size_of::<world::Puff>() * world::MAX_PARTICLES,
        );
        let ink = empty("glyphs & instrument lines", Use::VERTEX, 24 * MAX_INK);
        Self {
            l,
            p,
            targets,
            globals,
            common,
            shadow,
            lighting,
            plates,
            art,
            painted_sky,
            sprites,
            mesh,
            index,
            coast,
            instances,
            ranges,
            grid,
            faces,
            cells,
            fireflies,
            effects,
            ink,
            stage,
            srgb: output.is_srgb(),
        }
    }
    pub fn plate(&self, q: &Queue, id: u32, data: &[u8]) {
        if id < 4 && data.len() == 1024 * 1024 * 4 {
            upload(
                q,
                &self.plates,
                (id % 2) * 1024,
                (id / 2) * 1024,
                1024,
                1024,
                data,
            );
        }
    }
    pub fn resize(&mut self, d: &Device, w: u32, h: u32) {
        if w != 0 && h != 0 && (self.targets.width != w || self.targets.height != h) {
            self.targets = Passes::new(d, &self.l, w, h);
        }
    }
    pub fn fit(&self) -> world::Fit {
        self.stage.fit
    }
    pub fn resolution(&self) -> (u32, u32) {
        (self.targets.width, self.targets.height)
    }
    fn draw_models(&self, pass: &mut wgpu::RenderPass<'_>, kind: u8) -> (u32, u32) {
        pass.set_vertex_buffer(0, self.mesh.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.index.slice(..), wgpu::IndexFormat::Uint32);
        let mut n = 0;
        let mut draws = 0;
        for group in &self.stage.groups {
            if Coast::is_land(group.model)
                || (kind == 1 && !group.shadow)
                || (kind == 2 && !group.mirror)
            {
                continue;
            }
            let range = self.ranges[group.model].clone();
            n += (range.len() * group.span.len() / 3) as u32;
            draws += 1;
            pass.draw_indexed(range, 0, group.span.clone());
        }
        let (land, batches) = self.coast.draw(pass, kind);
        (n + land, draws + batches)
    }
    pub fn render(
        &mut self,
        ctx: &Context,
        output: &View,
        picture: &Picture<'_>,
        ui: &[crate::ink::Point],
    ) -> Stats {
        let q = &ctx.queue;
        let t = &self.targets;
        let globals = self.stage.assemble(picture, t.width, t.height, self.srgb);
        q.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        q.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.stage.items));
        if self.stage.upload_lights {
            q.write_buffer(
                &self.fireflies,
                0,
                bytemuck::cast_slice(self.stage.lights()),
            );
        }
        if !self.stage.sparks.is_empty() {
            q.write_buffer(&self.effects, 0, bytemuck::cast_slice(&self.stage.sparks));
        }
        let points = ui.len().min(MAX_INK / 3 * 3);
        if points != 0 {
            q.write_buffer(&self.ink, 0, bytemuck::cast_slice(&ui[..points]));
        }
        let mut encoder = ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Yoibi"),
            });
        self.coast
            .prepare(&mut encoder, &self.index, &self.ranges, &self.stage.groups);
        let mut stats = self.stage.stats;
        let mut pass = |label: &str,
                        view: Option<&View>,
                        z: Option<&View>,
                        f: &mut dyn FnMut(&mut wgpu::RenderPass<'_>)| {
            let attachments = [view.map(|v| wgpu::RenderPassColorAttachment {
                view: v,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })];
            let mut r = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: if view.is_some() { &attachments } else { &[] },
                depth_stencil_attachment: z.map(|depth| wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: if view.is_none() {
                            wgpu::StoreOp::Store
                        } else {
                            wgpu::StoreOp::Discard
                        },
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            r.set_bind_group(0, &self.common, &[]);
            f(&mut r);
        };
        let add = |stats: &mut Stats, (n, c)| {
            stats.triangles += n;
            stats.draws += c;
        };
        pass("silhouettes", None, Some(&self.shadow), &mut |r| {
            r.set_pipeline(&self.p.shadow);
            add(&mut stats, self.draw_models(r, 1));
        });
        pass(
            "planar reflection",
            Some(&t.mirror),
            Some(&t.reflection_depth),
            &mut |r| {
                r.set_pipeline(&self.p.mirror);
                r.set_bind_group(1, &self.lighting, &[]);
                add(&mut stats, self.draw_models(r, 2));
            },
        );
        pass("sea", Some(&t.color), Some(&t.depth), &mut |r| {
            r.set_pipeline(&self.p.objects);
            r.set_bind_group(1, &self.lighting, &[]);
            add(&mut stats, self.draw_models(r, 0));
            r.set_pipeline(&self.p.water);
            r.set_bind_group(2, &t.mirror_image, &[]);
            r.set_vertex_buffer(0, self.grid.slice(..));
            r.set_index_buffer(self.faces.slice(..), wgpu::IndexFormat::Uint32);
            r.draw_indexed(0..self.cells, 0, 0..1);
            r.set_pipeline(&self.p.sky);
            r.set_bind_group(1, &self.painted_sky, &[]);
            r.draw(0..3, 0..1);
            if stats.simulated > 0 {
                r.set_pipeline(&self.p.festival);
                r.set_vertex_buffer(0, self.fireflies.slice(..));
                r.draw(0..6, 0..stats.simulated);
                stats.lights = stats.simulated;
                stats.triangles += 2 * stats.lights;
                stats.draws += 1;
            }
            r.set_pipeline(&self.p.particles);
            r.set_bind_group(1, &self.sprites, &[]);
            r.set_vertex_buffer(0, self.effects.slice(..));
            r.draw(0..6, 0..self.stage.sparks.len() as u32);
        });
        for (label, target, input, pipeline) in [
            ("emission", &t.glow, &t.scene, &self.p.down),
            (
                "bloom horizontal",
                &t.intermediate,
                &t.spark,
                &self.p.blur_h,
            ),
            ("bloom vertical", &t.glow, &t.scratch, &self.p.blur_v),
        ] {
            pass(label, Some(target), None, &mut |r| {
                r.set_pipeline(pipeline);
                r.set_bind_group(1, input, &[]);
                r.draw(0..3, 0..1);
            });
        }
        pass("print", Some(output), None, &mut |r| {
            r.set_pipeline(&self.p.lens);
            r.set_bind_group(1, &t.combined, &[]);
            r.draw(0..3, 0..1);
            if points > 0 {
                r.set_pipeline(&self.p.text);
                r.set_bind_group(1, &self.art, &[]);
                r.set_vertex_buffer(0, self.ink.slice(..));
                r.draw(0..points as u32, 0..1);
            }
        });
        stats.triangles += self.cells / 3 + 2 * stats.particles + 5 + points as u32 / 3;
        stats.draws += 7 + u32::from(points > 0);
        q.submit([encoder.finish()]);
        stats
    }
}
