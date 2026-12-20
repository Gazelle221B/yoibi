//! All visible land is static until the camera changes a LOD, visibility or
//! reflection choice. Pack just those index ranges on the GPU. Shadows form
//! the first prefix, reflections the next, and the colour pass uses them all.
use crate::world::{Batch, LAMP};
use std::ops::Range;
use wgpu::{
    Buffer, BufferDescriptor, BufferUsages, CommandEncoder, Device, IndexFormat, RenderPass,
};

const ISLANDS: Range<usize> = 8..LAMP;
const STRIDE: u64 = std::mem::size_of::<u32>() as u64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Tile {
    model: usize,
    passes: u8,
}

fn selection(groups: &[Batch]) -> impl Iterator<Item = Tile> + '_ {
    groups
        .iter()
        .filter(|g| ISLANDS.contains(&g.model))
        .map(|g| {
            debug_assert!(!g.shadow || g.mirror);
            Tile {
                model: g.model,
                passes: 1 + u8::from(g.mirror) + u8::from(g.shadow),
            }
        })
}

fn pack(tiles: &[Tile], ranges: &[Range<u32>], mut copy: impl FnMut(Range<u32>, u32)) -> [u32; 3] {
    let mut ends = [0; 3];
    let mut end = 0;
    for passes in (1..=3).rev() {
        for t in tiles.iter().filter(|t| t.passes == passes) {
            let range = ranges[t.model].clone();
            copy(range.clone(), end);
            end += range.len() as u32;
        }
        ends[match passes {
            3 => 1,
            2 => 2,
            _ => 0,
        }] = end;
    }
    ends
}

pub(super) struct Coast {
    selected: Vec<Tile>,
    buffer: Buffer,
    counts: [u32; 3],
    instance: u32,
}
impl Coast {
    pub fn new(device: &Device, ranges: &[Range<u32>]) -> Self {
        // One LOD per island. Capacity covers any camera or generated chart.
        let count: usize = ranges[ISLANDS]
            .as_chunks::<3>()
            .0
            .iter()
            .map(|lod| lod.iter().map(Range::len).max().unwrap())
            .sum();
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("visible shorelines"),
            size: STRIDE * count as u64,
            usage: BufferUsages::INDEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            selected: Vec::with_capacity(22),
            buffer,
            counts: [0; 3],
            instance: 0,
        }
    }

    pub fn prepare(
        &mut self,
        encoder: &mut CommandEncoder,
        source: &Buffer,
        ranges: &[Range<u32>],
        groups: &[Batch],
    ) {
        // The number of ship instances can change while land stays the same.
        self.instance = groups
            .iter()
            .find(|g| ISLANDS.contains(&g.model))
            .map_or(0, |g| g.span.start);
        if self.selected.iter().copied().eq(selection(groups)) {
            return;
        }
        self.selected.clear();
        self.selected.extend(selection(groups));
        self.counts = pack(&self.selected, ranges, |span, offset| {
            encoder.copy_buffer_to_buffer(
                source,
                STRIDE * span.start as u64,
                &self.buffer,
                STRIDE * offset as u64,
                STRIDE * span.len() as u64,
            );
        });
    }
    pub fn is_land(model: usize) -> bool {
        ISLANDS.contains(&model)
    }
    pub fn draw(&self, pass: &mut RenderPass<'_>, kind: u8) -> (u32, u32) {
        let end = self.counts[kind as usize];
        if end == 0 {
            return (0, 0);
        }
        pass.set_index_buffer(self.buffer.slice(..), IndexFormat::Uint32);
        pass.draw_indexed(0..end, 0, self.instance..self.instance + 1);
        (end / 3, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn group(model: usize, passes: u8) -> Batch {
        Batch {
            model,
            span: 0..1,
            mirror: passes >= 2,
            shadow: passes == 3,
        }
    }
    #[test]
    fn every_pass_keeps_its_exact_set_of_island_triangles() {
        let ranges: Vec<_> = (0..100).map(|i| i * 6..i * 6 + 6).collect();
        let batches = [
            group(2, 3),
            group(8, 2),
            group(11, 1),
            group(14, 3),
            group(18, 2),
            group(LAMP, 2),
        ];
        let mut combined = Vec::new();
        let tiles: Vec<_> = selection(&batches).collect();
        let counts = pack(&tiles, &ranges, |span, offset| {
            assert_eq!(offset as usize, combined.len());
            combined.extend(span);
        });
        assert_eq!(counts, [24, 6, 18]);
        for (kind, count) in counts.into_iter().enumerate() {
            let mut actual = combined[..count as usize].to_vec();
            actual.sort_unstable();
            let reference: Vec<_> = batches
                .iter()
                .filter(|b| {
                    ISLANDS.contains(&b.model)
                        && (kind == 0 || kind == 1 && b.shadow || kind == 2 && b.mirror)
                })
                .flat_map(|b| ranges[b.model].clone())
                .collect();
            assert_eq!(reference, actual);
        }
        assert_eq!(pack(&[], &ranges, |_, _| unreachable!()), [0; 3]);
    }
}
