//! Reading what people type for an amount: `3.2+0.5`, `50cm`, `(1+2)/4`, `50km/h`, `+12`.

use crate::FrameRate;
use crate::timecode::{Read, no, plain, sign_of};

/// What an amount is of. Each is answered in one unit, and has others that can be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    /// In metres.
    Length,
    /// In degrees.
    Angle,
    /// Of a lens, in millimetres.
    Lens,
    /// Of light, in kelvins.
    Temperature,
    /// In metres in a second. Without a unit it is km/h, because that is what people say.
    Speed,
    /// In seconds.
    Duration,
    /// Without any unit.
    Number,
}

/// What it is called, and how much it is: so many of the unit of the answer in so many.
type Unit = (&'static str, f64, f64);

/// How deep brackets can lie in each other. The stack has an end.
const DEEPEST: usize = 32;

fn too_large<T>() -> Read<T> {
    no("that number is too large", "write a smaller one")
}

impl Amount {
    /// Their names, for whoever asks.
    pub const NAMES: [(&str, Self); 7] = [
        ("length", Self::Length),
        ("angle", Self::Angle),
        ("lens", Self::Lens),
        ("temperature", Self::Temperature),
        ("speed", Self::Speed),
        ("duration", Self::Duration),
        ("number", Self::Number),
    ];

    /// The first one counts where none is written. Frames are not here.
    const fn units(self) -> &'static [Unit] {
        match self {
            Self::Length => &[("m", 1.0, 1.0), ("cm", 1.0, 100.0), ("mm", 1.0, 1000.0)],
            Self::Angle => &[("°", 1.0, 1.0), ("deg", 1.0, 1.0), ("도", 1.0, 1.0)],
            Self::Lens => &[("mm", 1.0, 1.0), ("cm", 10.0, 1.0), ("m", 1000.0, 1.0)],
            Self::Temperature => &[("k", 1.0, 1.0)],
            Self::Speed => &[("km/h", 1.0, 3.6), ("m/s", 1.0, 1.0)],
            Self::Duration => &[
                ("s", 1.0, 1.0),
                ("초", 1.0, 1.0),
                ("ms", 1.0, 1000.0),
                ("min", 60.0, 1.0),
                ("분", 60.0, 1.0),
            ],
            Self::Number => &[],
        }
    }

    const fn examples(self) -> &'static str {
        match self {
            Self::Length => "write it like 3.2, 50cm or +12",
            Self::Angle => "write it like 90, 30° or +12",
            Self::Lens => "write it like 35, 50mm or +12",
            Self::Temperature => "write it like 5600, 3200K or +200",
            Self::Speed => "write it like 50, 50km/h, 14m/s or +12",
            Self::Duration => "write it like 1.5, 200ms, 12f or +2",
            Self::Number => "write it like 3.2, 1/3 or +12",
        }
    }

    /// Reads what somebody typed. A `+` in front of all goes on from `now`, a `-` does not:
    /// that is how a number below 0 begins. Frames are as long as they are in `film`.
    ///
    /// # Errors
    /// When it says no such amount.
    pub fn read(self, text: &str, now: f64, film: Option<FrameRate>) -> Read<f64> {
        let text = plain(text);
        let mut rest = text.trim();
        let more = rest.starts_with('+') && sign_of(&mut rest).is_some();
        let mut reader = Reader {
            of: self,
            film,
            rest,
            deep: 0,
        };
        let sum = reader.sum()?;
        if !reader.rest.is_empty() {
            return self.unreadable(reader.rest);
        }
        let is = self.usual(sum).x + if more { now } else { 0.0 };
        // Never -0.
        Some(is + 0.0)
            .filter(|x| x.is_finite())
            .map_or_else(too_large, Ok)
    }

    /// A number without a unit has the usual one.
    fn usual(self, part: Part) -> Part {
        match self.units().first() {
            Some(&(_, by, over)) if !part.unit => Part {
                x: part.x * by / over,
                unit: true,
            },
            _ => part,
        }
    }

    fn unreadable<T>(self, text: &str) -> Read<T> {
        match text {
            "" => no("something is missing at the end", self.examples()),
            _ => no(format!("\"{text}\" cannot be read here"), self.examples()),
        }
    }
}

/// A number, or so much in the unit of the answer.
#[derive(Clone, Copy)]
struct Part {
    x: f64,
    unit: bool,
}

struct Reader<'a> {
    of: Amount,
    film: Option<FrameRate>,
    /// What is still to read, without spaces in front.
    rest: &'a str,
    deep: usize,
}

impl Reader<'_> {
    fn sum(&mut self) -> Read<Part> {
        let mut sum = self.product()?;
        while let Some(sign) = sign_of(&mut self.rest) {
            let mut next = self.product()?;
            if sum.unit != next.unit {
                (sum, next) = (self.of.usual(sum), self.of.usual(next));
            }
            sum.x += f64::from(sign) * next.x;
        }
        Ok(sum)
    }

    fn product(&mut self) -> Read<Part> {
        let mut all = self.part()?;
        while let Some(after) = self.rest.strip_prefix(['*', '/']) {
            let over = self.rest.starts_with('/');
            self.rest = after.trim_start();
            let by = self.part()?;
            if by.unit && (over || all.unit) {
                let say = match over {
                    true => "nothing can be divided by something with a unit",
                    false => "two things with units cannot be multiplied",
                };
                return no(say, "take a number without a unit");
            }
            if over && by.x == 0.0 {
                return no("nothing can be divided by 0", "divide by another number");
            }
            all.x = if over { all.x / by.x } else { all.x * by.x };
            all.unit |= by.unit;
        }
        Ok(all)
    }

    /// A number or what is in brackets, with the unit behind it.
    fn part(&mut self) -> Read<Part> {
        if let Some(after) = self.rest.strip_prefix('-') {
            self.rest = after.trim_start();
            // One is enough, or a long row of them would need a deep stack.
            if self.rest.starts_with('-') {
                return self.of.unreadable(self.rest);
            }
            let Part { x, unit } = self.part()?;
            return Ok(Part { x: -x, unit });
        }
        let mut part = if let Some(after) = self.rest.strip_prefix('(') {
            self.deep += 1;
            if self.deep > DEEPEST {
                return no("there are too many brackets in each other", "take fewer");
            }
            self.rest = after.trim_start();
            let is = self.sum()?;
            let Some(after) = self.rest.strip_prefix(')') else {
                return match self.rest {
                    "" => no("a bracket is not closed", "write ) at the end"),
                    rest => self.of.unreadable(rest),
                };
            };
            self.rest = after.trim_start();
            self.deep -= 1;
            is
        } else {
            let x = self.number()?;
            Part { x, unit: false }
        };
        if let Some((by, over)) = self.unit()? {
            if part.unit {
                return no("it has two units", "write only one behind it");
            }
            part = Part {
                x: part.x * by / over,
                unit: true,
            };
        }
        Ok(part)
    }

    fn number(&mut self) -> Read<f64> {
        let all = self.rest;
        let digits = |from: usize| {
            let is = |c: char| c.is_ascii_digit();
            from + all[from..].find(|c| !is(c)).unwrap_or(all.len() - from)
        };
        let mut end = digits(0);
        if all[end..].starts_with('.') {
            end = digits(end + 1);
        }
        // `1e3`, but the `e` of a word stays there.
        if let Some(after) = all[end..].strip_prefix('e') {
            let from = end + 1 + usize::from(after.starts_with(['+', '-']));
            if digits(from) > from {
                end = digits(from);
            }
        }
        let Ok(x) = all[..end].parse::<f64>() else {
            return self.of.unreadable(all);
        };
        self.rest = all[end..].trim_start();
        Some(x).filter(|x| x.is_finite()).map_or_else(too_large, Ok)
    }

    /// Takes a unit from the front: what it is multiplied with, and divided by.
    fn unit(&mut self) -> Read<Option<(f64, f64)>> {
        let mut words = self.rest.split(|c: char| !c.is_alphabetic() && c != '°');
        let word = words.next().unwrap_or_default();
        if word.is_empty() {
            return Ok(None);
        }
        // `km/h` is one, and `m/2` is not.
        let word = match self.rest[word.len()..].strip_prefix('/') {
            Some(_) if matches!(words.next(), Some("h" | "s")) => &self.rest[..word.len() + 2],
            _ => word,
        };
        let is = match (word, self.of) {
            ("f" | "장", Amount::Duration) => {
                let Some(film) = self.film else {
                    let say = "how long a frame is depends on the film";
                    return no(say, "write seconds, like 0.5");
                };
                (f64::from(film.seconds.get()), f64::from(film.frames.get()))
            }
            _ => match self.of.units().iter().find(|(name, ..)| *name == word) {
                Some(&(_, by, over)) => (by, over),
                None => return no(format!("\"{word}\" is no unit here"), self.of.examples()),
            },
        };
        self.rest = self.rest[word.len()..].trim_start();
        Ok(Some(is))
    }
}
