use std::cell::{Cell, RefCell};
use std::sync::{Arc, Mutex, PoisonError};

use crate::Gpu;

/// So many parts of a picture can be timed.
const MOST: u32 = 64;

/// One part of making a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pass {
    /// What it draws.
    pub name: &'static str,
    /// How often something was drawn in it.
    pub draws: u64,
    /// How many milliseconds it took the card. Not every one can tell.
    pub ms: Option<f64>,
}

/// What a picture is made of, when somebody wants to know.
#[derive(Default)]
pub(crate) struct Passes {
    /// Whether the picture that is drawn now is measured.
    runs: Cell<bool>,
    list: RefCell<Vec<Pass>>,
    /// Where the card writes down its time, where that goes, and where it is read.
    card: RefCell<Option<(wgpu::QuerySet, [wgpu::Buffer; 2])>>,
    last: Arc<Mutex<Vec<Pass>>>,
}

/// Where a pass writes down when it begins and ends, when it does.
pub struct Timed(Option<(wgpu::QuerySet, u32)>);

impl Timed {
    /// For the description of the pass.
    #[must_use]
    pub fn writes(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let (query_set, at) = self.0.as_ref()?;
        Some(wgpu::RenderPassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: Some(2 * at),
            end_of_pass_write_index: Some(2 * at + 1),
        })
    }

    /// The same for one that only calculates.
    #[must_use]
    pub fn computes(&self) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        let (query_set, at) = self.0.as_ref()?;
        Some(wgpu::ComputePassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: Some(2 * at),
            end_of_pass_write_index: Some(2 * at + 1),
        })
    }
}

impl Gpu {
    /// Writes down what `draw` does and how long that takes. [`Gpu::passes`] has it a little later.
    pub fn measured<T>(&self, draw: impl FnOnce() -> T) -> T {
        let passes = &self.passes;
        passes.runs.set(true);
        passes.list.borrow_mut().clear();
        let result = draw();
        passes.runs.set(false);
        self.read_times();
        result
    }

    /// Has to be asked for every pass that draws something, in the order in which they come.
    #[must_use]
    pub fn timed(&self, name: &'static str) -> Timed {
        let passes = &self.passes;
        if !passes.runs.get() {
            return Timed(None);
        }
        let mut list = passes.list.borrow_mut();
        let at = list.len() as u32;
        list.push(Pass {
            name,
            draws: 0,
            ms: None,
        });
        let can = self.device.features();
        if at >= MOST || !can.contains(wgpu::Features::TIMESTAMP_QUERY) {
            return Timed(None);
        }
        let mut card = passes.card.borrow_mut();
        let (set, _) = card.get_or_insert_with(|| {
            let set = self.device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("passes"),
                ty: wgpu::QueryType::Timestamp,
                count: 2 * MOST,
            });
            let usages = [
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            ];
            let buffer = |usage| {
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("passes"),
                    size: u64::from(MOST) * 16,
                    usage,
                    mapped_at_creation: false,
                })
            };
            (set, usages.map(buffer))
        });
        Timed(Some((set.clone(), at)))
    }

    /// How often something was drawn in the last pass that was asked for.
    pub fn drew(&self, draws: u64) {
        if self.passes.runs.get()
            && let Some(last) = self.passes.list.borrow_mut().last_mut()
        {
            last.draws += draws;
        }
    }

    /// The parts of the last picture that was measured, each only once.
    #[must_use]
    pub fn passes(&self) -> Vec<Pass> {
        // When that fails the card is gone, and somebody else says so.
        let _ = self.trouble.poll(&self.device, wgpu::PollType::Poll);
        let last = self.passes.last.lock();
        last.unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn read_times(&self) {
        let list = self.passes.list.take();
        let count = list.len().min(MOST as usize) as u32;
        let last = Arc::clone(&self.passes.last);
        let tell = move |list: Vec<Pass>| {
            let mut all: Vec<Pass> = Vec::new();
            for one in list {
                match all.iter_mut().find(|is| is.name == one.name) {
                    Some(is) => {
                        is.draws += one.draws;
                        is.ms = is.ms.zip(one.ms).map(|(a, b)| a + b);
                    }
                    None => all.push(one),
                }
            }
            *last.lock().unwrap_or_else(PoisonError::into_inner) = all;
        };
        // While it is being read nobody can write there, so the next picture gets its own.
        let Some((set, [there, read])) = self.passes.card.take() else {
            return tell(list);
        };
        let mut work = self.device.create_command_encoder(&Default::default());
        work.resolve_query_set(&set, 0..2 * count, &there, 0);
        let size = u64::from(count) * 16;
        work.copy_buffer_to_buffer(&there, 0, &read, 0, size);
        self.queue.submit([work.finish()]);
        let tick = f64::from(self.queue.get_timestamp_period()) / 1e6;
        let theirs = read.clone();
        read.map_async(wgpu::MapMode::Read, 0..size, move |is| {
            let mut list = list;
            let bytes = is.ok().and_then(|()| theirs.get_mapped_range(0..size).ok());
            if let Some(bytes) = bytes {
                for (one, times) in list.iter_mut().zip(bytes.as_chunks::<16>().0) {
                    let [from, to] = [0, 8].map(|at| {
                        let bytes = times[at..at + 8].iter().rev();
                        bytes.fold(0_u64, |all, byte| all << 8 | u64::from(*byte))
                    });
                    one.ms = Some(to.saturating_sub(from) as f64 * tick);
                }
            }
            tell(list);
        });
    }
}
