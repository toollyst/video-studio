//! One frame as a picture of any size. It is drawn in parts of which each fits on the card, and
//! with as much around each as it takes for it to be the same as in one piece.

use kino_evaluate::{FilmMoment, WholeFrame};
use kino_frame::{Moment, Part};
use kino_gpu::{GpuError, wgpu};
use kino_render::ScenePass;

use super::export::Export;
use super::places::Places;
use super::views::{MOST_PICTURES, Stack};
use super::{Begun, Engine};

/// What somebody wants of a photo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// How many points it has across and down.
    pub size: [u32; 2],
    /// How many points each part has across and down at most, without what is around it.
    pub tile: u32,
    /// How many points are drawn around a part at most. What is blurred or moves further than that
    /// takes more pictures, and dark corners are made smaller, everywhere in the photo.
    pub around: u32,
    /// How many pictures it is the mean of then at least. Of fewer one sees each.
    pub several: u32,
    /// How many points a part has across and down at most, with what is around it. This is what a
    /// card has to have room for.
    pub drawn: u32,
    /// Whether nothing is behind everything. Each point has an opacity then.
    pub is_open: bool,
    /// Whether every color has 16 bits and not 8.
    pub is_deep: bool,
}

/// How the parts of a picture are drawn that is not one for the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Cut {
    pub part: Option<Part>,
    pub is_open: bool,
}

/// A photo, before it is drawn. Its parts lie in rows, and all of a row are equally high.
#[derive(Clone, Debug)]
pub struct Photo {
    /// Which frame of the file it is.
    n: i64,
    wanted: Wanted,
    /// How large a part is at most, and how much is drawn around it.
    tile: u32,
    around: u32,
    stack: Stack,
    is: FilmMoment,
}

/// A part of a photo that is done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// Where it begins, from the left and from the top.
    pub at: [u32; 2],
    /// How many points it has across and down.
    pub size: [u32; 2],
    /// Red, green, blue and opacity of each point, row by row from the top. Those that have two
    /// bytes have the lower one first.
    pub rgba: Vec<u8>,
}

impl Photo {
    /// How many points it has across and down.
    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        self.wanted.size
    }

    /// What is on it.
    #[must_use]
    pub fn shows(&self) -> &FilmMoment {
        &self.is
    }

    /// How many parts there are in a row, and how many rows.
    #[must_use]
    pub fn parts(&self) -> [u32; 2] {
        self.wanted.size.map(|side| side.div_ceil(self.tile))
    }

    /// Of how many pictures it is the mean. These can be more than somebody asked for: what moves
    /// far would not have enough room around a part else.
    #[must_use]
    pub fn pictures(&self) -> u32 {
        self.stack.pictures
    }

    /// Where that part begins, and how large it is. They go from left to right, row after row.
    fn inside(&self, which: u32) -> [[u32; 2]; 2] {
        let [across, _] = self.parts();
        let at = [which % across, which / across].map(|n| n * self.tile);
        let size = [0, 1].map(|i| self.wanted.size[i].saturating_sub(at[i]).min(self.tile));
        [at, size]
    }

    /// What is drawn for it. That is equally large for all of them, or the card would need other
    /// pictures to draw in for each.
    fn drawn(&self, which: u32) -> Part {
        let [at, _] = self.inside(which);
        let whole = self.wanted.size;
        let step = ScenePass::STEP;
        let least = self
            .tile
            .saturating_add(2 * self.around)
            .saturating_add(step);
        // The last ones end with the picture and begin at a whole step too.
        let size = whole.map(|all| match all.checked_sub(least) {
            Some(more) => least + more % step,
            None => all,
        });
        let from = |i: usize| at[i].saturating_sub(self.around) / step * step;
        Part {
            whole,
            at: [0, 1].map(|i| from(i).min(whole[i] - size[i])),
            size,
        }
    }

    fn cut(&self, which: u32) -> Cut {
        let part = Some(self.drawn(which)).filter(|part| part.size != part.whole);
        Cut {
            part,
            is_open: self.wanted.is_open,
        }
    }

    fn format(&self) -> wgpu::TextureFormat {
        match self.wanted.is_deep {
            // Everybody can draw in this one. Half as many bits are not enough for 16 of them.
            true => wgpu::TextureFormat::Rgba32Float,
            false => wgpu::TextureFormat::Rgba8Unorm,
        }
    }
}

impl Export {
    /// A photo of this size, in such parts as `defaults/work.json` says.
    #[must_use]
    pub fn wanted(&self, size: [u32; 2], is_open: bool, is_deep: bool) -> Wanted {
        let usual = &self.project.usual.work().photo;
        let [tile, around, drawn, several] =
            [usual.tile, usual.around, usual.drawn, usual.several].map(|x| x as u32);
        // What is no more than one of the parts is drawn in one piece, whatever its shape is.
        let points = size.map(u64::from).iter().product::<u64>();
        let longer = size[0].max(size[1]);
        let whole = (points <= u64::from(drawn).pow(2)).then_some(longer);
        Wanted {
            size,
            tile: whole.unwrap_or(tile),
            around,
            several,
            drawn: whole.map_or(drawn, |longer| longer.max(drawn)),
            is_open,
            is_deep,
        }
    }
}

impl Engine {
    /// Gets ready for the frame `n` of the film as a photo. `None` when there is none. All pictures
    /// on its surfaces should be there, see [`Engine::is_ready`].
    ///
    /// # Errors
    /// When the photo has no size, or a part of it does not fit on the card.
    pub fn photo(
        &mut self,
        export: &Export,
        n: i64,
        wanted: Wanted,
    ) -> Result<Option<Photo>, String> {
        let Wanted { size, tile, .. } = wanted;
        if size.contains(&0) || tile == 0 {
            return Err("it has no size".into());
        }
        let Some(mut frame) = export.at(n) else {
            return Ok(None);
        };
        let mut stack = export.quality;
        let most = self.largest_side().min(wanted.drawn);
        let step = ScenePass::STEP;
        let is_scene = frame.is.scene.is_some();
        self.ready(&mut frame.is.at, is_scene);
        let fits = size.iter().all(|side| *side <= tile.min(most));
        // It begins at a whole step, and it can be a little larger, see [`Photo::drawn`].
        let room = most.saturating_sub(2 * step + 1) / 2;
        let limit = wanted.around.max(step).min(room);
        // Of more pictures each is spread less far, and their mean is the same.
        while let Some(room) = limit.checked_sub(step).filter(|room| !fits && *room > 0) {
            let mut without = stack;
            without.how.ways = 0;
            let far = self.far(export, &mut frame, &without, size) - step;
            let all = stack.pictures;
            if far <= room || all >= MOST_PICTURES {
                break;
            }
            let more = f64::from(all) * f64::from(far) / f64::from(room);
            let more = (more.ceil() as u32).max(all + 1).max(wanted.several);
            stack.pictures = more.min(MOST_PICTURES);
        }
        let needed = self.far(export, &mut frame, &stack, size);
        let around = needed.min(limit);
        if around < needed && !fits {
            let far = f64::from(around.saturating_sub(step)) / f64::from(size[1]);
            let how = &mut stack.how;
            how.within = how.within.min(far);
            how.longest = how.longest.min(far);
            how.widest = how.widest.min(far);
        }
        let tile = if fits {
            tile
        } else {
            tile.min(most.saturating_sub(2 * (around + step)))
        };
        if tile == 0 {
            return Err(format!("only up to {most} points on a side can be drawn"));
        }
        Ok(Some(Photo {
            n,
            wanted,
            tile,
            around: if fits { 0 } else { around },
            stack,
            is: frame.is,
        }))
    }

    /// How far something reaches in the pictures that the photo is the mean of.
    fn far(
        &mut self,
        export: &Export,
        frame: &mut WholeFrame,
        stack: &Stack,
        size: [u32; 2],
    ) -> u32 {
        let (all, is_scene) = (stack.pictures, frame.is.scene.is_some());
        let blurs = Places::new(all).blurs;
        let mut far = None;
        // What moves is not as near all the time.
        for part in [0, all / 2, all - 1].into_iter().filter(|_| all > 1) {
            let Some(mut at) = export.part(frame, [part, all]) else {
                break;
            };
            self.ready(&mut at, is_scene);
            at.moment.camera.blurs = blurs;
            far = far.max(Some(self.around(&at.moment, stack, size)));
        }
        far.unwrap_or_else(|| {
            let moment = &mut frame.is.at.moment;
            let was = std::mem::replace(&mut moment.camera.blurs, blurs);
            let far = self.around(&frame.is.at.moment, stack, size);
            frame.is.at.moment.camera.blurs = was;
            far
        })
    }

    /// See [`ScenePass::around`].
    fn around(&mut self, moment: &Moment, stack: &Stack, size: [u32; 2]) -> u32 {
        let away = self.away.take().unwrap_or_else(|| self.drawing());
        let drawing = self.away.insert(away);
        drawing.scene.set_quality(stack.how);
        let pictures = &self.album.borrow().on_card;
        drawing
            .scene
            .around(&self.gpu, moment, size, (&self.meshes, pictures))
    }

    /// Draws at most so `many` more of the pictures that a part of the photo is the mean of, and
    /// says whether it has them all. See [`Engine::draw_more`].
    pub fn draw_part(&mut self, export: &Export, photo: &Photo, which: u32, many: u32) -> bool {
        let (who, cut, n) = (export.who(), photo.cut(which), photo.n);
        let size = photo.drawn(which).size;
        let is = |one: &Begun| {
            one.n == n && one.size == size && one.cut == cut && one.who.is(&who) && one.is_photo
        };
        let begun = self.begun.take().filter(is);
        let begun = begun.or_else(|| {
            let frame = export.at(n)?;
            let whole = photo.wanted.size;
            let mut one =
                self.begin_part(&who, photo.stack, (frame, n), (size, whole), photo.format());
            (one.cut, one.is_photo) = (cut, true);
            Some(one)
        });
        let Some(mut begun) = begun else {
            return true;
        };
        self.draw_on(&mut begun, &|_, frame, part| export.part(frame, part), many);
        let is_whole = begun.done == photo.stack.pictures;
        self.begun = Some(begun);
        is_whole
    }

    /// That part of the photo. What was drawn of it by [`Engine::draw_part`] is not drawn again.
    /// It fails when the card does.
    pub fn part_of_photo(
        &mut self,
        export: &Export,
        photo: &Photo,
        which: u32,
    ) -> impl Future<Output = Result<Piece, GpuError>> + use<> {
        self.draw_part(export, photo, which, u32::MAX);
        let [at, size] = photo.inside(which);
        let from = photo.drawn(which).at;
        let from = [0, 1].map(|i| at[i] - from[i]);
        let is_deep = photo.wanted.is_deep;
        let begun = self.begun.take();
        let coming = begun.map(|one| self.gpu.bring_part(one.picture, from, size));
        async move {
            let none = || GpuError::NotReadBack("the film has no such frame".into());
            let rgba = coming.ok_or_else(none)?.await?;
            let rgba = if is_deep { in_16_bits(&rgba) } else { rgba };
            Ok(Piece { at, size, rgba })
        }
    }
}

/// Numbers from 0 to 1 in 32 bits each, in 16 bits.
fn in_16_bits(floats: &[u8]) -> Vec<u8> {
    let (all, _) = floats.as_chunks();
    let whole = |x: &[u8; 4]| (f32::from_le_bytes(*x).clamp(0.0, 1.0) * 65535.0 + 0.5) as u16;
    all.iter().flat_map(|x| whole(x).to_le_bytes()).collect()
}
