//! The companies that sponsor football clubs. The same invented brands in
//! every career, so a player learns over time which kit makers and
//! sponsors are the big names. Each one has a size (who it deals with and
//! how much it pays), its brand colours and a few words about its logo for
//! the image studio.
//!
//! Brand ids never change: a new brand goes at the end of its list with a
//! new id. Careers made before this list existed keep their own invented
//! companies.

use super::commercial::{Sponsor, SponsorSize};

/// One brand: id, name, industry, size, two colours, logo words.
type Brand = (u32, &'static str, &'static str, SponsorSize, [&'static str; 2], &'static str);

use SponsorSize::{Global as G, Local as L, National as N, Regional as R};

/// Kit makers. Three giants, a handful of national names and small makers
/// for the lower leagues.
const KIT_MAKERS: &[Brand] = &[
    (1, "Aurex", "Sportswear", G, ["#111111", "#ffffff"], "a bold slanted triple chevron"),
    (2, "Veloria", "Sportswear", G, ["#0b1f3a", "#f2f2f2"], "a sweeping wing-shaped swoosh"),
    (3, "Kestra", "Sportswear", G, ["#c8102e", "#ffffff"], "a leaping falcon silhouette"),
    (4, "Halden Athletic", "Sportswear", N, ["#1d3557", "#e9c46a"], "an interlocked H and A monogram"),
    (5, "Torvik", "Sportswear", N, ["#2b2d42", "#ef233c"], "a sharp angular T in a shield"),
    (6, "Marlo Sport", "Sportswear", N, ["#004e64", "#ffffff"], "a wave-like M"),
    (7, "Brisa", "Sportswear", N, ["#3a0ca3", "#f72585"], "three wind lines"),
    (8, "Pennant", "Sportswear", R, ["#14213d", "#fca311"], "a small triangular pennant flag"),
    (9, "Oakline", "Sportswear", R, ["#2d6a4f", "#ffffff"], "an oak leaf over a line"),
    (10, "Fennick", "Sportswear", R, ["#6a040f", "#ffba08"], "a fox head in profile"),
    (11, "Rookwood Sports", "Sportswear", L, ["#000000", "#e5e5e5"], "a chess rook"),
    (12, "Tamsin Teamwear", "Sportswear", L, ["#0077b6", "#ffffff"], "a simple roundel with a T"),
    (13, "Bellcroft", "Sportswear", L, ["#5f0f40", "#ffffff"], "a small bell outline"),
];

/// Every other kind of sponsor.
const OTHERS: &[Brand] = &[
    // Global
    (101, "Skyvane Airways", "Airline", G, ["#0a2463", "#d8315b"], "a stylised bird tail fin"),
    (102, "Meridian Bank", "Banking", G, ["#003049", "#fcbf49"], "a globe cut by a meridian line"),
    (103, "Nexora", "Telecoms", G, ["#7209b7", "#ffffff"], "a lower-case n made of signal arcs"),
    (104, "Vortan Motors", "Cars", G, ["#212529", "#adb5bd"], "a chrome V in an oval"),
    (105, "Solmara Energy", "Energy", G, ["#f77f00", "#003049"], "a rising sun over water"),
    (106, "Qubix", "Technology", G, ["#00b4d8", "#03045e"], "a cube made of four squares"),
    (107, "Kaldera Cola", "Drinks", G, ["#d00000", "#ffffff"], "flowing script lettering"),
    (108, "Orbis Insurance", "Insurance", G, ["#023e8a", "#90e0ef"], "an orbit ring around a dot"),
    // National
    (121, "Northgate Building Society", "Finance", N, ["#283618", "#dda15e"], "an arched gate"),
    (122, "Castellan Homes", "Housebuilding", N, ["#6c584c", "#f0ead2"], "a roof line over a C"),
    (123, "Brightwave Mobile", "Telecoms", N, ["#ff006e", "#ffffff"], "a bright wave"),
    (124, "Harlow Brewing Co.", "Drinks", N, ["#7f4f24", "#ffe8d6"], "a barley sheaf in a circle"),
    (125, "Tellus Logistics", "Logistics", N, ["#264653", "#e76f51"], "an arrow round a box"),
    (126, "Greyfield Insurance", "Insurance", N, ["#495057", "#4dabf7"], "a shield with a check mark"),
    (127, "Pinecrest Foods", "Food", N, ["#386641", "#f2e8cf"], "a pine tree on a hill"),
    (128, "Arkwell Software", "Technology", N, ["#1b263b", "#00f5d4"], "angle brackets around an A"),
    (129, "Coastline Hotels", "Travel", N, ["#0096c7", "#ffd166"], "a lighthouse"),
    (130, "Ironbridge Tyres", "Cars", N, ["#000000", "#ffd60a"], "a tyre tread arc"),
    (131, "Clearspring Water", "Utilities", N, ["#48cae4", "#ffffff"], "a water droplet"),
    (132, "Valeport Bet", "Betting", N, ["#2b9348", "#ffffff"], "a horseshoe"),
    // Regional
    (141, "Ridgeway Motors", "Cars", R, ["#22223b", "#c9ada7"], "a mountain ridge"),
    (142, "Millbrook Cider", "Drinks", R, ["#9d0208", "#f4d58d"], "an apple with a leaf"),
    (143, "Westmere Energy", "Energy", R, ["#ffb703", "#023047"], "a wind turbine"),
    (144, "Hollins Builders", "Construction", R, ["#e85d04", "#370617"], "a hard hat"),
    (145, "Stonegate Finance", "Finance", R, ["#3d405b", "#f2cc8f"], "a stone arch"),
    (146, "Larchfield Dairy", "Food", R, ["#ffffff", "#2a9d8f"], "a cow outline"),
    (147, "Kingsway Coaches", "Travel", R, ["#6a4c93", "#ffca3a"], "a coach front"),
    (148, "Tidemark Digital", "Technology", R, ["#0f4c5c", "#5f0f40"], "a tide line over a dot"),
    (149, "Ashby Logistics", "Logistics", R, ["#bc4749", "#f2e8cf"], "a lorry"),
    (150, "Fairhaven Care", "Health", R, ["#52b788", "#ffffff"], "two hands round a heart"),
    // Local
    (161, "Dunmore Motors", "Cars", L, ["#1d3557", "#a8dadc"], "a simple D"),
    (162, "The Crown Inn", "Drinks", L, ["#9b2226", "#ee9b00"], "a pub crown"),
    (163, "Bramble Bakery", "Food", L, ["#6f1d1b", "#ffe6a7"], "a loaf of bread"),
    (164, "Kerridge Plumbing", "Construction", L, ["#005f73", "#e9d8a6"], "a spanner"),
    (165, "Greenacre Garden Centre", "Retail", L, ["#2d6a4f", "#d8f3dc"], "a leaf"),
    (166, "Moss & Sons Solicitors", "Legal", L, ["#212529", "#e9ecef"], "a set of scales"),
    (167, "Hartley Print", "Printing", L, ["#e63946", "#f1faee"], "a printer's mark"),
    (168, "Fieldway Taxis", "Travel", L, ["#ffd60a", "#000000"], "a taxi sign"),
    (169, "Cooper Electrical", "Construction", L, ["#3a86ff", "#ffbe0b"], "a lightning bolt"),
    (170, "Oldham Lane Butchers", "Food", L, ["#9d0208", "#ffffff"], "a cleaver"),
];

fn make(b: &Brand) -> Sponsor {
    let (id, name, industry, size, colours, logo) = *b;
    Sponsor {
        id,
        name: name.into(),
        industry: industry.into(),
        size,
        colours: colours.iter().map(|c| c.to_string()).collect(),
        logo: logo.into(),
        deleted: false,
    }
}

/// The fixed list of brands every new career starts with.
pub fn catalogue() -> Vec<Sponsor> {
    KIT_MAKERS.iter().chain(OTHERS.iter()).map(make).collect()
}

/// True when a career's companies came from this list (not the old
/// per-career invented ones).
pub fn is_catalogue(list: &[Sponsor]) -> bool {
    list.iter().any(|s| s.id == 1 && s.name == "Aurex")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn ids_and_names_are_unique() {
        let all = catalogue();
        let ids: BTreeSet<u32> = all.iter().map(|s| s.id).collect();
        let names: BTreeSet<&str> = all.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(ids.len(), all.len());
        assert_eq!(names.len(), all.len());
    }

    #[test]
    fn every_size_has_kit_makers_and_sponsors() {
        let all = catalogue();
        for size in [L, R, N, G] {
            assert!(all.iter().any(|s| s.size == size && s.industry == "Sportswear"), "no kit maker of size {size:?}");
            assert!(all.iter().filter(|s| s.size == size && s.industry != "Sportswear").count() >= 6, "too few sponsors of size {size:?}");
        }
        assert_eq!(all.iter().filter(|s| s.size == G && s.industry == "Sportswear").count(), 3, "three giant kit makers");
    }
}
