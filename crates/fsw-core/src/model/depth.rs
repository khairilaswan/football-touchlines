//! World database depth (the P2 and P3 items of the expanded database):
//! personal life, detailed looks and style, career plans, contract and loan
//! clauses, fan culture, club heritage and operations, venue detail, nation
//! profiles and markets, competition detail, city detail, associations,
//! media and agency records.
//!
//! Like `records`, every field is optional or defaulted and flattened into
//! the record it extends, so older worlds load unchanged and the editor
//! shows each field as a plain column. `crate::database` fills what can be
//! worked out and leaves unknowable facts (coordinates, family) empty.

use serde::{Deserialize, Serialize};

use super::{Id, SquadStatus};
use crate::date::Date;

macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $($v:ident => $label:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($v),* }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),*];
            pub fn label(self) -> &'static str {
                match self { $($name::$v => $label),* }
            }
        }
    };
}

// ---------------------------------------------------------------- people

choice!(PersonKind { Player => "Player", Staff => "Staff", Owner => "Owner", Referee => "Referee", Agent => "Agent", Journalist => "Journalist" });

/// A link to any person in the world.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct PersonRef {
    pub kind: PersonKind,
    pub id: Id,
}

choice!(Relation {
    Parent => "Parent", Child => "Child", Sibling => "Sibling", Cousin => "Cousin", Partner => "Partner", Uncle => "Uncle", Nephew => "Nephew",
    Friend => "Friend", Mentor => "Mentor", Protege => "Protégé", FormerTeammate => "Former teammate", Rival => "Rival"
});

/// A family member or personal relationship.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Tie {
    pub relation: Relation,
    pub person: PersonRef,
}

choice!(PublicImage { LowProfile => "Low profile", Respected => "Respected", Popular => "Popular", Celebrity => "Celebrity", Controversial => "Controversial", Disliked => "Disliked" });

/// Life outside football. Flattened into `Identity`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PersonLife {
    /// First language (unset: the main language of the nationality).
    #[serde(default)]
    pub native_language: Option<String>,
    /// The nation the person lives in, and the year they moved there.
    #[serde(default)]
    pub residence: Option<String>,
    #[serde(default)]
    pub resident_since: Option<i32>,
    /// Family members in the world.
    #[serde(default)]
    pub family: Vec<Tie>,
    /// Friends, mentors and rivals in the world.
    #[serde(default)]
    pub relationships: Vec<Tie>,
    #[serde(default)]
    pub favourite_clubs: Vec<Id>,
    #[serde(default)]
    pub disliked_clubs: Vec<Id>,
    #[serde(default)]
    pub favourite_people: Vec<PersonRef>,
    #[serde(default)]
    pub disliked_people: Vec<PersonRef>,
    /// Standing as a person (not as a footballer), 1 to 100.
    #[serde(default)]
    pub personal_reputation: u8,
    #[serde(default)]
    pub public_image: Option<PublicImage>,
    /// Social media followers, thousands.
    #[serde(default)]
    pub followers_k: u32,
}

// ---------------------------------------------------------------- looks

choice!(Undertone { Cool => "Cool", Neutral => "Neutral", Warm => "Warm", Olive => "Olive" });
choice!(Complexion { Even => "Even", Ruddy => "Ruddy", Matte => "Matte", Glowing => "Glowing", Weathered => "Weathered" });
choice!(SkinTexture { Smooth => "Smooth", Normal => "Normal", Rough => "Rough", Pitted => "Pitted" });
choice!(Hairline { Straight => "Straight", Rounded => "Rounded", MShaped => "M-shaped", WidowsPeak => "Widow's peak", Receding => "Receding", High => "High" });
choice!(Parting { None => "None", Left => "Left", Right => "Right", Centre => "Centre" });
choice!(HairAccessory { Headband => "Headband", AliceBand => "Alice band", HairTie => "Hair tie", Bandana => "Bandana" });
choice!(Moustache { None => "None", Pencil => "Pencil", Chevron => "Chevron", Horseshoe => "Horseshoe", Handlebar => "Handlebar", Walrus => "Walrus" });
choice!(Sideburns { None => "None", Short => "Short", Medium => "Medium", Long => "Long", Mutton => "Mutton chops" });
choice!(BrowShape { Straight => "Straight", Arched => "Arched", Rounded => "Rounded", Angled => "Angled", Bushy => "Bushy" });
choice!(Forehead { Low => "Low", Medium => "Medium", High => "High", Broad => "Broad", Sloped => "Sloped" });
choice!(LipShape { Thin => "Thin", Full => "Full", Wide => "Wide", Bow => "Bow-shaped", Downturned => "Downturned" });
choice!(EarShape { Round => "Round", Pointed => "Pointed", Attached => "Attached lobes", Free => "Free lobes", Protruding => "Protruding" });
choice!(Posture { Upright => "Upright", Relaxed => "Relaxed", Hunched => "Hunched", Swaggering => "Swaggering" });
choice!(Gait { Steady => "Steady", Bouncy => "Bouncy", Shuffling => "Shuffling", Long => "Long strides", Brisk => "Brisk" });
choice!(RunStyle { Upright => "Upright", Low => "Low and driving", Gliding => "Gliding", Choppy => "Short steps", Loping => "Loping" });
choice!(BodyPlace { LeftArm => "Left arm", RightArm => "Right arm", Neck => "Neck", Chest => "Chest", Back => "Back", Hand => "Hand", Leg => "Leg", Face => "Face" });

/// A tattoo or scar.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mark {
    pub place: BodyPlace,
    /// 1 (small) to 3 (large); a sleeve is 3 on an arm.
    pub size: u8,
}

/// A change of look, kept for age progression and portrait history.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LookChange {
    pub year: i32,
    /// The appearance field that changed ("hair_colour", "hair_style", ...).
    pub field: String,
    pub from: String,
    pub to: String,
}

/// Finer detail of a face and body. Flattened into `VisualDna`; scales are
/// 1 to 100 with 50 average, and 0 means not filled.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LookDetail {
    #[serde(default)]
    pub undertone: Option<Undertone>,
    #[serde(default)]
    pub complexion: Option<Complexion>,
    #[serde(default)]
    pub skin_texture: Option<SkinTexture>,
    #[serde(default)]
    pub freckles: u8,
    /// Moles and beauty marks on the face.
    #[serde(default)]
    pub moles: u8,
    #[serde(default)]
    pub blemishes: u8,
    #[serde(default)]
    pub scars: Vec<Mark>,
    #[serde(default)]
    pub wrinkles: u8,
    #[serde(default)]
    pub age_spots: u8,
    #[serde(default)]
    pub hairline: Option<Hairline>,
    /// 0 (full head of hair) to 100 (bald).
    #[serde(default)]
    pub baldness: u8,
    /// Hair colour before greying or dye.
    #[serde(default)]
    pub natural_hair_colour: String,
    #[serde(default)]
    pub dyed_hair_colour: Option<String>,
    #[serde(default)]
    pub highlights: bool,
    #[serde(default)]
    pub parting: Option<Parting>,
    #[serde(default)]
    pub hair_accessory: Option<HairAccessory>,
    /// Colour of the headband or bandana, as `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessory_colour: Option<String>,
    /// Share of grey hair, 0 to 100.
    #[serde(default)]
    pub greying: u8,
    #[serde(default)]
    pub beard_density: u8,
    #[serde(default)]
    pub beard_colour: Option<String>,
    #[serde(default)]
    pub moustache: Option<Moustache>,
    #[serde(default)]
    pub sideburns: Option<Sideburns>,
    #[serde(default)]
    pub beard_greying: u8,
    #[serde(default)]
    pub brow_shape: Option<BrowShape>,
    #[serde(default)]
    pub brow_thickness: u8,
    #[serde(default)]
    pub brow_colour: String,
    #[serde(default)]
    pub forehead: Option<Forehead>,
    #[serde(default)]
    pub cheekbones: u8,
    #[serde(default)]
    pub cheek_fullness: u8,
    #[serde(default)]
    pub lip_shape: Option<LipShape>,
    #[serde(default)]
    pub lip_fullness: u8,
    #[serde(default)]
    pub ear_shape: Option<EarShape>,
    #[serde(default)]
    pub ear_size: u8,
    /// 100 is perfectly symmetrical; lower is more asymmetrical.
    #[serde(default)]
    pub symmetry: u8,
    /// Proportions of the face that somebody set by hand.
    #[serde(flatten)]
    pub lines: FaceLines,
    #[serde(default)]
    pub shoulder_width: u8,
    #[serde(default)]
    pub torso_length: u8,
    #[serde(default)]
    pub arm_length: u8,
    #[serde(default)]
    pub leg_length: u8,
    #[serde(default)]
    pub posture: Option<Posture>,
    #[serde(default)]
    pub gait: Option<Gait>,
    #[serde(default)]
    pub run_style: Option<RunStyle>,
    #[serde(default)]
    pub tattoos: Vec<Mark>,
    /// Visible piercings ("left ear", "eyebrow").
    #[serde(default)]
    pub piercings: Vec<String>,
    /// Changes of look over the years, oldest first.
    #[serde(default)]
    pub look_history: Vec<LookChange>,
}

fn unset(v: &u8) -> bool {
    *v == 0
}

/// The proportions of a face. Flattened into `LookDetail`, on the same
/// scale. Almost nobody has them: 0 leaves each one to the face seed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FaceLines {
    #[serde(default, skip_serializing_if = "unset")]
    pub face_width: u8,
    #[serde(default, skip_serializing_if = "unset")]
    pub jaw_width: u8,
    #[serde(default, skip_serializing_if = "unset")]
    pub chin_length: u8,
    #[serde(default, skip_serializing_if = "unset")]
    pub chin_depth: u8,
    #[serde(default, skip_serializing_if = "unset")]
    pub eye_spacing: u8,
    #[serde(default, skip_serializing_if = "unset")]
    pub eye_depth: u8,
    #[serde(default, skip_serializing_if = "unset")]
    pub eye_height: u8,
    #[serde(default, skip_serializing_if = "unset")]
    pub eye_tilt: u8,
    #[serde(default, skip_serializing_if = "unset")]
    pub nose_width: u8,
    #[serde(default, skip_serializing_if = "unset")]
    pub nose_length: u8,
    #[serde(default, skip_serializing_if = "unset")]
    pub nose_bridge: u8,
    #[serde(default, skip_serializing_if = "unset")]
    pub mouth_width: u8,
    /// Corners of the mouth: down or up.
    #[serde(default, skip_serializing_if = "unset")]
    pub mouth_corners: u8,
}

choice!(Frames { Rectangle => "Rectangle", Square => "Square", Round => "Round", Oval => "Oval", Aviator => "Aviator", Browline => "Browline", CatEye => "Cat eye", Rimless => "Rimless" });
choice!(TopKind { Jacket => "Suit", Shirt => "Shirt", Jumper => "Jumper", Zip => "Track top", Hoodie => "Hoodie" });
choice!(TopPattern { Plain => "Plain", Stripes => "Fine stripes", Check => "Check", Marl => "Marl", Hoops => "Chest stripe" });
choice!(TrouserKind { Wool => "Suit trousers", Chino => "Chinos", Denim => "Jeans" });

/// Clothes somebody picked for a person. Colours are `#rrggbb`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Outfit {
    pub top: TopKind,
    pub colour: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<TopPattern>,
    /// Second colour of the pattern or the collar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<String>,
    /// The shirt under a suit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie: Option<String>,
    pub trousers: TrouserKind,
    pub trousers_colour: String,
    pub shoes: String,
}

choice!(ClothingStyle { Casual => "Casual", Smart => "Smart", Sporty => "Sporty", Streetwear => "Streetwear", Designer => "Designer", Classic => "Classic", Understated => "Understated" });
choice!(Eyewear { None => "None", Glasses => "Glasses", Sunglasses => "Sunglasses", Contacts => "Contact lenses" });
choice!(Jewellery { None => "None", Minimal => "Minimal", Chain => "Chain", Rings => "Rings", Earrings => "Earrings", Lots => "Lots" });

/// What a person likes to wear. Flattened into `VisualDna`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PersonalStyle {
    #[serde(default)]
    pub clothing: Option<ClothingStyle>,
    /// The hairstyle and facial hair the person keeps going back to.
    #[serde(default)]
    pub preferred_hair_style: Option<String>,
    #[serde(default)]
    pub preferred_facial_hair: Option<super::FacialHair>,
    #[serde(default)]
    pub eyewear: Option<Eyewear>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frames: Option<Frames>,
    /// Colour of the frames, as `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_colour: Option<String>,
    /// Unset: what the occasion asks for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outfit: Option<Outfit>,
    #[serde(default)]
    pub watch: bool,
    #[serde(default)]
    pub jewellery: Option<Jewellery>,
    #[serde(default)]
    pub favourite_colours: Vec<String>,
}

// ---------------------------------------------------------------- careers

choice!(AfterCareer { Coach => "Coaching", Manager => "Management", Scout => "Scouting", Pundit => "Media work", Director => "Director of football", Business => "Business", Undecided => "Undecided" });
choice!(Objective { WinLeague => "Win a league title", WinCup => "Win a cup", PlayAbroad => "Play abroad", PlayInternational => "Play for the national team", BigMove => "Join a big club", StayLoyal => "Stay at one club", Money => "Earn a big contract", Records => "Break records" });

/// A player's plans. Flattened into `PlayerRecord`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CareerPlans {
    #[serde(default)]
    pub preferred_number: Option<u8>,
    /// The age the player means to retire at.
    #[serde(default)]
    pub retire_at: Option<u8>,
    #[serde(default)]
    pub after_career: Option<AfterCareer>,
    #[serde(default)]
    pub objectives: Vec<Objective>,
    /// A club legend (hall of fame or long service).
    #[serde(default)]
    pub legend: bool,
}

/// Wage and release clauses. Flattened into `ContractTerms`. Unset clauses
/// do nothing.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ContractClauses {
    /// Wage rise on promotion, percent.
    #[serde(default)]
    pub promotion_rise_pct: u8,
    /// Wage cut on relegation, percent.
    #[serde(default)]
    pub relegation_cut_pct: u8,
    /// Release fee that only clubs abroad may pay.
    #[serde(default)]
    pub release_foreign: Option<i64>,
    /// Release fee for clubs in a higher division.
    #[serde(default)]
    pub release_higher_division: Option<i64>,
    /// Release fee that applies after relegation.
    #[serde(default)]
    pub release_on_relegation: Option<i64>,
    /// Release fee that applies if the club misses promotion.
    #[serde(default)]
    pub release_non_promotion: Option<i64>,
    /// Release fee for clubs in continental competition.
    #[serde(default)]
    pub release_international: Option<i64>,
    /// Extra years the club may add.
    #[serde(default)]
    pub club_option_years: u8,
    /// Extra years the player may add.
    #[serde(default)]
    pub player_option_years: u8,
    /// Share of image rights income the player keeps, percent.
    #[serde(default)]
    pub image_rights_pct: u8,
    /// A conditional release fee that has come alive (after relegation or a
    /// missed promotion): any club may pay it until `live_release_until`.
    #[serde(default)]
    pub live_release: Option<i64>,
    #[serde(default)]
    pub live_release_until: Option<Date>,
}

/// Loan clauses. Flattened into `Loan`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LoanClauses {
    /// The parent club may recall the player from this date.
    #[serde(default)]
    pub recall_from: Option<Date>,
    /// A fee the borrower must pay at the end (an obligation, not an option).
    #[serde(default)]
    pub mandatory_buy: Option<i64>,
    /// Playing time the borrower promised.
    #[serde(default)]
    pub playing_time: Option<SquadStatus>,
    /// Fee paid to the parent for each match not played below the promise.
    #[serde(default)]
    pub unused_fee: i64,
    /// Whether he may face his parent club, and in which competitions.
    #[serde(default)]
    pub vs_parent: ParentClause,
    /// A fee per match that lifts the ban; none means a plain ban.
    #[serde(default)]
    pub vs_parent_fee: Option<i64>,
    /// Player's season appearances when the loan began, so loan playing-time
    /// checks measure appearances during the loan spell rather than all season.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_apps: Option<u16>,
    /// Borrowing club's season competitive matches when the loan began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_club_games: Option<u16>,
    /// Parent club squad role before an affiliate loan temporarily placed the
    /// player in the borrower's senior squad (restored on return).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_squad: Option<super::SquadRole>,
}

/// Whether a loanee may play against his parent club. Loans from before the
/// clause existed, and AI loans, bar him in every competition.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ParentClause {
    MayPlay,
    #[default]
    BarredAll,
    BarredLeague,
    BarredCups,
}

impl ParentClause {
    /// Whether the clause covers a competitive fixture (league or not).
    pub fn bars(self, league: bool) -> bool {
        match self {
            ParentClause::MayPlay => false,
            ParentClause::BarredAll => true,
            ParentClause::BarredLeague => league,
            ParentClause::BarredCups => !league,
        }
    }
}

// ---------------------------------------------------------------- clubs

choice!(FanExpectation { Survive => "Stay up", MidTable => "A solid mid-table season", Challenge => "Challenge near the top", Promotion => "Promotion", Title => "Win the title", Dominate => "Win everything" });

/// The make-up of a fan base. Flattened into `Supporters`; percentages of
/// the segments add up to 100.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FanCulture {
    #[serde(default)]
    pub expectation: Option<FanExpectation>,
    /// How much money the fans have, 1 to 100.
    #[serde(default)]
    pub affluence: u8,
    /// How quickly the mood turns, 1 (calm) to 100 (volatile).
    #[serde(default)]
    pub temperament: u8,
    #[serde(default)]
    pub hardcore_pct: u8,
    #[serde(default)]
    pub core_pct: u8,
    #[serde(default)]
    pub family_pct: u8,
    #[serde(default)]
    pub fair_weather_pct: u8,
    #[serde(default)]
    pub corporate_pct: u8,
    #[serde(default)]
    pub casual_pct: u8,
    /// Confidence in the club's direction, 1 to 100 (moves with results).
    #[serde(default)]
    pub confidence: u8,
    /// Mood after recent results and decisions, -100 to 100.
    #[serde(default)]
    pub sentiment: i8,
    /// Change in the fan base last season, percent.
    #[serde(default)]
    pub growth_pct: i8,
    /// Where the club's fans live: nation code and percent.
    #[serde(default)]
    pub distribution: Vec<(String, u8)>,
    /// Organised supporters' groups.
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default)]
    pub season_ticket_holders: u32,
}

choice!(Philosophy { Youth => "Develop young players", Local => "Sign local players", Attacking => "Play attacking football", Possession => "Keep the ball", Counter => "Counter-attack", Physical => "Physical football", Thrifty => "Spend carefully", BigSpender => "Spend big", BuyToSell => "Buy young, sell high", Stability => "Keep the manager" });
choice!(BoardExpectation { Survive => "Avoid relegation", MidTable => "Mid-table", Promotion => "Push for promotion", TopHalf => "Top half", Title => "Win the league", Europe => "Qualify for continental football" });
choice!(TacticalIdentity { Pressing => "High press", Possession => "Possession", Direct => "Direct", Counter => "Counter-attack", Defensive => "Defensive", Wing => "Wing play", Balanced => "Balanced" });
choice!(AffiliationKind { Parent => "Parent club", Feeder => "Feeder club", Partner => "Partner club", Affiliate => "Affiliate", Reserve => "Reserve / B-team", Sister => "Sister club" });

/// A tie between clubs: who it is with and what kind.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Affiliation {
    pub club_id: Id,
    pub kind: AffiliationKind,
    #[serde(default)]
    pub since: Option<i32>,
    /// What the agreement covers ("first option on youngsters", "loans").
    #[serde(default)]
    pub terms: String,
}

/// One of a club's rivalries.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Rivalry {
    pub club_id: Id,
    /// 1 to 100.
    #[serde(default)]
    pub intensity: u8,
    #[serde(default)]
    pub derby: Option<String>,
}

/// Name, history and character of a club. Flattened into `ClubRecord`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClubHeritage {
    /// Former names with the year they were dropped.
    #[serde(default)]
    pub former_names: Vec<(String, i32)>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub motto: Option<String>,
    /// A sentence on the club's identity and culture.
    #[serde(default)]
    pub culture: String,
    /// Reputation in its own town and region, and worldwide (the original
    /// `reputation` is the national one), 1 to 100.
    #[serde(default)]
    pub local_reputation: u8,
    #[serde(default)]
    pub world_reputation: u8,
    #[serde(default)]
    pub continental_reputation: u8,
    #[serde(default)]
    pub philosophies: Vec<Philosophy>,
    /// The board's long-term vision in a sentence.
    #[serde(default)]
    pub vision: String,
    #[serde(default)]
    pub board_expectation: Option<BoardExpectation>,
    #[serde(default)]
    pub tactical_identity: Option<TacticalIdentity>,
    /// Legends from before the world began (names only).
    #[serde(default)]
    pub legends: Vec<String>,
    /// People in the world the club holds dear or dislikes.
    #[serde(default)]
    pub favoured_people: Vec<PersonRef>,
    #[serde(default)]
    pub disliked_people: Vec<PersonRef>,
    /// How fierce each rivalry is, and the derby's name if it has one.
    #[serde(default)]
    pub rivalries: Vec<Rivalry>,
    #[serde(default)]
    pub affiliations: Vec<Affiliation>,
    /// Social media followers, thousands.
    #[serde(default)]
    pub followers_k: u32,
    /// Strength of the brand worldwide, 1 to 100.
    #[serde(default)]
    pub brand: u8,
}

choice!(ScoutingRange { Local => "Local", Regional => "Regional", National => "National", Continental => "Continental", Worldwide => "Worldwide" });
choice!(AcademyPhilosophy { Technical => "Technical", Physical => "Physical", Tactical => "Tactical", Balanced => "Balanced", Character => "Character first" });

/// A shareholder in a club.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Shareholding {
    pub holder: String,
    /// Owner record when the holder is the club's owner.
    #[serde(default)]
    pub owner_id: Option<Id>,
    pub pct: u8,
}

/// Departments, sites and money matters. Flattened into `ClubRecord`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClubOperations {
    /// How far the scouting network reaches, and how strong it is (1 to 100).
    #[serde(default)]
    pub scouting_range: Option<ScoutingRange>,
    #[serde(default)]
    pub recruitment_network: u8,
    /// Where the training ground and academy are (city ids).
    #[serde(default)]
    pub training_ground_city: Option<Id>,
    #[serde(default)]
    pub training_ground_owned: bool,
    #[serde(default)]
    pub academy_city: Option<Id>,
    /// Further training sites.
    #[serde(default)]
    pub other_sites: Vec<String>,
    /// The region youngsters come from (region id).
    #[serde(default)]
    pub youth_region: Option<Id>,
    /// Intake day, "MM-DD" (unset: the academy's standard day).
    #[serde(default)]
    pub youth_intake_day: Option<String>,
    #[serde(default)]
    pub academy_philosophy: Option<AcademyPhilosophy>,
    /// Yearly department budgets.
    #[serde(default)]
    pub scouting_budget: i64,
    #[serde(default)]
    pub recruitment_budget: i64,
    #[serde(default)]
    pub medical_budget: i64,
    #[serde(default)]
    pub academy_budget: i64,
    #[serde(default)]
    pub shareholders: Vec<Shareholding>,
}

// ---------------------------------------------------------------- stadiums

choice!(Roof { None => "None", Partial => "Partly covered", Full => "Fully covered", Retractable => "Retractable" });
choice!(PitchCare { Basic => "Basic", Weekly => "Weekly", Daily => "Daily", Elite => "Elite" });
choice!(ProjectKind { Renovation => "Renovation", Expansion => "Expansion", NewStadium => "New stadium" });

/// One stand of a stadium.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Stand {
    pub name: String,
    pub capacity: u32,
    pub seats: u32,
    pub roofed: bool,
}

/// A rental agreement for a ground the club does not own.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rental {
    pub landlord: String,
    pub yearly: i64,
    pub until: Date,
}

/// Building work planned or going on at a stadium.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StadiumProject {
    pub kind: ProjectKind,
    pub capacity_after: u32,
    pub cost: i64,
    pub starts: Date,
    pub ends: Date,
}

/// Naming rights sold to a sponsor.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NamingRights {
    pub sponsor: String,
    pub name: String,
    pub yearly: i64,
    pub until: Date,
}

/// Venue detail. Flattened into `StadiumRecord`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct VenueDetail {
    #[serde(default)]
    pub ground_style: super::GroundStyle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bowl: Option<Box<super::Bowl>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stand_works: Option<Box<super::StandWorks>>,
    /// The stands changed during a career, see `BowlView::rebuilt`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rebuilt: bool,
    /// Capacity in use (part may be closed); 0 means all of it.
    #[serde(default)]
    pub used_capacity: u32,
    #[serde(default)]
    pub latitude: Option<f64>,
    #[serde(default)]
    pub longitude: Option<f64>,
    /// Metres above sea level.
    #[serde(default)]
    pub altitude_m: Option<u16>,
    /// Surroundings and comfort, 1 to 100.
    #[serde(default)]
    pub environment: u8,
    #[serde(default)]
    pub undersoil_heating: bool,
    #[serde(default)]
    pub roof: Option<Roof>,
    #[serde(default)]
    pub floodlights: u8,
    #[serde(default)]
    pub digital_boards: bool,
    #[serde(default)]
    pub seat_colours: Vec<String>,
    #[serde(default)]
    pub stands: Vec<Stand>,
    /// How fast the pitch recovers and how fast it wears, 1 to 100.
    #[serde(default)]
    pub pitch_recovery: u8,
    #[serde(default)]
    pub pitch_wear: u8,
    #[serde(default)]
    pub pitch_care: Option<PitchCare>,
    #[serde(default)]
    pub maintenance_weekly: i64,
    #[serde(default)]
    pub rental: Option<Rental>,
    /// Clubs that share the ground.
    #[serde(default)]
    pub shared_with: Vec<Id>,
    #[serde(default)]
    pub neutral_venue: bool,
    #[serde(default)]
    pub international_venue: bool,
    #[serde(default)]
    pub projects: Vec<StadiumProject>,
    #[serde(default)]
    pub naming_rights: Option<NamingRights>,
    /// Image file for the stadium (a world-pack asset).
    #[serde(default)]
    pub image: Option<String>,
    /// Seed for drawing the stadium procedurally.
    #[serde(default)]
    pub look_seed: u64,
    /// How loud and intimidating it gets, 1 to 100.
    #[serde(default)]
    pub atmosphere: u8,
}

// ---------------------------------------------------------------- nations

choice!(Style { Possession => "Possession", Pressing => "Pressing", Direct => "Direct", Counter => "Counter-attack", Defensive => "Defensive", Technical => "Technical", Physical => "Physical" });
choice!(YouthPolicy { Open => "Open", Protective => "Protects young players", Academies => "Academy-led", Schools => "School-based", Clubs => "Club-led" });

/// Rules on playing and working in a nation.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct NationRules {
    /// Non-domestic players need a work permit.
    #[serde(default)]
    pub work_permit: bool,
    /// Lowest national team reputation that gets a permit automatically.
    #[serde(default)]
    pub permit_threshold: u8,
    /// Nations whose players count as domestic.
    #[serde(default)]
    pub treated_as_domestic: Vec<String>,
    /// Trading bloc ("European Union"); players from the same bloc count as
    /// domestic for foreign-player limits.
    #[serde(default)]
    pub bloc: Option<String>,
    /// Years a player must live in the nation to play for it.
    #[serde(default)]
    pub eligibility_years: u8,
}

/// A nation's place in the football world. Flattened into `NationRecord`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct NationProfile {
    #[serde(default)]
    pub short_name: String,
    #[serde(default)]
    pub nickname: String,
    /// Image file for the flag (a world-pack asset).
    #[serde(default)]
    pub flag: Option<String>,
    /// Region within the continent ("Western Europe").
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub capital: String,
    #[serde(default)]
    pub population_m: f32,
    #[serde(default)]
    pub currency: String,
    /// Units of the currency for one pound.
    #[serde(default)]
    pub exchange_rate: f32,
    #[serde(default)]
    pub rivals: Vec<String>,
    /// Strength of the nation's region in football, 1 to 100.
    #[serde(default)]
    pub regional_strength: u8,
    #[serde(default)]
    pub team_formation: String,
    #[serde(default)]
    pub team_style: Option<Style>,
    /// Share of the national team that may play abroad before the
    /// selectors worry, percent.
    #[serde(default)]
    pub abroad_tolerance: u8,
    /// The continental confederation (association id).
    #[serde(default)]
    pub confederation: Option<Id>,
    /// Coefficient from clubs' continental results over five seasons.
    #[serde(default)]
    pub coefficient: f32,
    /// Where the national team plays and the domestic finals are held.
    #[serde(default)]
    pub national_stadium: String,
    #[serde(default)]
    pub national_stadium_city: String,
    #[serde(default)]
    pub national_stadium_capacity: u32,
    #[serde(default)]
    pub coefficient_history: Vec<(i32, f32)>,
    /// The coefficient the world started with, standing in for seasons
    /// before the first one played.
    #[serde(default)]
    pub coefficient_start: f32,
    #[serde(default)]
    pub honours: Vec<String>,
    /// Women's national team reputation, 1 to 100.
    #[serde(default)]
    pub womens_reputation: u8,
    #[serde(default)]
    pub youth_policy: Option<YouthPolicy>,
    /// Interest in football rising (+) or falling (-) a year, -10 to 10.
    #[serde(default)]
    pub popularity_trend: i8,
    #[serde(default)]
    pub rules: NationRules,
    #[serde(default)]
    pub market: NationMarket,
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// The football market of a nation, 1 to 100 each.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct NationMarket {
    #[serde(default)]
    pub wage_level: u8,
    #[serde(default)]
    pub transfer_strength: u8,
    #[serde(default)]
    pub club_finances: u8,
    #[serde(default)]
    pub domestic_demand: u8,
    #[serde(default)]
    pub foreign_demand: u8,
    #[serde(default)]
    pub youth_production: u8,
    /// How readily its players move abroad.
    #[serde(default)]
    pub emigration: u8,
    /// Yearly fee inflation, percent.
    #[serde(default)]
    pub inflation_pct: f32,
}

// ---------------------------------------------------------------- competitions

choice!(Gender { Men => "Men", Women => "Women", Mixed => "Mixed" });
choice!(AgeGroup { Senior => "Senior", U23 => "Under-23", U21 => "Under-21", U19 => "Under-19", U18 => "Under-18", U17 => "Under-17" });
choice!(Seeding { None => "None", Reputation => "By reputation", Coefficient => "By coefficient", Holders => "Holders seeded", Ranking => "By league position" });
choice!(DrawRule { SameNationApart => "Clubs of a nation kept apart", RivalsApart => "Rivals kept apart", HomeTiersFirst => "Lower tiers at home", RegionalEarlyRounds => "Regional early rounds" });
choice!(Postponement { Never => "Never", Weather => "Weather only", International => "International call-ups", Agreed => "By agreement" });
choice!(AwardKind { PlayerOfSeason => "Player of the season", YoungPlayer => "Young player of the season", GoldenBoot => "Golden boot", Playmaker => "Most assists", GoldenGlove => "Golden glove", ManagerOfSeason => "Manager of the season", TeamOfSeason => "Team of the season" });

/// A group of clubs within a competition (a regional division or conference).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Division {
    pub name: String,
    pub club_ids: Vec<Id>,
}

/// Where a finishing position leads.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pathway {
    /// Table positions, inclusive.
    pub from: u8,
    pub to: u8,
    pub competition_id: Id,
}

/// More about a competition. Flattened into `CompetitionRecord`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CompetitionDetail {
    #[serde(default)]
    pub colours: Vec<String>,
    #[serde(default)]
    pub founded: Option<i32>,
    #[serde(default)]
    pub sponsor: Option<String>,
    /// "National", "Regional" or "Continental".
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub gender: Option<Gender>,
    #[serde(default)]
    pub age_group: Option<AgeGroup>,
    #[serde(default)]
    pub divisions: Vec<Division>,
    /// Split the table after this many rounds (top and bottom halves).
    #[serde(default)]
    pub split_after: Option<u16>,
    #[serde(default)]
    pub seeding: Option<Seeding>,
    #[serde(default)]
    pub draw_rules: Vec<DrawRule>,
    #[serde(default)]
    pub pathways: Vec<Pathway>,
    /// Final played at a neutral ground.
    #[serde(default)]
    pub neutral_final: bool,
    /// Winter break, "MM-DD" to "MM-DD".
    #[serde(default)]
    pub winter_break: Option<(String, String)>,
    #[serde(default)]
    pub postponement: Option<Postponement>,
    /// Older names.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Reputation over its history, 1 to 100.
    #[serde(default)]
    pub historical_reputation: u8,
    /// Awards given at the end of each season (default: all of them).
    #[serde(default)]
    pub awards: Vec<AwardKind>,
}

/// Registration and match rules beyond `CompetitionRules`. Flattened into it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RegistrationRules {
    /// Most players on loan in, and separately out, at any one time, not
    /// counting those 21 or under or trained by the parent club (unset: 6).
    #[serde(default)]
    pub loan_limit: Option<u8>,
    /// Most players on loan in from clubs in the same nation at any one
    /// time (unset: 2 in a top division, no limit below).
    #[serde(default)]
    pub loan_limit_same_league: Option<u8>,
    /// Transfer windows, "MM-DD" to "MM-DD" (unset: summer and January).
    /// Not used yet: every league shares one calendar.
    #[serde(default)]
    pub windows: Vec<(String, String)>,
    #[serde(default)]
    pub work_permits: bool,
    /// Highest squad number allowed (unset: 99).
    #[serde(default)]
    pub max_squad_number: Option<u8>,
    /// Most a club's wages may be as a share of its revenue, percent
    /// (financial fair play; unset: 70 in the top two divisions, 85 below).
    #[serde(default)]
    pub wage_ratio_pct: Option<u8>,
    #[serde(default)]
    pub var: bool,
    /// Red cards may be appealed.
    #[serde(default)]
    pub appeals: bool,
}

/// More money matters. Flattened into `CompetitionMoney`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MoneyDetail {
    /// Paid to each club for taking part.
    #[serde(default)]
    pub participation: Option<i64>,
    /// Paid for reaching each round, first round first.
    #[serde(default)]
    pub progression: Vec<i64>,
    /// The title sponsor's yearly payment.
    #[serde(default)]
    pub sponsorship: Option<i64>,
    /// Bonus for qualifying for continental competition.
    #[serde(default)]
    pub continental_reward: Option<i64>,
    /// Coefficient points per win and per draw.
    #[serde(default)]
    pub coefficient_win: Option<f32>,
    #[serde(default)]
    pub coefficient_draw: Option<f32>,
}

// ---------------------------------------------------------------- places

choice!(Climate { Oceanic => "Mild and wet", Continental => "Cold winters, warm summers", Mediterranean => "Hot dry summers", Alpine => "Cold and snowy", Tropical => "Hot and humid", Arid => "Hot and dry", Subtropical => "Warm" });

/// More about a city. Flattened into `City`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CityDetail {
    /// How appealing it is to live in, 1 to 100.
    #[serde(default)]
    pub attraction: u8,
    #[serde(default)]
    pub latitude: Option<f64>,
    #[serde(default)]
    pub longitude: Option<f64>,
    #[serde(default)]
    pub altitude_m: Option<u16>,
    #[serde(default)]
    pub climate: Option<Climate>,
    /// Typical temperatures, °C.
    #[serde(default)]
    pub summer_c: Option<i8>,
    #[serde(default)]
    pub winter_c: Option<i8>,
    /// Rainy days a year.
    #[serde(default)]
    pub rain_days: Option<u16>,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub economy: u8,
    #[serde(default)]
    pub football_popularity: u8,
    /// How many good young players the area produces, 1 to 100.
    #[serde(default)]
    pub youth_talent: u8,
    /// Neighbouring cities with a football rivalry.
    #[serde(default)]
    pub rival_cities: Vec<Id>,
    #[serde(default)]
    pub cost_of_living: u8,
    /// How keen people are to move there, 1 to 100.
    #[serde(default)]
    pub relocation_appeal: u8,
    #[serde(default)]
    pub aliases: Vec<String>,
}

// ---------------------------------------------------------------- other entities

choice!(AssociationKind { National => "National association", Continental => "Continental confederation", World => "World body" });

/// How an association punishes.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Discipline {
    /// Extra ban for violent conduct, matches.
    #[serde(default)]
    pub violent_conduct_ban: u8,
    /// Fine for each red card, pounds.
    #[serde(default)]
    pub red_card_fine: i64,
    /// Points taken for fielding an ineligible player.
    #[serde(default)]
    pub ineligible_penalty: u8,
}

/// A football association or confederation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Association {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub short_name: String,
    pub kind: AssociationKind,
    /// Nation code for a national association.
    #[serde(default)]
    pub nation: Option<String>,
    /// Members (nation codes) of a confederation.
    #[serde(default)]
    pub members: Vec<String>,
    #[serde(default)]
    pub headquarters: Option<Id>,
    #[serde(default)]
    pub president: String,
    #[serde(default)]
    pub reputation: u8,
    /// Money it holds, 1 to 100.
    #[serde(default)]
    pub resources: u8,
    /// Yearly grassroots and development funding.
    #[serde(default)]
    pub development_funding: i64,
    /// Competitions it runs.
    #[serde(default)]
    pub competitions: Vec<Id>,
    #[serde(default)]
    pub discipline: Discipline,
}

choice!(Channel { Print => "Print", Online => "Online", Television => "Television", Radio => "Radio", Podcast => "Podcast", Social => "Social media" });

/// More about a media outlet. Flattened into `MediaOutlet`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MediaRecord {
    /// Size of its market, influence and money, 1 to 100.
    #[serde(default)]
    pub market_size: u8,
    #[serde(default)]
    pub influence: u8,
    #[serde(default)]
    pub finances: u8,
    /// Audience, thousands.
    #[serde(default)]
    pub audience_k: u32,
    /// A club it favours, and its political leaning (-100 left to 100 right).
    #[serde(default)]
    pub favoured_club: Option<Id>,
    #[serde(default)]
    pub leaning: i8,
    #[serde(default)]
    pub channels: Vec<Channel>,
    #[serde(default)]
    pub rivals: Vec<Id>,
}

choice!(AgencySize { Boutique => "Boutique", Small => "Small", Medium => "Medium", Large => "Large", Global => "Global" });
choice!(Specialism { Youth => "Young talent", Stars => "Star players", Coaches => "Coaches and managers", Domestic => "Domestic market", International => "International moves", Goalkeepers => "Goalkeepers" });

/// More about an agency. Flattened into `Agency`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AgencyRecord {
    #[serde(default)]
    pub size: Option<AgencySize>,
    #[serde(default)]
    pub influence: u8,
    #[serde(default)]
    pub specialism: Option<Specialism>,
    /// Nations it covers.
    #[serde(default)]
    pub regions: Vec<String>,
    #[serde(default)]
    pub finances: u8,
    #[serde(default)]
    pub rivals: Vec<Id>,
}

choice!(
    /// How an imported pack joins a world.
    MergeMode { Replace => "Replace the whole world", Merge => "Update matching records and add new ones", AddOnly => "Only add new records" }
);
