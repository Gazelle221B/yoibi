//! Surface ownership and recovery shared by winit and the browser canvas.
use crate::{
    gpu::{Context, Renderer},
    play::Voyage,
    speakers::Speakers,
    world::Meshes,
};
use wgpu::{CurrentSurfaceTexture as Acquired, Surface};

pub struct Deck {
    pub game: Voyage,
    pub audio: Speakers,
    pub gpu: Renderer,
    pub presented: u64,
    pub ctx: Context,
    surface: Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    suspended: bool,
    suboptimal: bool,
}
impl Deck {
    pub fn bind(
        ctx: Context,
        surface: Surface<'static>,
        models: Meshes,
        seed: u32,
        size: (u32, u32),
        vsync: bool,
        workers: u32,
    ) -> Result<Self, String> {
        let (w, h) = (size.0.max(1), size.1.max(1));
        let config = ctx.configure(&surface, w, h, vsync)?;
        let gpu = Renderer::new(&ctx, config.format, w, h, models);
        let mut game = Voyage::new(seed);
        game.rig.deck = gpu.fit().crew;
        game.rig.gunner = gpu.fit().gunner;
        let info = ctx.adapter.get_info();
        game.meter.renderer = if info.name.is_empty() {
            format!("{:?}", info.backend)
        } else {
            format!("{}  /  {:?}", info.name, info.backend)
        };
        game.meter.workers = workers;
        Ok(Self {
            ctx,
            gpu,
            surface,
            config,
            game,
            audio: Speakers::new(),
            suspended: false,
            suboptimal: false,
            presented: 0,
        })
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        self.suspended = w == 0 || h == 0;
        if self.suspended {
            return;
        }
        let n = self.ctx.device.limits().max_texture_dimension_2d;
        let (w, h) = (w.min(n), h.min(n));
        if !self.suboptimal && (self.config.width, self.config.height) == (w, h) {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.ctx.device, &self.config);
        self.gpu.resize(&self.ctx.device, w, h);
        self.suboptimal = false;
    }
    pub fn replace_surface(&mut self, surface: Surface<'static>) {
        self.surface = surface;
        self.surface.configure(&self.ctx.device, &self.config);
        self.suboptimal = false;
    }
    pub fn plate(&mut self, id: u32, rgba: &[u8]) {
        if id < 4 && rgba.len() == 1024 * 1024 * 4 {
            self.gpu.plate(&self.ctx.queue, id, rgba);
            self.game.cover = true;
        }
    }
    pub fn advance(&mut self, dt: f32) {
        let aspect = self.config.width as f32 / self.config.height as f32;
        self.game.advance(dt, aspect);
        self.audio.pump(&mut self.game.sounds);
        self.game.meter.audio = self.audio.ready();
    }
    pub fn frame(&mut self, dt: f32) -> Result<bool, String> {
        self.advance(dt);
        if self.suspended {
            return Ok(true);
        }
        if self.suboptimal {
            self.resize(self.config.width, self.config.height);
        }
        let t = match self.surface.get_current_texture() {
            Acquired::Success(t) => t,
            Acquired::Suboptimal(t) => {
                self.suboptimal = true;
                t
            }
            Acquired::Occluded | Acquired::Timeout => return Ok(true),
            Acquired::Outdated => {
                self.suboptimal = true;
                return Ok(true);
            }
            Acquired::Lost => return Ok(false),
            Acquired::Validation => {
                return Err("GPU validation failed while acquiring the surface".into());
            }
        };
        let view = t.texture.create_view(&Default::default());
        self.game.draw(&self.ctx, &mut self.gpu, &view);
        t.present();
        self.presented += 1;
        Ok(true)
    }
}
