//! Record the game's offscreen colour attachment. No window, microphone or
//! desktop capture. ffmpeg is required only when --film is requested.
use super::{Context, sync};
use std::{
    io::Write,
    process::{Child, Command, Stdio},
};

pub(super) struct Film {
    pipe: Child,
    buffer: wgpu::Buffer,
    pitch: u32,
    width: u32,
}

impl Film {
    pub(super) fn new(
        ctx: &Context,
        file: &str,
        w: u32,
        h: u32,
        fps: u32,
        quality: u32,
    ) -> Result<Self, String> {
        if (w | h) & 1 != 0 {
            return Err("Film dimensions must be even".into());
        }
        let pitch = (4 * w).div_ceil(256) * 256;
        let buffer = ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("film readback"),
            size: pitch as u64 * h as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-n",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba",
            "-video_size",
            &format!("{w}x{h}"),
            "-framerate",
            &fps.to_string(),
            "-i",
            "pipe:0",
            "-an",
            "-vf",
            "scale=in_range=full:out_range=limited:out_color_matrix=bt709,format=yuv420p",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            &quality.to_string(),
            "-threads",
            "6",
            "-movflags",
            "+faststart",
            file,
        ])
        .stdin(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let pipe = cmd.spawn().map_err(|e| format!("ffmpeg: {e}"))?;
        Ok(Self {
            pipe,
            buffer,
            pitch,
            width: w,
        })
    }

    pub(super) fn push(&mut self, ctx: &Context, texture: &wgpu::Texture) -> Result<(), String> {
        let mut encoder = ctx.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.pitch),
                    rows_per_image: Some(texture.height()),
                },
            },
            texture.size(),
        );
        ctx.queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
        sync(ctx)?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        {
            let bytes = self.buffer.slice(..).get_mapped_range();
            let stdin = self.pipe.stdin.as_mut().ok_or("closed film")?;
            if self.pitch == self.width * 4 {
                stdin.write_all(&bytes).map_err(|e| e.to_string())?;
            } else {
                for row in bytes.chunks_exact(self.pitch as usize) {
                    stdin
                        .write_all(&row[..self.width as usize * 4])
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        self.buffer.unmap();
        Ok(())
    }
    pub(super) fn finish(&mut self) -> Result<(), String> {
        self.pipe.stdin.take();
        let status = self.pipe.wait().map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("ffmpeg {status}"))
        }
    }
}
impl Drop for Film {
    fn drop(&mut self) {
        self.pipe.stdin.take();
        let _ = self.pipe.wait();
    }
}
