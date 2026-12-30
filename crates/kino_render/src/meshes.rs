use std::cell::Cell;
use std::collections::BTreeMap;
use std::ops::Range;

use kino_frame::MeshKey;
use kino_gpu::{Gpu, wgpu};
use kino_mesh::Mesh;

/// For so many turns a shape stays that nobody uses any more.
const STAYS: u64 = 8;

/// The shapes that are on the card.
#[derive(Default)]
pub struct Meshes {
    all: BTreeMap<MeshKey, Kept>,
    /// Counts the moments that got ready.
    turn: u64,
    /// The turn from which on something new is there that can have become useless.
    since: Option<u64>,
    /// Goes up with every new shape.
    version: u64,
    /// How often something was drawn, and how many triangles that were.
    drawn: Cell<[u64; 2]>,
}

struct Kept {
    on_card: Option<OnCard>,
    /// The turn it was used last. `None` for one that stays for ever.
    used: Option<u64>,
}

/// One shape on the card: for every point its place, the way it faces and its coordinates in a
/// picture, and which three points make a triangle.
pub(crate) struct OnCard {
    pub(crate) points: wgpu::Buffer,
    pub(crate) corners: wgpu::Buffer,
    pub(crate) count: u32,
    /// Whether it has coordinates. They are all 0 when not.
    pub(crate) uvs: bool,
    /// How far its coordinates go in a metre, at least. See `needs.rs`.
    pub(crate) tightest: f32,
    /// The least and the most of all its places along each axis.
    pub(crate) ends: [[f32; 3]; 2],
    /// Which of its faces can be seen from behind.
    pub(crate) back: Back,
}

impl OnCard {
    /// How many corners are drawn, when only the front of its faces is or both sides.
    pub(crate) fn corners(&self, alone: bool) -> u32 {
        self.count << u32::from(alone && self.back == Back::Another)
    }
}

/// Which faces of a shape can be seen from behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Back {
    /// Any of them, because it is open.
    Seen,
    /// None, except from inside.
    Inside,
    /// None at all. It is flat, and behind its corners there are those of the same faces from
    /// behind. Nearly every scene has a floor, and without this it would need another pipeline
    /// than all the rest, which takes a card a while to make.
    Another,
}

impl Meshes {
    /// Gets a shape onto the card for ever. Does nothing and gives `false` when the key is taken.
    pub fn put(&mut self, gpu: &Gpu, key: MeshKey, mesh: &Mesh) -> bool {
        if self.all.contains_key(&key) {
            return false;
        }
        let (on_card, used) = (on_card(gpu, mesh), None);
        self.all.insert(key, Kept { on_card, used });
        self.version += 1;
        true
    }

    /// The moment that is about to be drawn needs this shape, which `mesh` makes when it is not
    /// on the card.
    pub fn need(&mut self, gpu: &Gpu, key: MeshKey, mesh: impl FnOnce() -> Mesh) {
        let turn = self.turn;
        let kept = self.all.entry(key).or_insert_with(|| {
            self.since.get_or_insert(turn);
            self.version += 1;
            let (on_card, used) = (on_card(gpu, &mesh()), Some(turn));
            Kept { on_card, used }
        });
        kept.used = kept.used.map(|_| turn);
    }

    /// A new turn begins.
    pub fn turn(&mut self) {
        self.turn += 1;
    }

    /// Whether it is time to call [`Meshes::clear`]. Not after every new shape, because whoever
    /// drags a measure makes one for every picture.
    #[must_use]
    pub fn is_time_to_clear(&self) -> bool {
        self.since.is_some_and(|since| self.turn >= since + STAYS)
    }

    /// Takes away what was not used for a while, if it is not one of `stay` either. Nothing that
    /// uses a shape may be on its way to the card now.
    pub fn clear(&mut self, stay: impl Fn(MeshKey) -> bool) {
        let (turn, mut later) = (self.turn, false);
        self.all.retain(|key, kept| {
            let Some(used) = kept.used.filter(|_| !stay(*key)) else {
                return true;
            };
            if turn < used + STAYS {
                later = true;
                return true;
            }
            // Without this a browser keeps them until it cleans up some day.
            if let Some(OnCard {
                points, corners, ..
            }) = &kept.on_card
            {
                points.destroy();
                corners.destroy();
            }
            false
        });
        self.since = later.then_some(turn);
    }

    pub(crate) fn version(&self) -> u64 {
        self.version
    }

    /// How often something was drawn so far, and how many triangles that were.
    pub(crate) fn drawn(&self) -> [u64; 2] {
        self.drawn.get()
    }

    /// How many shapes there are, and how many bytes they have on the card.
    #[must_use]
    pub fn size(&self) -> (usize, u64) {
        let there = self.all.values().filter_map(|kept| kept.on_card.as_ref());
        let bytes = there.map(|mesh| mesh.points.size() + mesh.corners.size());
        (self.all.len(), bytes.sum())
    }

    /// Draws the things of these rows, which have this shape. `alone` is whether the pipeline only
    /// draws faces from their front.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        key: MeshKey,
        rows: Range<u32>,
        alone: bool,
    ) {
        if let Some(Some(mesh)) = self.get(key) {
            pass.set_vertex_buffer(0, mesh.points.slice(..));
            pass.set_index_buffer(mesh.corners.slice(..), wgpu::IndexFormat::Uint32);
            let [draws, triangles] = self.drawn.get();
            let more = u64::from(mesh.count / 3) * rows.len() as u64;
            self.drawn.set([draws + 1, triangles + more]);
            pass.draw_indexed(0..mesh.corners(alone), 0, rows);
        }
    }

    /// The same for those of `rows` that are not hidden, wherever they are.
    pub(crate) fn draw_seen(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        key: MeshKey,
        (run, rows): (usize, Range<u32>),
        hidden: &crate::hidden::OnCard,
    ) {
        if let Some(Some(mesh)) = self.get(key) {
            pass.set_vertex_buffer(0, mesh.points.slice(..));
            pass.set_index_buffer(mesh.corners.slice(..), wgpu::IndexFormat::Uint32);
            let [draws, triangles] = self.drawn.get();
            let more = u64::from(mesh.count / 3) * rows.len() as u64;
            self.drawn.set([draws + 1, triangles + more]);
            hidden.draw(pass, run, rows.start);
        }
    }

    /// `None` when the shape was never put here, `Some(None)` when it is empty.
    pub(crate) fn get(&self, key: MeshKey) -> Option<Option<&OnCard>> {
        self.all.get(&key).map(|kept| kept.on_card.as_ref())
    }
}

/// `None` when there is nothing to draw.
fn on_card(gpu: &Gpu, mesh: &Mesh) -> Option<OnCard> {
    if mesh.points.is_empty() || mesh.triangles.is_empty() {
        return None;
    }
    let mut ends = [[f32::MAX; 3], [f32::MIN; 3]];
    for point in &mesh.points {
        for (axis, x) in point.iter().enumerate() {
            ends[0][axis] = ends[0][axis].min(*x);
            ends[1][axis] = ends[1][axis].max(*x);
        }
    }
    let uvs = mesh.uvs.iter().copied().chain(std::iter::repeat([0.0; 2]));
    let points = mesh.points.iter().zip(&mesh.normals).zip(uvs);
    let points = points.map(|(([a, b, c], [x, y, z]), [u, v])| [*a, *b, *c, *x, *y, *z, u, v]);
    let mut points: Vec<[f32; 8]> = points.collect();
    let mut triangles = mesh.triangles.clone();
    let back = match mesh.closed {
        true => Back::Inside,
        false if (0..3).any(|axis| ends[0][axis] == ends[1][axis]) => Back::Another,
        false => Back::Seen,
    };
    if back == Back::Another {
        let first = points.len() as u32;
        // It faces the same way, and by its length `kino_point` knows from where it is seen.
        let behind = |[a, b, c, x, y, z, u, v]: [f32; 8]| {
            let twice = [x, y, z].map(|x| 2.0 * x);
            [a, b, c, twice[0], twice[1], twice[2], u, v]
        };
        points.extend_from_within(..);
        points[first as usize..]
            .iter_mut()
            .for_each(|point| *point = behind(*point));
        let around = |three: &[u32; 3]| [three[0], three[2], three[1]].map(|at| first + at);
        triangles.extend(mesh.triangles.iter().map(around));
    }
    let points = points.as_flattened().iter().flat_map(|x| x.to_le_bytes());
    let each = triangles
        .as_flattened()
        .iter()
        .flat_map(|at| at.to_le_bytes());
    Some(OnCard {
        points: upload(gpu, wgpu::BufferUsages::VERTEX, &points.collect::<Vec<_>>()),
        corners: upload(gpu, wgpu::BufferUsages::INDEX, &each.collect::<Vec<_>>()),
        count: 3 * mesh.triangles.len() as u32,
        uvs: !mesh.uvs.is_empty(),
        tightest: crate::needs::tightest(mesh),
        ends,
        back,
    })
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
