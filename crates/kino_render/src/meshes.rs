use std::collections::BTreeMap;

use kino_frame::MeshKey;
use kino_gpu::{Gpu, wgpu};
use kino_mesh::Mesh;

/// The shapes that are on the card.
#[derive(Default)]
pub struct Meshes(BTreeMap<MeshKey, Option<OnCard>>);

/// One shape on the card: for every point its place, the way it faces and its coordinates in a
/// picture, and which three points make a triangle.
pub(crate) struct OnCard {
    pub(crate) points: wgpu::Buffer,
    pub(crate) corners: wgpu::Buffer,
    pub(crate) count: u32,
    /// Whether it has coordinates. They are all 0 when not.
    pub(crate) uvs: bool,
}

impl Meshes {
    /// Gets a shape onto the card. Does nothing and gives `false` when the key is taken.
    pub fn put(&mut self, gpu: &Gpu, key: MeshKey, mesh: &Mesh) -> bool {
        if self.has(key) {
            return false;
        }
        let empty = mesh.points.is_empty() || mesh.triangles.is_empty();
        let on_card = (!empty).then(|| {
            let uvs = mesh.uvs.iter().copied().chain(std::iter::repeat([0.0; 2]));
            let points = mesh.points.iter().zip(&mesh.normals).zip(uvs);
            let points =
                points.map(|(([a, b, c], [x, y, z]), [u, v])| [*a, *b, *c, *x, *y, *z, u, v]);
            let corners = mesh.triangles.as_flattened();
            OnCard {
                points: upload(
                    gpu,
                    wgpu::BufferUsages::VERTEX,
                    &points
                        .flatten()
                        .flat_map(f32::to_le_bytes)
                        .collect::<Vec<_>>(),
                ),
                corners: upload(
                    gpu,
                    wgpu::BufferUsages::INDEX,
                    &corners
                        .iter()
                        .flat_map(|corner| corner.to_le_bytes())
                        .collect::<Vec<_>>(),
                ),
                count: corners.len() as u32,
                uvs: !mesh.uvs.is_empty(),
            }
        });
        self.0.insert(key, on_card);
        true
    }

    /// Whether there is a shape for this key.
    #[must_use]
    pub fn has(&self, key: MeshKey) -> bool {
        self.0.contains_key(&key)
    }

    /// How many shapes there are, and how many bytes they have on the card.
    #[must_use]
    pub fn size(&self) -> (usize, u64) {
        let there = self.0.values().flatten();
        let bytes = there.map(|mesh| mesh.points.size() + mesh.corners.size());
        (self.0.len(), bytes.sum())
    }

    /// `None` when the shape was never put here, `Some(None)` when it is empty.
    pub(crate) fn get(&self, key: MeshKey) -> Option<Option<&OnCard>> {
        self.0.get(&key).map(Option::as_ref)
    }
}

fn upload(gpu: &Gpu, usage: wgpu::BufferUsages, bytes: &[u8]) -> wgpu::Buffer {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shape"),
        size: bytes.len() as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    gpu.queue.write_buffer(&buffer, 0, bytes);
    buffer
}
