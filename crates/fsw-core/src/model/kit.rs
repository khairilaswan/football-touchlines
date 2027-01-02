//! What a club wears: colours and a pattern, and how the kit is cut and
//! printed. Everything in [`KitDetails`] has a value that means "as the
//! game always drew it", and only what differs from that is written down,
//! so kits of older saves and recordings look the same as before.

use serde::{Deserialize, Serialize};

fn usual<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KitPattern {
    Plain,
    Stripes,
    Hoops,
    Halves,
    Sash,
    Chevron,
    Pinstripes,
    /// Sleeves in the detail colour. New kits say so with [`KitDetails::sleeves`].
    ContrastSleeves,
    WideStripes,
    CentreStripe,
    ChestBand,
    Quarters,
    Checks,
    Diamonds,
    Diagonals,
    Zigzag,
    Yoke,
    Fade,
}

/// The patterns that the made-up clubs of a new world get. Adding one here
/// changes every generated world.
pub const WORLD_PATTERNS: [KitPattern; 8] = [
    KitPattern::Plain,
    KitPattern::Stripes,
    KitPattern::Hoops,
    KitPattern::Halves,
    KitPattern::Sash,
    KitPattern::Chevron,
    KitPattern::Pinstripes,
    KitPattern::ContrastSleeves,
];

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Collar {
    #[default]
    Crew,
    VNeck,
    /// A V with a panel of the collar's colour in it.
    VInsert,
    Polo,
    /// A low band that stands up around the neck.
    Stand,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShortsStyle {
    /// A thin line down the side.
    #[default]
    Piping,
    Plain,
    /// A wide panel down the side.
    Panel,
    /// A band along the hem.
    Hem,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SocksStyle {
    /// Two thin bands near the top.
    #[default]
    Bands,
    Plain,
    Hoops,
    /// The turned-over top in the detail colour.
    Top,
    /// One broad band around the calf.
    Calf,
}

/// The shape of the numbers on the shirt and the shorts.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NumberStyle {
    #[default]
    Block,
    /// Cut corners, as on old college shirts.
    College,
    Rounded,
    /// A thin line inside every stroke.
    Inline,
    /// Slanted, with pointed ends.
    Sharp,
    Stencil,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SponsorPlace {
    #[default]
    Middle,
    High,
    Low,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SponsorSize {
    Small,
    #[default]
    Regular,
    Large,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CrestPlace {
    /// On the heart.
    #[default]
    Left,
    Centre,
}

/// How a kit is cut and printed.
///
/// A colour here is `#rrggbb`, or `main` or `trim` to go along with the
/// kit's own two colours, or `none` where the part can be left out, or empty
/// for the usual.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct KitDetails {
    /// The colour of the pattern. Usually the detail colour.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pattern_colour: String,
    /// A thin line around the pattern. Usually none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pattern_edge: String,
    /// No pattern on the back, where the name and number go.
    #[serde(skip_serializing_if = "usual")]
    pub plain_back: bool,
    #[serde(skip_serializing_if = "usual")]
    pub collar: Collar,
    /// Usually the detail colour.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub collar_colour: String,
    /// Usually the same as the body, pattern included.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sleeves: String,
    /// Usually the detail colour.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cuffs: String,
    /// Panels from the armpit to the hem. Usually none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sides: String,
    /// The line along the seams. Usually the detail colour.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub piping: String,
    #[serde(skip_serializing_if = "usual")]
    pub shorts_style: ShortsStyle,
    /// Usually the detail colour.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub shorts_trim: String,
    #[serde(skip_serializing_if = "usual")]
    pub socks_style: SocksStyle,
    /// Usually the detail colour.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub socks_trim: String,
    #[serde(skip_serializing_if = "usual")]
    pub number_style: NumberStyle,
    /// Usually the detail colour, or black or white where that is hard to read.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number_colour: String,
    /// The line around the number. Usually the shirt colour.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number_edge: String,
    #[serde(skip_serializing_if = "usual")]
    pub sponsor_place: SponsorPlace,
    #[serde(skip_serializing_if = "usual")]
    pub sponsor_size: SponsorSize,
    /// The logo in one colour. Usually its own colours.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sponsor_colour: String,
    #[serde(skip_serializing_if = "usual")]
    pub crest_place: CrestPlace,
}

impl KitDetails {
    pub fn is_usual(&self) -> bool {
        usual(self)
    }

    /// Every colour, with whether the part can be left out.
    pub fn colours(&self) -> [(&str, bool); 12] {
        [
            (&self.pattern_colour, false),
            (&self.pattern_edge, true),
            (&self.collar_colour, false),
            (&self.sleeves, false),
            (&self.cuffs, true),
            (&self.sides, true),
            (&self.piping, true),
            (&self.shorts_trim, false),
            (&self.socks_trim, false),
            (&self.number_colour, false),
            (&self.number_edge, true),
            (&self.sponsor_colour, false),
        ]
    }
}

pub fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Kit {
    pub primary: String,
    pub secondary: String,
    pub pattern: KitPattern,
    /// Shorts colour (#rrggbb); empty means the secondary colour.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shorts: String,
    /// Socks colour; empty means the primary colour.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub socks: String,
    #[serde(default, skip_serializing_if = "KitDetails::is_usual")]
    pub details: KitDetails,
}

impl Kit {
    pub fn new(primary: String, secondary: String, pattern: KitPattern) -> Kit {
        Kit { primary, secondary, pattern, shorts: String::new(), socks: String::new(), details: KitDetails::default() }
    }

    pub fn shorts_colour(&self) -> &str {
        if self.shorts.is_empty() {
            &self.secondary
        } else {
            &self.shorts
        }
    }

    pub fn socks_colour(&self) -> &str {
        if self.socks.is_empty() {
            &self.primary
        } else {
            &self.socks
        }
    }

    /// The colour that a part of [`KitDetails`] stands for: `usual` where it
    /// says nothing, and `None` where it is left out.
    pub fn colour<'a>(&'a self, detail: &'a str, usual: &'a str) -> Option<&'a str> {
        match detail {
            "" => Some(usual),
            "main" => Some(&self.primary),
            "trim" => Some(&self.secondary),
            "none" => None,
            hex => Some(hex),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kit_of_an_older_save_reads_and_writes_as_it_was() {
        let old = r##"{"primary":"#c8102e","secondary":"#ffffff","pattern":"contrast_sleeves","socks":"#111111"}"##;
        let kit: Kit = serde_json::from_str(old).unwrap();
        assert!(kit.details.is_usual());
        assert_eq!(serde_json::to_string(&kit).unwrap(), old);
    }

    #[test]
    fn only_what_is_unusual_about_a_kit_is_written_down() {
        let mut kit = Kit::new("#c8102e".into(), "#ffffff".into(), KitPattern::WideStripes);
        kit.details.collar = Collar::VNeck;
        kit.details.sides = "trim".into();
        let text = serde_json::to_string(&kit).unwrap();
        assert!(text.ends_with(r#""pattern":"wide_stripes","details":{"collar":"v_neck","sides":"trim"}}"#), "{text}");
        assert_eq!(serde_json::from_str::<Kit>(&text).unwrap(), kit);
        assert_eq!(kit.colour(&kit.details.sides, ""), Some("#ffffff"));
        assert_eq!(kit.colour("none", "#000000"), None);
    }
}
