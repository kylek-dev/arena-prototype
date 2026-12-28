//! How a player looks and is called: appearance, handle, display name,
//! cosmetics and tags, with their bounds.

use super::*;

/// Bounded, identifier-only character appearance choice sent with `Hello` and
/// relayed per seat in [`ServerMessage::Appearances`]. Never carries asset
/// paths, floats, or simulation state; clients validate identifiers against
/// their local kit catalog and fall back to defaults for unknown values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireAppearance {
    pub ancestry: String,
    pub body: String,
    pub skin_tone: String,
    pub hair_color: String,
    /// Beard and stubble colour; clients send the hair colour until one is chosen.
    pub facial_hair_color: String,
    /// Eyebrow colour (protocol 58); clients send the hair colour until one is chosen.
    pub brow_color: String,
    pub eyes: String,
    /// Race build morph weight in percent (`0..=100`, mapped to `0.0..=1.0`).
    pub build: u8,
    /// Muscle in percent (`0..=100`, protocol 58, ADR 0181): how far a body
    /// that has the shape is drawn toward it. Never read by the rules.
    pub muscle: u8,
    /// `(group_id, option_id)` pairs (unique keys, at most [`MAX_APPEARANCE_GROUPS`]).
    pub groups: Vec<(String, String)>,
    /// `(material_slot, variant_id)` pairs (unique keys, at most [`MAX_APPEARANCE_VARIANTS`]).
    pub variants: Vec<(String, String)>,
}

impl WireAppearance {
    /// Strict ASCII identifier check: never permits path separators, dots, whitespace, or empty strings.
    pub fn is_valid_id(id: &str) -> bool {
        !id.is_empty()
            && id.len() <= MAX_APPEARANCE_ID
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }

    /// Validates all identifier lengths, character sets, counts, uniqueness, and morph bounds.
    pub fn is_valid(&self) -> bool {
        if !Self::is_valid_id(&self.ancestry)
            || !Self::is_valid_id(&self.body)
            || !Self::is_valid_id(&self.skin_tone)
            || !Self::is_valid_id(&self.hair_color)
            || !Self::is_valid_id(&self.facial_hair_color)
            || !Self::is_valid_id(&self.brow_color)
            || !Self::is_valid_id(&self.eyes)
            || self.build > 100
            || self.muscle > 100
            || self.groups.len() > MAX_APPEARANCE_GROUPS
            || self.variants.len() > MAX_APPEARANCE_VARIANTS
        {
            return false;
        }
        let valid_pairs = |pairs: &[(String, String)]| {
            for (i, (k, v)) in pairs.iter().enumerate() {
                if !Self::is_valid_id(k) || !Self::is_valid_id(v) {
                    return false;
                }
                if pairs[..i].iter().any(|(prev, _)| prev == k) {
                    return false;
                }
            }
            true
        };
        valid_pairs(&self.groups) && valid_pairs(&self.variants)
    }
}

/// Shortest handle name.
pub const MIN_HANDLE_NAME: usize = 3;
/// Longest handle name, in ASCII characters.
pub const MAX_HANDLE_NAME: usize = 16;
/// Handle numbers run `1..=MAX_HANDLE_NUMBER`, shown with four digits.
pub const MAX_HANDLE_NUMBER: u16 = 9999;

/// A player's `Name#1234` handle (social-identity step 3): a name the player
/// chose (ASCII letters and digits, starting with a letter) and a number the
/// front door assigned so the pair is unique. Fixed size so tickets stay
/// `Copy`; always set by the server, never by a client.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Handle {
    /// The name's bytes, then zeros.
    pub(super) name: [u8; MAX_HANDLE_NAME],
    pub number: u16,
}

impl Handle {
    /// `None` unless `name` is 3–16 ASCII letters and digits starting with a
    /// letter, and `number` is `1..=9999`.
    pub fn new(name: &str, number: u16) -> Option<Self> {
        let bytes = name.as_bytes();
        if !(MIN_HANDLE_NAME..=MAX_HANDLE_NAME).contains(&bytes.len()) {
            return None;
        }
        let mut stored = [0; MAX_HANDLE_NAME];
        stored[..bytes.len()].copy_from_slice(bytes);
        let handle = Self {
            name: stored,
            number,
        };
        handle.is_valid().then_some(handle)
    }

    pub fn name(&self) -> &str {
        let len = self
            .name
            .iter()
            .position(|b| *b == 0)
            .unwrap_or(MAX_HANDLE_NAME);
        std::str::from_utf8(&self.name[..len]).unwrap_or("")
    }

    /// Whether a decoded handle keeps the rules: a valid name, zero padding
    /// only after it, and a number in range.
    pub fn is_valid(&self) -> bool {
        let len = self
            .name
            .iter()
            .position(|b| *b == 0)
            .unwrap_or(MAX_HANDLE_NAME);
        (MIN_HANDLE_NAME..=MAX_HANDLE_NAME).contains(&len)
            && self.name[0].is_ascii_alphabetic()
            && self.name[..len].iter().all(u8::is_ascii_alphanumeric)
            && self.name[len..].iter().all(|b| *b == 0)
            && (1..=MAX_HANDLE_NUMBER).contains(&self.number)
    }
}

impl std::fmt::Display for Handle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}#{:04}", self.name(), self.number)
    }
}

impl std::fmt::Debug for Handle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

/// A player's display name (ADR 0151): the name the game world shows for
/// them instead of their `Name#1234` handle. The same characters and length
/// as a handle's name (3–16 ASCII letters and digits starting with a
/// letter), so it can never read as a handle (no `#`) or as a title (no
/// spaces), but it need not be unique. Always set by the front door, never
/// by a client; fixed size, like [`Handle`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DisplayName {
    /// The name's bytes, then zeros.
    pub(super) name: [u8; MAX_HANDLE_NAME],
}

impl DisplayName {
    /// `None` unless `name` keeps a handle name's rules.
    pub fn new(name: &str) -> Option<Self> {
        Handle::new(name, 1).map(|handle| Self { name: handle.name })
    }

    pub fn as_str(&self) -> &str {
        let len = self
            .name
            .iter()
            .position(|b| *b == 0)
            .unwrap_or(MAX_HANDLE_NAME);
        std::str::from_utf8(&self.name[..len]).unwrap_or("")
    }

    /// Whether a decoded name keeps the rules (as [`Handle::is_valid`]).
    pub fn is_valid(&self) -> bool {
        Handle {
            name: self.name,
            number: 1,
        }
        .is_valid()
    }
}

impl From<Handle> for DisplayName {
    /// A handle's name part: every account's display name until it picks
    /// another, and every guest's (`Guest`).
    fn from(handle: Handle) -> Self {
        Self { name: handle.name }
    }
}

impl std::fmt::Display for DisplayName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::fmt::Debug for DisplayName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

/// Longest cosmetic item id on the wire (a title or a weapon glow,
/// `economy/catalogue.json`).
pub const MAX_ITEM_ID: usize = 32;
/// Most weapons a player wears a glow on: both hands of every class.
pub const MAX_WORN_GLOWS: usize = 2 * Class::ALL.len();

/// Whether `id` may be a cosmetic item's id on the wire: 1 to
/// [`MAX_ITEM_ID`] lowercase ASCII letters, digits and `-`, starting with
/// a letter. Ids only: what an id looks like is the client's data, and an
/// id it does not know shows nothing.
pub fn is_item_id(id: &str) -> bool {
    (1..=MAX_ITEM_ID).contains(&id.len())
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A weapon glow (ADR 0150, "Infusion" in game) a player wears on one
/// hand of one class's weapons.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WornGlow {
    pub class: WireClass,
    /// The off hand; else the main hand.
    pub off: bool,
    /// The glow's item id.
    pub glow: String,
}

/// What other players see of a player beyond their look (ADR 0151, ADR
/// 0150 amended): the display name, the equipped title and the weapon
/// glows worn, as ids. Set by the front door from the account's own
/// records and signed into the ticket, never a client's claim. Cosmetic
/// only: nothing here reaches the rules.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cosmetics {
    /// `None` for a seat joined by a link that names nobody.
    pub name: Option<DisplayName>,
    /// The equipped title's item id.
    pub title: Option<String>,
    /// At most one glow per class and hand, at most [`MAX_WORN_GLOWS`].
    pub glows: Vec<WornGlow>,
}

impl Cosmetics {
    /// Whether decoded cosmetics keep the limits: a valid name, item ids,
    /// and at most one glow per class and hand.
    pub fn is_valid(&self) -> bool {
        self.name.as_ref().is_none_or(DisplayName::is_valid)
            && self.title.as_deref().is_none_or(is_item_id)
            && self.glows.len() <= MAX_WORN_GLOWS
            && self.glows.iter().enumerate().all(|(i, worn)| {
                is_item_id(&worn.glow)
                    && !self.glows[..i]
                        .iter()
                        .any(|before| before.class == worn.class && before.off == worn.off)
            })
    }

    /// The same, wearing only the glows of `class`'s weapons (a match seat
    /// plays one class: the others' glows would never show).
    pub fn for_class(&self, class: Class) -> Self {
        Self {
            name: self.name,
            title: self.title.clone(),
            glows: self
                .glows
                .iter()
                .filter(|worn| worn.class.0 == class)
                .cloned()
                .collect(),
        }
    }
}

/// Marks shown next to a seat's handle, set by the front door from deploy
/// configuration and signed into the ticket (social-identity step 5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Tags {
    /// The account holds the admin role.
    pub admin: bool,
}

pub(super) fn valid_appearances(appearances: &[Option<WireAppearance>]) -> bool {
    let count = appearances.len();
    (2..=MAX_FIGHTERS).contains(&count)
        && count.is_multiple_of(2)
        && appearances
            .iter()
            .all(|look| look.as_ref().is_none_or(WireAppearance::is_valid))
}

pub(super) fn valid_handles(handles: &[Option<Handle>]) -> bool {
    let count = handles.len();
    (2..=MAX_FIGHTERS).contains(&count)
        && count.is_multiple_of(2)
        && handles
            .iter()
            .all(|handle| handle.is_none_or(|h| h.is_valid()))
}
