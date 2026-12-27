//! What a frame of a film is called: hours, minutes, seconds and frames. And reading what people
//! type for a moment.
//!
//! Every second has the same whole number of names, so at 29.97 they fall behind the clock. With
//! drop frame each minute that does not end in 0 leaves its first names out: `;00` and `;01`, and
//! at 59.94 also `;02` and `;03`. No frame is left out.

use crate::time::{FLICKS_PER_SECOND, FrameRate, Time};

/// What the frames of a film are called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timecode {
    rate: FrameRate,
    /// Which frame since midnight the first one is.
    start: i128,
    /// The hours that the name of the first frame begins with.
    hours: i128,
    drop: bool,
}

/// What was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Typed {
    /// The nearest frame, from the first one of the film.
    pub frame: i64,
    /// When that begins, or what was typed exactly.
    pub t: Time,
    /// Whether there is no frame with the name that was written, so that this is the first one of
    /// its minute.
    pub fixed: bool,
}

/// What `+` and `-` in front of what somebody typed mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// So much later or earlier than what is there now.
    From(Time),
    /// So much more than what is there now, but with `-` it is below 0 itself.
    Its(Time),
}

/// Why something could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    /// For people.
    pub say: String,
    /// What can be written instead.
    pub fix: String,
    /// Whether it says something, but nothing that there is room for.
    pub too_far: bool,
}

pub(crate) type Read<T> = Result<T, Unread>;

pub(crate) fn no<T>(say: impl Into<String>, fix: impl Into<String>) -> Read<T> {
    let (say, fix, too_far) = (say.into(), fix.into(), false);
    Err(Unread { say, fix, too_far })
}

pub(crate) fn too_far() -> Unread {
    let say = "that is further away than time goes".into();
    let fix = "write a smaller number".into();
    let too_far = true;
    Unread { say, fix, too_far }
}

/// Numbers as they were written: hours, minutes, seconds, frames.
struct Written {
    all: [i128; 4],
    /// Whether the hours are there.
    hours: bool,
    /// Whether the frames come after `;`. `None` without anything in between.
    drop: Option<bool>,
}

/// One of the things that are multiplied or divided.
enum Part {
    /// Digits alone: the numbers of a timecode, or how many times something else.
    Digits(Written, f64),
    Colons(Written),
    /// Seconds without a word, or how many times something else.
    Decimal(f64),
    Frames(f64),
    Seconds(f64),
    /// What is in brackets, and the number it is when nothing in there says a time.
    Group(Sum, Option<f64>),
}

impl Part {
    /// How many times something else.
    fn number(&self) -> Option<f64> {
        match *self {
            Self::Digits(_, x) | Self::Decimal(x) => Some(x),
            Self::Group(_, x) => x,
            _ => None,
        }
    }
}

/// Frames alone stay exact.
#[derive(Clone, Copy, Default)]
struct Sum {
    frames: i128,
    flicks: f64,
}

impl Sum {
    fn add(&mut self, frames: i128) -> Read<()> {
        let all = self.frames.checked_add(frames);
        self.frames = all.ok_or_else(too_far)?;
        Ok(())
    }
}

/// How many names a second has: 30 at 29.97.
fn names_of(rate: FrameRate) -> i128 {
    let [frames, seconds] = [rate.frames, rate.seconds].map(|x| i128::from(x.get()));
    ((2 * frames + seconds) / (2 * seconds)).max(1)
}

/// How many names a minute leaves out with drop frame. 0 where there is no such thing.
fn left_out(rate: FrameRate) -> i128 {
    let [frames, seconds] = [rate.frames, rate.seconds].map(|x| i128::from(x.get()));
    match frames * 1001 {
        x if x == 30_000 * seconds => 2,
        x if x == 60_000 * seconds => 4,
        _ => 0,
    }
}

/// How many digits the frames have at least.
fn digits(names: i128) -> usize {
    (names - 1).to_string().len().max(2)
}

impl Timecode {
    /// The names of a film whose first frame is called `start`, like `01:00:00:00`, or
    /// `01:00:00;00` with drop frame.
    ///
    /// # Errors
    /// When no frame has that name at this rate.
    pub fn new(start: &str, rate: FrameRate) -> Read<Self> {
        let is = Self::midnight(rate);
        let form = start.replace(|c: char| c.is_ascii_digit(), "0");
        let rest = form.strip_prefix("00:00:00:");
        let rest = rest.or_else(|| form.strip_prefix("00:00:00;"));
        let most = digits(names_of(rate));
        if !rest.is_some_and(|x| (2..=most).contains(&x.len()) && x.trim_matches('0').is_empty()) {
            let say = "it is hours, minutes, seconds and frames, with two digits each";
            return no(say, "write it like 01:00:00:00");
        }
        let (is, fixed) = is.starting(&is.colons(start)?)?;
        if fixed {
            let say = "it is left out in drop frame";
            return no(say, format!("write {}", is.write(0)));
        }
        Ok(is)
    }

    /// The names of a film that begins at 0, without drop frame.
    #[must_use]
    pub fn midnight(rate: FrameRate) -> Self {
        let (start, hours, drop) = (0, 0, false);
        Self {
            rate,
            start,
            hours,
            drop,
        }
    }

    /// What frame `frame` of the film is called. Before midnight it begins with `-`, and after a
    /// day the hours go on.
    #[must_use]
    pub fn write(self, frame: i64) -> String {
        let names = names_of(self.rate);
        let at = i128::from(frame) + self.start;
        let mut n = at.abs();
        if self.drop {
            let out = left_out(self.rate);
            let (ten, rest) = (600 * names - 9 * out, n % (600 * names - 9 * out));
            // The first of ten minutes has all of its names.
            let minutes = (rest - 60 * names).div_euclid(60 * names - out) + 1;
            n += out * (9 * (n / ten) + minutes.max(0));
        }
        let (minus, last) = (
            if at < 0 { "-" } else { "" },
            if self.drop { ';' } else { ':' },
        );
        let (seconds, width) = (n / names, digits(names));
        let [h, m, s, f] = [seconds / 3600, seconds / 60 % 60, seconds % 60, n % names];
        format!("{minus}{h:02}:{m:02}:{s:02}{last}{f:0width$}")
    }

    /// For whoever writes it down as numbers: which frame since midnight the frame `frame` of the
    /// film is, how many names a second has, and whether that is with drop frame.
    #[must_use]
    pub fn count(self, frame: i64) -> (i128, i128, bool) {
        let at = i128::from(frame) + self.start;
        (at, names_of(self.rate), self.drop)
    }

    /// The same start at another rate, when it has no frame of that name: as far into its second.
    /// `None` when nothing has to change, or when it was wrong before.
    #[must_use]
    pub fn moved(start: &str, from: FrameRate, to: FrameRate) -> Option<String> {
        Self::new(start, from).ok()?;
        Self::new(start, to).err()?;
        let mut is = Self::midnight(from).colons(start).ok()?;
        is.all[3] = is.all[3] * names_of(to) / names_of(from);
        is.drop = is.drop.map(|drop| drop && left_out(to) > 0);
        Some(Self::midnight(to).starting(&is).ok()?.0.write(0))
    }

    /// Reads the name of a first frame, and writes it as [`Timecode::new`] takes it. Digits alone
    /// keep the drop frame of this one. It also says whether there is no frame of that name, as
    /// in [`Typed`].
    ///
    /// # Errors
    /// When it is no such name.
    pub fn read_start(self, text: &str) -> Read<(String, bool)> {
        let text = plain(text);
        let mut rest = text.trim();
        let is = match self.part(&mut rest, 0) {
            Ok(Part::Digits(is, _) | Part::Colons(is)) if rest.is_empty() => is,
            Err(why) if text.contains(':') => return Err(why),
            _ => {
                let say = "a start is one timecode and nothing else";
                return no(say, "write it like 01:00:00:00");
            }
        };
        let (is, fixed) = self.starting(&is)?;
        if is.hours > 99 {
            return Err(too_far());
        }
        Ok((is.write(0), fixed))
    }

    /// Reads what somebody typed: `7:05`, `705`, `7.2s`, `173f`, `3.2+0.5`, `(1s+5f)*2`. With `+`
    /// or `-` in front it goes on from `now`.
    ///
    /// # Errors
    /// When it says no moment.
    pub fn read(self, text: &str, now: Time) -> Read<Typed> {
        let now = self.rate.start_of(self.rate.nearest_frame(now));
        let typed = self.read_exactly(text, Sign::From(now))?;
        let t = self.begins(typed.frame)?;
        Ok(Typed { t, ..typed })
    }

    /// The same names for something that begins at 0, like a scene.
    #[must_use]
    pub fn from_zero(self) -> Self {
        let (start, hours) = (0, 0);
        Self {
            start,
            hours,
            ..self
        }
    }

    /// When a frame begins, as long as there is room for that.
    fn begins(self, frame: i64) -> Read<Time> {
        match self.rate.start_of(frame) {
            t if [i64::MIN, i64::MAX].contains(&t.flicks()) => Err(too_far()),
            t => Ok(t),
        }
    }

    /// Reads the same, but it does not go to the nearest frame: `7.2s` is exactly that.
    ///
    /// # Errors
    /// When it says no time.
    pub fn read_exactly(self, text: &str, signs: Sign) -> Read<Typed> {
        let text = plain(text);
        let opened = opened(text.trim());
        let text = opened.as_str();
        let (mut sum, mut fixed) = (Sum::default(), false);
        let mut rest = text;
        let mut sign = sign_of(&mut rest);
        let first = self.product(&mut rest, 0)?;
        match &first[..] {
            // The name of a frame, and not how long something is.
            [(Part::Digits(is, _) | Part::Colons(is), _)]
                if sign.is_none() || (sign == Some(-1) && is.hours && is.drop.is_some()) =>
            {
                let [h, m, s, f] = is.all;
                let h = if is.hours { h } else { self.hours };
                let frames;
                (frames, fixed) = self.frames([h, m, s, f]);
                sum.frames = i128::from(sign.unwrap_or(1)) * frames - self.start;
            }
            _ => {
                if let (Some(_), Sign::From(now)) | (Some(1), Sign::Its(now)) = (sign, signs) {
                    let frame = self.rate.nearest_frame(now);
                    let begins = self.rate.start_of(frame).flicks();
                    sum.frames = i128::from(frame);
                    sum.flicks = now.flicks().saturating_sub(begins) as f64;
                }
                self.add(&mut sum, sign.unwrap_or(1), first)?;
            }
        }
        while !rest.is_empty() {
            sign = sign_of(&mut rest);
            let Some(sign) = sign else {
                return unreadable(text);
            };
            let next = self.product(&mut rest, 0)?;
            self.add(&mut sum, sign, next)?;
        }
        let mut frame = i64::try_from(sum.frames).map_err(|_| too_far())?;
        let mut t = self.begins(frame)?;
        if sum.flicks != 0.0 {
            // What is no number at all by now is as far away as what does not fit.
            let more = Some(sum.flicks).filter(|x| x.is_finite());
            let more = more.ok_or_else(too_far)?.round() as i128;
            let flicks = i64::try_from(more.saturating_add(i128::from(t.flicks())));
            t = Time::from_flicks(flicks.map_err(|_| too_far())?);
            frame = self.rate.nearest_frame(t);
        }
        Ok(Typed { frame, t, fixed })
    }

    /// The film whose first frame has this name, and whether that is another one than was written.
    fn starting(self, is: &Written) -> Read<(Self, bool)> {
        let drop = is.drop.unwrap_or(self.drop);
        if drop && left_out(self.rate) == 0 {
            let say = "drop frame is only for 29.97 and 59.94";
            return no(say, "write : in front of the frames");
        }
        let mut is_now = Self { drop, ..self };
        let fixed;
        (is_now.start, fixed) = is_now.frames(is.all);
        is_now.hours = self.numbers(is.all) / (3600 * names_of(self.rate));
        Ok((is_now, fixed))
    }

    /// How many names there are before this one, when none is left out.
    fn numbers(self, [h, m, s, f]: [i128; 4]) -> i128 {
        ((h * 60 + m) * 60 + s) * names_of(self.rate) + f
    }

    /// Which frame since midnight that is, and whether its name is one that is left out.
    fn frames(self, is: [i128; 4]) -> (i128, bool) {
        let numbers = self.numbers(is);
        if !self.drop {
            return (numbers, false);
        }
        let (out, minute) = (left_out(self.rate), 60 * names_of(self.rate));
        let (minutes, rest) = (numbers / minute, numbers % minute);
        let fixed = minutes % 10 != 0 && rest < out;
        let frames = numbers - out * (minutes - minutes / 10);
        (frames + if fixed { out - rest } else { 0 }, fixed)
    }

    /// Takes what is multiplied and divided from the front, each with whether it divides.
    fn product(self, rest: &mut &str, deep: usize) -> Read<Vec<(Part, bool)>> {
        let mut all = vec![(self.part(rest, deep)?, false)];
        while let Some(after) = rest.strip_prefix(['*', '/']) {
            let over = rest.starts_with('/');
            *rest = after.trim_start();
            all.push((self.part(rest, deep)?, over));
        }
        Ok(all)
    }

    /// Takes what is behind `(` from the front, with the `)`. In there nothing is the name of a
    /// frame: `7:05` is so long.
    fn group(self, rest: &mut &str, deep: usize) -> Read<Part> {
        let deep = deeper(deep)?;
        let (mut sum, mut number) = (Sum::default(), Some(0.0));
        let mut next = sign_of(rest).or(Some(1));
        while let Some(sign) = next {
            let all = self.product(rest, deep)?;
            let times = all.iter().try_fold(1.0, |x, (by, over)| {
                let by = by.number()?;
                Some(if *over { x / by } else { x * by })
            });
            number = number.zip(times).map(|(sum, x)| sum + f64::from(sign) * x);
            self.add(&mut sum, sign, all)?;
            next = sign_of(rest);
        }
        if closes(rest)? {
            return Ok(Part::Group(sum, number));
        }
        unreadable(rest)
    }

    /// One of them is a time, and the first when none says so. All others are numbers.
    fn add(self, sum: &mut Sum, sign: i8, all: Vec<(Part, bool)>) -> Read<()> {
        let is_time = |part: &Part| part.number().is_none();
        let time = all.iter().position(|(part, _)| is_time(part)).unwrap_or(0);
        if all[time].1 {
            return no("nothing can be divided by a time", "divide by a number");
        }
        if all[time + 1..].iter().any(|(part, _)| is_time(part)) {
            let say = "a time cannot be multiplied or divided by another one";
            return no(say, "take a number without a word");
        }
        let fps = f64::from(self.rate.frames.get()) / f64::from(self.rate.seconds.get());
        let (mut frames, mut flicks) = match &all[time].0 {
            Part::Frames(x) => (*x, 0.0),
            Part::Seconds(x) | Part::Decimal(x) => (0.0, x * FLICKS_PER_SECOND as f64),
            exact => {
                let is = match exact {
                    Part::Digits(is, _) | Part::Colons(is) => Sum {
                        frames: self.frames(is.all).0,
                        flicks: 0.0,
                    },
                    Part::Group(is, _) => *is,
                    _ => Sum::default(),
                };
                if all.len() == 1 {
                    sum.flicks += f64::from(sign) * is.flicks;
                    return sum.add(i128::from(sign) * is.frames);
                }
                (is.frames as f64, is.flicks)
            }
        };
        let mut times = f64::from(sign);
        for (at, (by, over)) in all.iter().enumerate() {
            let (Some(by), true) = (by.number(), at != time) else {
                continue;
            };
            if *over && by == 0.0 {
                return no("nothing can be divided by 0", "divide by another number");
            }
            times = if *over { times / by } else { times * by };
        }
        (frames, flicks) = (frames * times, flicks * times);
        // Up to there an `f64` says every whole number.
        if frames.fract() == 0.0 && frames.abs() < 9e15 {
            sum.add(frames as i128)?;
        } else {
            flicks += frames / fps * FLICKS_PER_SECOND as f64;
        }
        sum.flicks += flicks.round();
        Ok(())
    }

    /// Takes a number with what belongs to it from the front, and the spaces behind it.
    fn part(self, rest: &mut &str, deep: usize) -> Read<Part> {
        let all = *rest;
        if let Some(after) = all.strip_prefix('(') {
            *rest = after.trim_start();
            return self.group(rest, deep);
        }
        let end = |text: &str, is: fn(char) -> bool| text.find(|c| !is(c)).unwrap_or(text.len());
        let (number, after) = all.split_at(end(all, |c| {
            c.is_ascii_digit() || matches!(c, '.' | ':' | ';')
        }));
        let after = after.trim_start();
        let (word, after) = after.split_at(end(after, char::is_alphabetic));
        *rest = after.trim_start();
        if number.contains([':', ';']) && word.is_empty() {
            return Ok(Part::Colons(self.colons(number)?));
        }
        let x = match number.contains(|c: char| c.is_ascii_digit()) {
            true => number.parse::<f64>().ok(),
            false => None,
        };
        let Some(x) = x else {
            return unreadable(all);
        };
        if !x.is_finite() {
            return Err(too_far());
        }
        Ok(match word {
            "" if number.contains('.') => Part::Decimal(x),
            "" => {
                let frames = digits(names_of(self.rate));
                let mut left = number;
                let mut take = |count: usize| {
                    let (more, last) = left.split_at(left.len().saturating_sub(count));
                    left = more;
                    read_whole(last)
                };
                let (f, s, m) = (take(frames)?, take(2)?, take(2)?);
                let h = read_whole(left)?;
                let is = Written {
                    all: [h, m, s, f],
                    hours: !left.is_empty(),
                    drop: None,
                };
                Part::Digits(is, x)
            }
            "s" | "sec" | "초" => Part::Seconds(x),
            "min" | "분" => Part::Seconds(x * 60.0),
            "f" | "fr" | "frame" | "frames" | "장" | "프레임" => Part::Frames(x),
            _ => return no(format!("\"{word}\" is not known here"), EXAMPLES),
        })
    }

    /// Reads numbers with colons in between, from the right. Only the first can be greater than
    /// what fits.
    fn colons(self, text: &str) -> Read<Written> {
        let (more, last) = match text.rsplit_once([':', ';']) {
            Some(both) => both,
            None => return unreadable(text),
        };
        let drop = Some(text.as_bytes()[more.len()] == b';');
        let before: Vec<&str> = more.split(':').collect();
        let numbers: Vec<&str> = before.iter().copied().chain([last]).collect();
        let is_number = |x: &&str| !x.is_empty() && x.bytes().all(|x| x.is_ascii_digit());
        if numbers.len() > 4 || !numbers.iter().all(is_number) {
            return unreadable(text);
        }
        let mut all = [0; 4];
        let empty = 4 - numbers.len();
        for (to, x) in all[empty..].iter_mut().zip(&numbers) {
            *to = read_whole(x)?;
        }
        let names = names_of(self.rate);
        for (at, what) in [(1, "minutes"), (2, "seconds")] {
            if at > empty && all[at] > 59 {
                let example = "write it like 01:00:00:00";
                return no(format!("{what} go to 59"), example);
            }
        }
        if all[3] >= names {
            let [frames, seconds] =
                [self.rate.frames, self.rate.seconds].map(|x| f64::from(x.get()));
            let a_second = (frames / seconds * 1000.0).round() / 1000.0;
            let say = format!(
                "there is no frame {} at {a_second} frames per second",
                all[3]
            );
            return no(say, format!("frames go from 0 to {}", names - 1));
        }
        let hours = empty == 0;
        Ok(Written { all, hours, drop })
    }
}

const EXAMPLES: &str = "write it like 7:05, 705, +12, 7.2s or (1s+5f)*2";

fn unreadable<T>(text: &str) -> Read<T> {
    no(format!("\"{}\" is no time", text.trim()), EXAMPLES)
}

/// Without the brackets around what comes first, which mean nothing there: `(7:05+1s)-3f`.
fn opened(text: &str) -> String {
    let mut text = text.to_owned();
    for _ in 0..DEEPEST {
        let mut deep = 0;
        let end = text.find(|c| {
            deep += i32::from(c == '(') - i32::from(c == ')');
            deep == 0
        });
        let Some((end, inside)) = end.and_then(|end| Some((end, text.strip_prefix('(')?))) else {
            break;
        };
        let after = text[end..].strip_prefix(')').unwrap_or("").trim_start();
        if !after.is_empty() && !after.starts_with(['+', '-']) {
            break;
        }
        text = format!("{}{after}", inside[..end - 1].trim());
    }
    text
}

/// So many brackets can be in each other. More would need a deep stack.
const DEEPEST: usize = 32;

/// One bracket deeper.
pub(crate) fn deeper(deep: usize) -> Read<usize> {
    if deep >= DEEPEST {
        return no("there are too many brackets in each other", "take fewer");
    }
    Ok(deep + 1)
}

/// Takes `)` from the front. It is false when something else is there.
pub(crate) fn closes(rest: &mut &str) -> Read<bool> {
    let Some(after) = rest.strip_prefix(')') else {
        return match rest.is_empty() {
            true => no("a bracket is not closed", "write ) at the end"),
            false => Ok(false),
        };
    };
    *rest = after.trim_start();
    Ok(true)
}

/// Nothing is 0.
fn read_whole(digits: &str) -> Read<i128> {
    if digits.is_empty() {
        return Ok(0);
    }
    let x = digits.parse::<u64>();
    x.map(i128::from).map_err(|_| too_far())
}

/// Takes `+` or `-` from the front, as 1 or -1.
pub(crate) fn sign_of(rest: &mut &str) -> Option<i8> {
    let after = rest.strip_prefix(['+', '-'])?;
    let sign = if rest.starts_with('-') { -1 } else { 1 };
    *rest = after.trim_start();
    Some(sign)
}

/// The letters of wide keyboards as the ordinary ones, and all of them small.
pub(crate) fn plain(text: &str) -> String {
    let one = |c: char| match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
        '\u{2212}' => '-',
        _ => c,
    };
    text.chars().map(|c| one(c).to_ascii_lowercase()).collect()
}
