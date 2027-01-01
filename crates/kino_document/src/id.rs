use std::fmt;

use crate::field::{Plain, called};
use crate::json::Is;

const LETTERS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// The name of a record that never changes: two letters for its kind, `_`, and a `UUIDv7`
/// as 26 letters. Ids sort by the moment they were made.
// Packed, because lists of ids and changes would otherwise be a quarter gaps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(Rust, packed(8))]
pub struct Id<const KIND: u16>(u128);

macro_rules! ids {
    ($($name:ident $letters:literal)*) => { $(
        #[allow(missing_docs)]
        pub type $name = Id<{ u16::from_be_bytes(*$letters) }>;
    )* };
}
ids! {
    EntityId b"en"
    LocationId b"lo"
    SceneId b"sc"
    PlacementId b"pl"
    TakeId b"tk"
    LayerId b"ly"
    PointId b"pt"
    FilmId b"fi"
    ShotId b"sh"
    SeedId b"sd"
    ClipId b"cl"
    ActId b"ac"
    ChangeId b"ch"
    ContactId b"ct"
    HitId b"ht"
    EventId b"ev"
    BeatId b"bt"
    CrowdId b"cr"
    StorySceneId b"ss"
    ContinuityId b"cn"
    GradeId b"gr"
    SectionId b"se"
    LayerRowId b"lr"
    BusId b"bu"
    TrackId b"tr"
    AlternateId b"al"
    SourceId b"so"
    ShotLayerId b"sl"
    ParkId b"pk"
    TransitionId b"tn"
    TitleId b"cp"
    MarkerId b"mk"
    SoundId b"au"
    LineId b"li"
    VoiceId b"vt"
    ScoreId b"sr"
    EditionId b"ed"
    ApprovalId b"ap"
    NoteId b"nt"
    TaskId b"ts"
    EditId b"md"
    MaterialLayerId b"ml"
    MaskId b"ms"
    CodeId b"cd"
    KnobId b"kn"
    DrawingId b"dr"
    PlateId b"pp"
    ResultId b"re"
    DataId b"da"
}

const LOW: u128 = 0x3fff_ffff_ffff_ffff;

impl<const KIND: u16> Id<KIND> {
    /// A new id. The caller brings the time, in milliseconds since 1970, and 74 random bits:
    /// all of `random` but its first six.
    #[must_use]
    pub fn new(unix_ms: u64, random: [u8; 10]) -> Self {
        let random = random
            .iter()
            .fold(0, |all, byte| all << 8 | u128::from(*byte));
        Self::of_parts(u128::from(unix_ms & 0xffff_ffff_ffff), random)
    }

    fn of_parts(time: u128, random: u128) -> Self {
        let (high, low) = (random >> 62 & 0xfff, random & LOW);
        Self(time << 80 | 7 << 76 | high << 64 | 2 << 62 | low)
    }

    pub(crate) fn bits(self) -> u128 {
        self.0
    }

    pub(crate) fn made_of(time: u128, random: u128) -> Self {
        Self::of_parts(time, random)
    }

    /// `None` when it is not an id of this kind.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let letters = text
            .as_bytes()
            .strip_prefix(&KIND.to_be_bytes())?
            .strip_prefix(b"_")?;
        if letters.len() != 26 || letters[0] > b'7' {
            return None;
        }
        let number = letters.iter().try_fold(0, |all, byte| {
            Some(all << 5 | LETTERS.iter().position(|letter| letter == byte)? as u128)
        })?;
        Some(Self(number))
    }

    /// The `n`th new id that comes from this one, for a record whose ids begin with `kind`.
    /// The same one always gives the same ones, and no two of them are the same.
    #[must_use]
    pub fn nth(self, n: u64, kind: &str) -> String {
        let random = (self.0 >> 64 & 0xfff) << 62 | self.0 & LOW;
        let id = Self::of_parts(self.0 >> 80, random + u128::from(n));
        format!("{kind}{}", &id.to_string()[2..])
    }
}

/// Whether a text looks like the id of a record, of whatever kind.
#[must_use]
pub fn is_id(text: &str) -> bool {
    let kind = text.bytes().take(2).all(|byte| byte.is_ascii_lowercase());
    kind && text
        .get(2..)
        .is_some_and(|rest| EntityId::parse(&format!("en{rest}")).is_some())
}

impl<const KIND: u16> fmt::Display for Id<KIND> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b] = KIND.to_be_bytes().map(char::from);
        write!(f, "{a}{b}_")?;
        (0..26).rev().try_for_each(|i| {
            let letter = LETTERS[(self.0 >> (5 * i) & 31) as usize];
            write!(f, "{}", char::from(letter))
        })
    }
}

impl<const KIND: u16> Plain for Id<KIND> {
    called!("Id" +);
    fn wanted() -> String {
        let [a, b] = KIND.to_be_bytes().map(char::from);
        format!("an id that begins with \"{a}{b}_\"")
    }
    fn of(is: &Is) -> Option<Self> {
        Self::parse(is.text()?)
    }
    fn to(&self) -> Is {
        Is::Text(self.to_string())
    }
}
