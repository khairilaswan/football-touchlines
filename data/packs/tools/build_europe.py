"""Writes the wider Europe nation packs (twenty nations beyond the big five).

Run from the repository root:  python3 -B data/packs/tools/build_europe.py

Each nation gets a playable top division, a background second division, a
national cup and a super cup, sized like its real league (10 to 18 clubs;
small leagues play three or four rounds against each other). Towns and
regions are real places; leagues, cups, clubs and stadiums are generated
or invented. `nation` holds the FM-style nation facts (reputation, youth
rating, game importance, national stadium...) and `coefficient` the
starting association coefficient that ranks nations for the Euro cups.
`strength` (per league) is the ability gap to England's division of the
same tier, so a Croatian top flight is not as strong as the English one.

To release with fictional data, every name here is already invented
except towns, regions and nations.
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from build_abroad import COLOUR_HEX, FORMATIONS, check_regions, towns, write  # noqa: E402
from cultures import HAIR_STYLES, culture  # noqa: E402
from europe_styles import FOREIGN, STYLES  # noqa: E402


def promotion(relegation):
    """(auto_promotion, playoff_places) of the division below."""
    return {1: (1, None), 2: (1, [2, 5]), 3: (2, [3, 6])}[relegation]


def leagues(prefix, n):
    top, second = n["top"], n["second"]
    auto, playoff = promotion(top["relegation"])
    stadium = n["stadium"][0]

    def fmt(size, robins):
        return {2: "Double", 3: "Triple", 4: "Quadruple"}[robins] + f" round robin, {robins * (size - 1)} matches"

    rel_text = {1: "Bottom club relegated.", 2: "Bottom two relegated.", 3: "Bottom three relegated."}[top["relegation"]]
    up_text = {1: "Champions promoted.", 2: "Champions promoted, 2nd to 5th play off for one place.",
               3: "Top two promoted, 3rd to 6th play off for one place."}[top["relegation"]]
    return [
        {"key": f"{prefix}_div1", "name": top["name"], "short_name": top["short"], "kind": "league", "tier": 1, "size": top["size"],
         "round_robins": top["robins"], "strength": n["strength"], "auto_promotion": 0, "playoff_places": None,
         "relegation": top["relegation"], "playable": True, "format": f"{fmt(top['size'], top['robins'])}. {rel_text}"},
        {"key": f"{prefix}_div2", "name": second["name"], "short_name": second["short"], "kind": "league", "tier": 2, "size": second["size"],
         "round_robins": second["robins"], "strength": n["strength"], "auto_promotion": auto, "playoff_places": playoff, "relegation": 0,
         "playable": False, "format": f"Background league simulated with the fast model. {fmt(second['size'], second['robins'])}. {up_text}"},
        {"key": f"{prefix}_cup", "name": n["cup"][0], "short_name": n["cup"][1], "kind": "cup", "eligible_tiers": [1, 2], "playable": True,
         "cup_style": "national",
         "format": "Knockout for both divisions. A first round trims the field to a power of two (the strongest clubs wait), "
                   f"then one-off ties with extra time and penalties. Final at the {stadium}."},
        {"key": f"{prefix}_super", "name": n["super"][0], "short_name": n["super"][1], "kind": "cup", "eligible_tiers": [1], "playable": True,
         "cup_style": "super",
         "format": f"One match before the season at the {stadium}: league champion against the cup winner "
                   "(the two best-known top-flight clubs in the first season)."},
    ]


def naming(style, stadium):
    s = STYLES[style]
    return {
        "club_suffixes": s["suffixes"],
        "prefix_suffixes": s["prefixes"],
        "colours": [{"name": c, "hex": h, "nickname": s["colours"].get(c)} for c, h in COLOUR_HEX],
        "nickname_fallbacks": s["fallbacks"],
        "stadium_names": {"first_words": s["stadium_words"], "types": s["stadium_types"], "surname_share": s["surname_share"],
                          "national_stadium": stadium},
        "formations": FORMATIONS,
        "agency_patterns": s["agency_patterns"],
        "agency_words": s["agency_words"],
        "media_outlets": [],
    }


def names(n):
    domestic = {"code": n["code"], "name": n["country"], "weight": n["domestic_weight"], "domestic": True, "heritage": n["heritage"]}
    out = [domestic]
    for code, weight in n["foreign"]:
        name, heritage = FOREIGN[code]
        out.append({"code": code, "name": name, "weight": weight, "heritage": heritage})
    used = []
    for nat in out:
        for c in nat["heritage"]:
            if c not in used:
                used.append(c)
    return {"cultures": {k: culture(k) for k in used}, "nations": out, "hair_styles": HAIR_STYLES, "hair_styles_bald_age": 33}


def pack_info(key, n):
    name, city, capacity = n["stadium"]
    f = n["facts"]
    return {
        "key": key,
        "name": f"{n['country']}: fictional top two divisions",
        "country": n["country"],
        "nation_code": n["code"],
        "start_date": "2026-07-01",
        "regions": [{"name": r, "half": "north"} for r in n["north"]] + [{"name": r, "half": "south"} for r in n["south"]],
        "coefficient": n["coefficient"],
        "nation": {
            "association": f["association"],
            "short_name": f.get("short", n["country"]),
            "nickname": f["nickname"],
            "region": f["region"],
            "capital": f["capital"],
            "population_m": f["population_m"],
            "currency": f["currency"],
            "exchange_rate": f["exchange_rate"],
            "reputation": f["rating"][0],
            "youth_rating": f["rating"][1],
            "game_importance": f["rating"][2],
            "development": f["rating"][3],
            "economy": f["rating"][4],
            "national_stadium": {"name": name, "city": city, "capacity": capacity},
        },
    }


def L(name, short, size, robins=2, relegation=None):
    d = {"name": name, "short": short, "size": size, "robins": robins}
    if relegation is not None:
        d["relegation"] = relegation
    return d


def facts(association, nickname, region, capital, population_m, currency, exchange_rate, rating, short=None):
    d = {"association": association, "nickname": nickname, "region": region, "capital": capital, "population_m": population_m,
         "currency": currency, "exchange_rate": exchange_rate, "rating": rating}
    if short:
        d["short"] = short
    return d


# rating = (reputation, youth rating, game importance, development, economy), 1 to 100 each.
NATIONS = {}

NATIONS["netherlands"] = dict(
    code="NED", country="Netherlands", coefficient=61.0, strength=-5, style="dutch",
    top=L("Lage Landen Divisie", "Lage Landen", 18, 2, 3), second=L("Eerste Lage Landen Divisie", "Eerste Divisie", 20),
    cup=("Koningsbeker", "Koningsbeker"), super=("Schaal der Lage Landen", "Schaal"),
    stadium=("Nationaal Stadion aan de Amstel", "Amsterdam", 55000),
    facts=facts("Netherlands Football Association", "Oranje", "Western Europe", "Amsterdam", 17.9, "Euro", 1.17, (82, 84, 90, 86, 88)),
    domestic_weight=60, heritage={"dutch_home": 80, "west_african": 9, "north_african": 7, "turkish": 4},
    foreign=[("BEL", 3), ("GER", 1.5), ("DEN", 1), ("SWE", 0.8), ("NOR", 0.8), ("BRA", 1), ("MAR", 1.5), ("GHA", 0.8), ("NGA", 0.8),
             ("CIV", 0.6), ("SRB", 0.6), ("POR", 0.6)],
    north=["Groningen", "Friesland", "Drenthe", "Overijssel", "Flevoland", "Gelderland", "Noord-Holland", "Utrecht"],
    south=["Zuid-Holland", "Zeeland", "Noord-Brabant", "Limburg"],
    towns="""
Amsterdam|Noord-Holland|930
Rotterdam|Zuid-Holland|670
Den Haag|Zuid-Holland|560
Utrecht|Utrecht|370
Eindhoven|Noord-Brabant|240
Groningen|Groningen|240
Tilburg|Noord-Brabant|225
Almere|Flevoland|220
Breda|Noord-Brabant|185
Nijmegen|Gelderland|180
Apeldoorn|Gelderland|165
Arnhem|Gelderland|165
Haarlem|Noord-Holland|165
Enschede|Overijssel|160
Amersfoort|Utrecht|160
Zaanstad|Noord-Holland|160
's-Hertogenbosch|Noord-Brabant|160
Zwolle|Overijssel|130
Leeuwarden|Friesland|125
Leiden|Zuid-Holland|125
Maastricht|Limburg|120
Dordrecht|Zuid-Holland|120
Ede|Gelderland|120
Alkmaar|Noord-Holland|110
Emmen|Drenthe|108
Venlo|Limburg|102
Deventer|Overijssel|102
Helmond|Noord-Brabant|93
Oss|Noord-Brabant|93
Sittard|Limburg|92
Hengelo|Overijssel|81
Lelystad|Flevoland|80
Roosendaal|Noord-Brabant|77
Velsen|Noord-Holland|68
Assen|Drenthe|68
Doetinchem|Gelderland|58
Heerenveen|Friesland|50
Waalwijk|Noord-Brabant|49
Middelburg|Zeeland|49
Kerkrade|Limburg|45
Vlissingen|Zeeland|44
Volendam|Noord-Holland|23
""")

NATIONS["portugal"] = dict(
    code="POR", country="Portugal", coefficient=59.0, strength=-5, style="portuguese",
    top=L("Liga Lusitana", "Lusitana", 18, 2, 3), second=L("Segunda Liga Lusitana", "Segunda Lusitana", 18),
    cup=("Taça da República", "Taça República"), super=("Supertaça Lusitana", "Supertaça"),
    stadium=("Estádio Nacional do Tejo", "Lisboa", 50000),
    facts=facts("Portuguese Football Federation", "A Seleção", "Southern Europe", "Lisboa", 10.4, "Euro", 1.17, (85, 82, 94, 84, 74)),
    domestic_weight=55, heritage={"portuguese_home": 84, "west_african": 10, "brazilian": 6},
    foreign=[("BRA", 7), ("CPV", 1.5), ("ANG", 1.2), ("ESP", 1), ("ARG", 1), ("URU", 0.6), ("COL", 0.6), ("SEN", 0.6), ("NGA", 0.5),
             ("FRA", 0.6), ("SRB", 0.4)],
    north=["Norte", "Centro"],
    south=["Lisboa", "Alentejo", "Algarve", "Madeira", "Açores"],
    towns="""
Lisboa|Lisboa|545
Vila Nova de Gaia|Norte|305
Porto|Norte|232
Cascais|Lisboa|214
Braga|Norte|193
Almada|Lisboa|177
Amadora|Lisboa|172
Matosinhos|Norte|172
Guimarães|Norte|156
Coimbra|Centro|140
Santa Maria da Feira|Norte|139
Famalicão|Norte|133
Leiria|Centro|128
Setúbal|Lisboa|123
Barcelos|Norte|116
Funchal|Madeira|105
Viseu|Centro|99
Mafra|Lisboa|86
Torres Vedras|Lisboa|83
Aveiro|Centro|80
Penafiel|Norte|72
Ponta Delgada|Açores|68
Oliveira de Azeméis|Norte|68
Faro|Algarve|67
Póvoa de Varzim|Norte|64
Portimão|Algarve|59
Felgueiras|Norte|58
Santarém|Centro|58
Paços de Ferreira|Norte|56
Évora|Alentejo|53
Castelo Branco|Centro|52
Vila Real|Norte|50
Covilhã|Centro|47
Olhão|Algarve|45
Chaves|Norte|41
Bragança|Norte|35
Beja|Alentejo|33
Tondela|Centro|28
Vizela|Norte|24
Arouca|Norte|21
""")

NATIONS["belgium"] = dict(
    code="BEL", country="Belgium", coefficient=54.0, strength=-7, style="flemish",
    top=L("Belgica Pro League", "Belgica Pro", 16, 2, 2), second=L("Belgica Challenger League", "Challenger", 16),
    cup=("Coupe du Royaume", "Coupe Royaume"), super=("Supercoupe Belgica", "Supercoupe"),
    stadium=("Koninkrijkstadion", "Brussel", 50000),
    facts=facts("Royal Belgian Football Association", "De Rode Duivels", "Western Europe", "Brussel", 11.8, "Euro", 1.17, (80, 78, 84, 82, 86)),
    domestic_weight=55, heritage={"dutch": 52, "french": 32, "west_african": 10, "north_african": 6},
    foreign=[("NED", 2.5), ("FRA", 2.5), ("NGA", 1.2), ("GHA", 1), ("CMR", 0.8), ("SEN", 0.8), ("MAR", 1), ("BRA", 0.8), ("DEN", 0.6),
             ("NOR", 0.5), ("CRO", 0.5), ("SRB", 0.4)],
    north=["Antwerpen", "Oost-Vlaanderen", "West-Vlaanderen", "Vlaams-Brabant", "Limburg", "Brussel"],
    south=["Hainaut", "Liège", "Namur", "Luxembourg", "Brabant wallon"],
    towns="""
Brussel|Brussel|1200
Antwerpen|Antwerpen|530
Gent|Oost-Vlaanderen|265
Charleroi|Hainaut|202
Liège|Liège|197
Brugge|West-Vlaanderen|119
Namur|Namur|113
Leuven|Vlaams-Brabant|102
Mons|Hainaut|96
Aalst|Oost-Vlaanderen|88
Mechelen|Antwerpen|87
La Louvière|Hainaut|81
Hasselt|Limburg|79
Kortrijk|West-Vlaanderen|78
Oostende|West-Vlaanderen|72
Tournai|Hainaut|69
Genk|Limburg|66
Seraing|Liège|64
Roeselare|West-Vlaanderen|64
Mouscron|Hainaut|59
Verviers|Liège|55
Beveren|Oost-Vlaanderen|48
Turnhout|Antwerpen|45
Deinze|Oost-Vlaanderen|44
Lokeren|Oost-Vlaanderen|42
Sint-Truiden|Limburg|41
Geel|Antwerpen|41
Waregem|West-Vlaanderen|38
Lier|Antwerpen|36
Lommel|Limburg|35
Wavre|Brabant wallon|34
Arlon|Luxembourg|30
Westerlo|Antwerpen|25
Denderleeuw|Oost-Vlaanderen|21
Eupen|Liège|20
""")

NATIONS["turkey"] = dict(
    code="TUR", country="Türkiye", coefficient=42.0, strength=-7, style="turkish",
    top=L("Anadolu Süper Ligi", "Süper Lig", 18, 2, 3), second=L("Anadolu Birinci Ligi", "Birinci Lig", 20),
    cup=("Cumhuriyet Kupası", "Cumhuriyet Kupası"), super=("Anadolu Süper Kupası", "Süper Kupa"),
    stadium=("Anadolu Millî Stadyumu", "İstanbul", 76000),
    facts=facts("Turkish Football Federation", "Ay-Yıldızlılar", "Southern Europe", "Ankara", 85.3, "Turkish lira", 55.0, (72, 64, 94, 72, 66)),
    domestic_weight=62, heritage={"turkish_home": 100},
    foreign=[("BRA", 2), ("POR", 1.2), ("NED", 0.8), ("GER", 1), ("FRA", 0.8), ("SEN", 1), ("NGA", 0.8), ("CMR", 0.6), ("SRB", 0.6),
             ("CRO", 0.5), ("BIH", 0.6), ("ARG", 0.5), ("COL", 0.5), ("MAR", 0.6)],
    north=["Marmara", "Karadeniz", "İç Anadolu"],
    south=["Ege", "Akdeniz", "Doğu Anadolu", "Güneydoğu Anadolu"],
    towns="""
İstanbul|Marmara|15600
Ankara|İç Anadolu|5800
İzmir|Ege|4400
Bursa|Marmara|3100
Antalya|Akdeniz|2600
Konya|İç Anadolu|2300
Adana|Akdeniz|2270
Şanlıurfa|Güneydoğu Anadolu|2170
Gaziantep|Güneydoğu Anadolu|2150
Kocaeli|Marmara|2100
Mersin|Akdeniz|1900
Diyarbakır|Güneydoğu Anadolu|1800
Hatay|Akdeniz|1550
Manisa|Ege|1470
Kayseri|İç Anadolu|1440
Samsun|Karadeniz|1380
Balıkesir|Marmara|1260
Kahramanmaraş|Akdeniz|1170
Aydın|Ege|1150
Tekirdağ|Marmara|1140
Van|Doğu Anadolu|1130
Sakarya|Marmara|1080
Denizli|Ege|1060
Muğla|Ege|1050
Eskişehir|İç Anadolu|900
Trabzon|Karadeniz|820
Ordu|Karadeniz|760
Erzurum|Doğu Anadolu|750
Malatya|Doğu Anadolu|740
Sivas|İç Anadolu|640
Çorum|Karadeniz|520
Giresun|Karadeniz|450
Uşak|Ege|370
Alanya|Akdeniz|360
Rize|Karadeniz|345
Amasya|Karadeniz|340
Bolu|Karadeniz|320
Erzincan|Doğu Anadolu|240
Iğdır|Doğu Anadolu|200
Bandırma|Marmara|160
""")

NATIONS["czechia"] = dict(
    code="CZE", country="Czechia", coefficient=40.0, strength=-10, style="czech",
    top=L("Liga Koruny", "Liga Koruny", 16, 2, 2), second=L("Druhá Liga Koruny", "Druhá Liga", 16),
    cup=("Pohár Republiky", "Pohár Republiky"), super=("Superpohár Koruny", "Superpohár"),
    stadium=("Národní stadion Vltava", "Praha", 21000),
    facts=facts("Football Association of the Czech Republic", "Národní tým", "Central Europe", "Praha", 10.9, "Czech koruna", 29.0,
                (66, 62, 80, 72, 76)),
    domestic_weight=62, heritage={"czech": 95, "slovak": 5},
    foreign=[("SVK", 4), ("UKR", 0.8), ("POL", 0.6), ("CRO", 0.5), ("SRB", 0.5), ("NGA", 0.8), ("GHA", 0.6), ("SEN", 0.5), ("BRA", 0.4),
             ("BIH", 0.4)],
    north=["Praha", "Středočeský", "Liberecký", "Ústecký", "Královéhradecký", "Pardubický", "Plzeňský", "Karlovarský"],
    south=["Jihočeský", "Vysočina", "Jihomoravský", "Olomoucký", "Zlínský", "Moravskoslezský"],
    towns="""
Praha|Praha|1350
Brno|Jihomoravský|400
Ostrava|Moravskoslezský|285
Plzeň|Plzeňský|185
Liberec|Liberecký|105
Olomouc|Olomoucký|101
České Budějovice|Jihočeský|95
Hradec Králové|Královéhradecký|93
Ústí nad Labem|Ústecký|92
Pardubice|Pardubický|92
Zlín|Zlínský|74
Havířov|Moravskoslezský|70
Kladno|Středočeský|69
Most|Ústecký|65
Opava|Moravskoslezský|56
Frýdek-Místek|Moravskoslezský|55
Jihlava|Vysočina|51
Karviná|Moravskoslezský|50
Teplice|Ústecký|49
Karlovy Vary|Karlovarský|48
Chomutov|Ústecký|48
Jablonec nad Nisou|Liberecký|45
Mladá Boleslav|Středočeský|44
Prostějov|Olomoucký|43
Přerov|Olomoucký|42
Třinec|Moravskoslezský|35
Tábor|Jihočeský|34
Znojmo|Jihomoravský|33
Příbram|Středočeský|32
Kroměříž|Zlínský|28
Uherské Hradiště|Zlínský|25
Chrudim|Pardubický|23
Sokolov|Karlovarský|23
Varnsdorf|Ústecký|15
Vlašim|Středočeský|12
""")

NATIONS["greece"] = dict(
    code="GRE", country="Greece", coefficient=38.0, strength=-10, style="greek",
    top=L("Aegean Super League", "Aegean Super", 14, 2, 2), second=L("Aegean League Two", "Aegean Two", 16),
    cup=("Kypello Dimokratias", "Kypello"), super=("Aegean Super Cup", "Super Cup"),
    stadium=("Ethniko Stadio Aigaiou", "Athina", 69000),
    facts=facts("Hellenic Football Federation", "Galanolefki", "Southern Europe", "Athina", 10.4, "Euro", 1.17, (64, 58, 88, 68, 64)),
    domestic_weight=58, heritage={"greek": 95, "balkan": 5},
    foreign=[("POR", 1.2), ("ESP", 1.2), ("BRA", 1), ("ARG", 1), ("SRB", 0.8), ("CYP", 0.8), ("FRA", 0.6), ("NGA", 0.6), ("SEN", 0.5),
             ("CRO", 0.5), ("MAR", 0.5)],
    north=["Makedonia", "Thraki", "Ipeiros", "Thessalia"],
    south=["Attiki", "Peloponnisos", "Dytiki Ellada", "Sterea Ellada", "Kriti", "Nisia Aigaiou"],
    towns="""
Athina|Attiki|3150
Thessaloniki|Makedonia|1000
Patra|Dytiki Ellada|215
Irakleio|Kriti|180
Peiraias|Attiki|165
Larisa|Thessalia|165
Volos|Thessalia|145
Ioannina|Ipeiros|112
Chania|Kriti|110
Agrinio|Dytiki Ellada|106
Chalkida|Sterea Ellada|102
Kerkyra|Ipeiros|100
Katerini|Makedonia|85
Trikala|Thessalia|81
Serres|Makedonia|76
Lamia|Sterea Ellada|75
Alexandroupoli|Thraki|72
Kozani|Makedonia|71
Kavala|Makedonia|70
Kalamata|Peloponnisos|70
Komotini|Thraki|66
Veroia|Makedonia|66
Xanthi|Thraki|65
Drama|Makedonia|58
Karditsa|Thessalia|56
Rethymno|Kriti|55
Giannitsa|Makedonia|52
Rodos|Nisia Aigaiou|50
Tripoli|Peloponnisos|47
Pyrgos|Dytiki Ellada|47
Mytilini|Nisia Aigaiou|38
Florina|Makedonia|32
Levadeia|Sterea Ellada|30
""")

NATIONS["norway"] = dict(
    code="NOR", country="Norway", coefficient=36.0, strength=-11, style="norwegian",
    top=L("Fjordligaen", "Fjordligaen", 16, 2, 2), second=L("Fjord 1. divisjon", "1. divisjon", 16),
    cup=("Fjordcupen", "Fjordcupen"), super=("Fjord Supercup", "Supercup"),
    stadium=("Nasjonalstadion Fjordparken", "Oslo", 28000),
    facts=facts("Football Association of Norway", "Landslaget", "Northern Europe", "Oslo", 5.5, "Norwegian krone", 13.5, (66, 66, 80, 74, 94)),
    domestic_weight=62, heritage={"norwegian": 90, "west_african": 6, "north_african": 4},
    foreign=[("SWE", 2.5), ("DEN", 2), ("SCO", 0.5), ("NGA", 0.6), ("GHA", 0.6), ("SEN", 0.4), ("BRA", 0.4),
             ("NED", 0.4), ("ENG", 0.4), ("SRB", 0.3)],
    north=["Nord-Norge", "Trøndelag", "Vestlandet"],
    south=["Østlandet", "Sørlandet"],
    towns="""
Oslo|Østlandet|710
Bergen|Vestlandet|290
Trondheim|Trøndelag|215
Stavanger|Vestlandet|150
Kristiansand|Sørlandet|115
Drammen|Østlandet|105
Lillestrøm|Østlandet|90
Fredrikstad|Østlandet|85
Sandnes|Vestlandet|83
Tromsø|Nord-Norge|78
Ålesund|Vestlandet|67
Sandefjord|Østlandet|65
Sarpsborg|Østlandet|60
Tønsberg|Østlandet|58
Skien|Østlandet|56
Bodø|Nord-Norge|53
Moss|Østlandet|50
Larvik|Østlandet|48
Arendal|Sørlandet|45
Haugesund|Vestlandet|38
Molde|Vestlandet|33
Hamar|Østlandet|32
Halden|Østlandet|31
Gjøvik|Østlandet|31
Lillehammer|Østlandet|29
Kongsberg|Østlandet|28
Mo i Rana|Nord-Norge|26
Harstad|Nord-Norge|25
Stjørdal|Trøndelag|25
Kristiansund|Vestlandet|24
Steinkjer|Trøndelag|24
Narvik|Nord-Norge|22
Levanger|Trøndelag|20
Egersund|Vestlandet|16
Sogndal|Vestlandet|12
""")

NATIONS["poland"] = dict(
    code="POL", country="Poland", coefficient=35.0, strength=-10, style="polish",
    top=L("Liga Orła", "Liga Orła", 18, 2, 3), second=L("Pierwsza Liga Orła", "I Liga", 18),
    cup=("Puchar Rzeczypospolitej", "Puchar RP"), super=("Superpuchar Orła", "Superpuchar"),
    stadium=("Stadion Narodowy nad Wisłą", "Warszawa", 58000),
    facts=facts("Polish Football Association", "Biało-czerwoni", "Central Europe", "Warszawa", 36.6, "Polish złoty", 5.0, (68, 60, 82, 70, 72)),
    domestic_weight=62, heritage={"polish_home": 100},
    foreign=[("UKR", 1), ("POR", 1), ("ESP", 1), ("SVK", 0.8), ("CZE", 0.6), ("CRO", 0.6), ("SRB", 0.6), ("BRA", 0.6), ("NGA", 0.5),
             ("SEN", 0.4), ("GER", 0.4)],
    north=["Pomorskie", "Zachodniopomorskie", "Warmińsko-Mazurskie", "Kujawsko-Pomorskie", "Podlaskie", "Wielkopolskie", "Mazowieckie",
           "Lubuskie"],
    south=["Dolnośląskie", "Opolskie", "Śląskie", "Małopolskie", "Podkarpackie", "Świętokrzyskie", "Lubelskie", "Łódzkie"],
    towns="""
Warszawa|Mazowieckie|1860
Kraków|Małopolskie|800
Wrocław|Dolnośląskie|675
Łódź|Łódzkie|655
Poznań|Wielkopolskie|540
Gdańsk|Pomorskie|485
Szczecin|Zachodniopomorskie|390
Lublin|Lubelskie|335
Bydgoszcz|Kujawsko-Pomorskie|330
Białystok|Podlaskie|295
Katowice|Śląskie|285
Gdynia|Pomorskie|245
Częstochowa|Śląskie|210
Radom|Mazowieckie|200
Rzeszów|Podkarpackie|197
Toruń|Kujawsko-Pomorskie|195
Sosnowiec|Śląskie|190
Kielce|Świętokrzyskie|185
Gliwice|Śląskie|175
Zabrze|Śląskie|170
Olsztyn|Warmińsko-Mazurskie|170
Bielsko-Biała|Śląskie|168
Bytom|Śląskie|160
Zielona Góra|Lubuskie|140
Opole|Opolskie|127
Tychy|Śląskie|127
Płock|Mazowieckie|116
Chorzów|Śląskie|106
Legnica|Dolnośląskie|98
Nowy Sącz|Małopolskie|83
Lubin|Dolnośląskie|72
Głogów|Dolnośląskie|66
Ełk|Warmińsko-Mazurskie|61
Mielec|Podkarpackie|60
Stalowa Wola|Podkarpackie|58
Wodzisław Śląski|Śląskie|47
Puławy|Lubelskie|46
Łęczna|Lubelskie|19
Grodzisk Wielkopolski|Wielkopolskie|15
""")

NATIONS["denmark"] = dict(
    code="DEN", country="Denmark", coefficient=34.0, strength=-10, style="danish",
    top=L("Dannebrog Ligaen", "Dannebrog", 12, 3, 2), second=L("Dannebrog 1. Division", "1. Division", 12, 3),
    cup=("Rigspokalen", "Rigspokalen"), super=("Dannebrog Supercup", "Supercup"),
    stadium=("Nationalstadion ved Øresund", "København", 38000),
    facts=facts("Danish Football Union", "De Rød-Hvide", "Northern Europe", "København", 5.9, "Danish krone", 8.7, (74, 72, 84, 80, 92)),
    domestic_weight=60, heritage={"danish": 88, "west_african": 6, "north_african": 6},
    foreign=[("SWE", 2), ("NOR", 1.5), ("NGA", 0.6), ("GHA", 0.6), ("NED", 0.4), ("GER", 0.4), ("BRA", 0.4), ("SRB", 0.3), ("SEN", 0.3)],
    north=["Nordjylland", "Midtjylland"],
    south=["Syddanmark", "Sjælland", "Hovedstaden"],
    towns="""
København|Hovedstaden|660
Aarhus|Midtjylland|290
Odense|Syddanmark|182
Aalborg|Nordjylland|120
Esbjerg|Syddanmark|72
Randers|Midtjylland|63
Kolding|Syddanmark|62
Horsens|Midtjylland|61
Vejle|Syddanmark|60
Lyngby|Hovedstaden|57
Roskilde|Sjælland|52
Herning|Midtjylland|51
Silkeborg|Midtjylland|50
Helsingør|Hovedstaden|47
Næstved|Sjælland|44
Fredericia|Syddanmark|41
Viborg|Midtjylland|41
Køge|Sjælland|38
Holstebro|Midtjylland|37
Hillerød|Hovedstaden|36
Brøndby|Hovedstaden|35
Slagelse|Sjælland|34
Sønderborg|Syddanmark|27
Hjørring|Nordjylland|25
Frederikshavn|Nordjylland|23
Farum|Hovedstaden|20
Ikast|Midtjylland|16
Hobro|Nordjylland|12
""")

NATIONS["austria"] = dict(
    code="AUT", country="Austria", coefficient=32.0, strength=-10, style="austrian",
    top=L("Alpen Bundesliga", "Alpenliga", 12, 3, 1), second=L("Alpen 2. Liga", "2. Liga", 16),
    cup=("Republikpokal", "Republikpokal"), super=("Alpen-Supercup", "Supercup"),
    stadium=("Nationalstadion an der Donau", "Wien", 50000),
    facts=facts("Austrian Football Association", "Das Team", "Central Europe", "Wien", 9.1, "Euro", 1.17, (70, 68, 80, 76, 88)),
    domestic_weight=60, heritage={"german": 82, "balkan": 12, "turkish": 6},
    foreign=[("GER", 3), ("SUI", 0.8), ("CRO", 1), ("BIH", 0.8), ("SRB", 0.8), ("HUN", 0.6), ("SVK", 0.4), ("NGA", 0.5), ("GHA", 0.4),
             ("BRA", 0.4), ("DEN", 0.3)],
    north=["Wien", "Niederösterreich", "Oberösterreich", "Burgenland", "Salzburg"],
    south=["Steiermark", "Kärnten", "Tirol", "Vorarlberg"],
    towns="""
Wien|Wien|2000
Graz|Steiermark|300
Linz|Oberösterreich|210
Salzburg|Salzburg|157
Innsbruck|Tirol|132
Klagenfurt|Kärnten|102
Villach|Kärnten|64
Wels|Oberösterreich|63
Sankt Pölten|Niederösterreich|56
Dornbirn|Vorarlberg|50
Wiener Neustadt|Niederösterreich|47
Steyr|Oberösterreich|38
Feldkirch|Vorarlberg|35
Bregenz|Vorarlberg|30
Leonding|Oberösterreich|29
Klosterneuburg|Niederösterreich|28
Baden|Niederösterreich|26
Wolfsberg|Kärnten|25
Leoben|Steiermark|25
Krems|Niederösterreich|25
Traun|Oberösterreich|25
Amstetten|Niederösterreich|24
Lustenau|Vorarlberg|23
Kapfenberg|Steiermark|22
Kufstein|Tirol|20
Eisenstadt|Burgenland|16
Schwaz|Tirol|14
Ried im Innkreis|Oberösterreich|12
Hartberg|Steiermark|7
Altach|Vorarlberg|7
Mattersburg|Burgenland|7
Horn|Niederösterreich|6
""")

NATIONS["switzerland"] = dict(
    code="SUI", country="Switzerland", coefficient=31.0, strength=-10, style="swiss",
    top=L("Helvetia Super League", "Helvetia", 12, 3, 2), second=L("Helvetia Challenge League", "Challenge League", 10, 4),
    cup=("Helvetia Cup", "Helvetia Cup"), super=("Helvetia Supercup", "Supercup"),
    stadium=("Stade National Helvetia", "Bern", 32000),
    facts=facts("Swiss Football Association", "La Nati", "Central Europe", "Bern", 8.9, "Swiss franc", 1.12, (72, 72, 78, 78, 94)),
    domestic_weight=55, heritage={"german": 52, "french": 22, "italian": 8, "balkan": 13, "west_african": 5},
    foreign=[("GER", 1.5), ("FRA", 1.5), ("ITA", 1), ("AUT", 0.6), ("POR", 0.8), ("BRA", 0.4), ("CIV", 0.5), ("SEN", 0.4), ("SRB", 0.5),
             ("CRO", 0.4)],
    north=["Zürich", "Nordwestschweiz", "Bern", "Ostschweiz", "Zentralschweiz"],
    south=["Romandie", "Ticino", "Wallis"],
    towns="""
Zürich|Zürich|420
Genève|Romandie|205
Basel|Nordwestschweiz|175
Lausanne|Romandie|140
Bern|Bern|135
Winterthur|Zürich|118
Luzern|Zentralschweiz|83
St. Gallen|Ostschweiz|76
Lugano|Ticino|63
Biel|Bern|55
Thun|Bern|44
Neuchâtel|Romandie|44
Bellinzona|Ticino|43
Fribourg|Romandie|38
Chur|Ostschweiz|38
Schaffhausen|Ostschweiz|37
Sion|Wallis|34
Zug|Zentralschweiz|31
Yverdon-les-Bains|Romandie|30
Kriens|Zentralschweiz|28
Wil|Ostschweiz|24
Carouge|Romandie|23
Nyon|Romandie|22
Aarau|Nordwestschweiz|21
Baden|Nordwestschweiz|20
Solothurn|Nordwestschweiz|17
""")

NATIONS["scotland"] = dict(
    code="SCO", country="Scotland", coefficient=30.0, strength=-10, style="scottish",
    top=L("Caledonian Premiership", "Premiership", 12, 3, 2), second=L("Caledonian Championship", "Championship", 10, 4),
    cup=("Thistle Cup", "Thistle Cup"), super=("Caledonian Shield", "Shield"),
    stadium=("National Stadium of Caledonia", "Glasgow", 51000),
    facts=facts("Scottish Football Association", "The Tartan Army", "Northern Europe", "Edinburgh", 5.5, "Pound sterling", 1.0,
                (62, 56, 90, 72, 80)),
    domestic_weight=62, heritage={"scottish": 95, "english": 5},
    foreign=[("ENG", 4), ("IRL", 1.5), ("NED", 0.4), ("AUT", 0.3), ("NGA", 0.4), ("GHA", 0.3),
             ("DEN", 0.3), ("NOR", 0.3), ("POR", 0.3), ("CRO", 0.3)],
    north=["Highlands", "Grampian", "Tayside", "Fife"],
    south=["Lothian", "Strathclyde", "Ayrshire", "Central", "Borders", "Dumfries and Galloway"],
    towns="""
Glasgow|Strathclyde|635
Edinburgh|Lothian|530
Aberdeen|Grampian|200
Dundee|Tayside|150
Paisley|Strathclyde|77
East Kilbride|Strathclyde|75
Livingston|Lothian|57
Hamilton|Strathclyde|54
Dunfermline|Fife|54
Cumbernauld|Strathclyde|50
Kirkcaldy|Fife|50
Inverness|Highlands|48
Perth|Tayside|47
Ayr|Ayrshire|46
Kilmarnock|Ayrshire|46
Greenock|Strathclyde|42
Stirling|Central|37
Airdrie|Strathclyde|36
Falkirk|Central|35
Dumfries|Dumfries and Galloway|33
Motherwell|Strathclyde|32
Elgin|Grampian|25
Arbroath|Tayside|24
Alloa|Central|20
Peterhead|Grampian|19
Galashiels|Borders|13
Montrose|Tayside|12
Dingwall|Highlands|6
""")

NATIONS["sweden"] = dict(
    code="SWE", country="Sweden", coefficient=28.0, strength=-12, style="swedish",
    top=L("Kronligan", "Kronligan", 16, 2, 3), second=L("Kronettan", "Kronettan", 16),
    cup=("Rikscupen", "Rikscupen"), super=("Kronsupercupen", "Supercupen"),
    stadium=("Nationalarenan Tre Kronor", "Stockholm", 50000),
    facts=facts("Swedish Football Association", "Blågult", "Northern Europe", "Stockholm", 10.5, "Swedish krona", 13.6, (68, 66, 80, 76, 90)),
    domestic_weight=60, heritage={"swedish": 80, "balkan": 8, "west_african": 6, "north_african": 6},
    foreign=[("NOR", 1.5), ("DEN", 1.5), ("NGA", 0.6), ("GHA", 0.6), ("SRB", 0.4), ("BIH", 0.4), ("BRA", 0.4), ("ENG", 0.3), ("SEN", 0.3)],
    north=["Norrland", "Svealand", "Stockholm"],
    south=["Västra Götaland", "Östra Götaland", "Skåne", "Småland"],
    towns="""
Stockholm|Stockholm|985
Göteborg|Västra Götaland|600
Malmö|Skåne|360
Uppsala|Svealand|180
Västerås|Svealand|130
Örebro|Svealand|127
Linköping|Östra Götaland|117
Helsingborg|Skåne|113
Jönköping|Småland|100
Norrköping|Östra Götaland|98
Lund|Skåne|95
Umeå|Norrland|91
Solna|Stockholm|83
Gävle|Norrland|78
Borås|Västra Götaland|75
Södertälje|Stockholm|75
Halmstad|Västra Götaland|71
Eskilstuna|Svealand|70
Växjö|Småland|70
Karlstad|Svealand|67
Sundsvall|Norrland|58
Östersund|Norrland|52
Trollhättan|Västra Götaland|50
Luleå|Norrland|49
Kalmar|Småland|41
Kristianstad|Skåne|41
Skövde|Västra Götaland|39
Falun|Svealand|38
Varberg|Västra Götaland|36
Landskrona|Skåne|33
Falkenberg|Västra Götaland|23
Värnamo|Småland|20
Sölvesborg|Skåne|9
Degerfors|Svealand|7
""")

NATIONS["croatia"] = dict(
    code="CRO", country="Croatia", coefficient=26.0, strength=-11, style="croatian",
    top=L("Liga Jadran", "Liga Jadran", 10, 4, 1), second=L("Druga Liga Jadran", "Druga Liga", 12, 3),
    cup=("Kup Republike", "Kup Republike"), super=("Superkup Jadran", "Superkup"),
    stadium=("Nacionalni stadion Jadran", "Zagreb", 35000),
    facts=facts("Croatian Football Federation", "Vatreni", "Southern Europe", "Zagreb", 3.9, "Euro", 1.17, (80, 78, 92, 78, 66)),
    domestic_weight=64, heritage={"croatian": 100},
    foreign=[("BIH", 2), ("SRB", 0.4), ("MNE", 0.4), ("BRA", 0.5), ("NGA", 0.5), ("SEN", 0.3), ("ESP", 0.3), ("POR", 0.3)],
    north=["Zagreb", "Slavonija", "Sjeverna Hrvatska", "Središnja Hrvatska"],
    south=["Dalmacija", "Istra i Kvarner"],
    towns="""
Zagreb|Zagreb|770
Split|Dalmacija|160
Rijeka|Istra i Kvarner|108
Osijek|Slavonija|96
Zadar|Dalmacija|70
Velika Gorica|Zagreb|61
Pula|Istra i Kvarner|52
Slavonski Brod|Slavonija|50
Karlovac|Središnja Hrvatska|50
Varaždin|Sjeverna Hrvatska|43
Šibenik|Dalmacija|42
Dubrovnik|Dalmacija|41
Sisak|Središnja Hrvatska|40
Samobor|Zagreb|37
Bjelovar|Središnja Hrvatska|36
Vinkovci|Slavonija|31
Koprivnica|Sjeverna Hrvatska|28
Čakovec|Sjeverna Hrvatska|27
Zaprešić|Zagreb|25
Solin|Dalmacija|24
Vukovar|Slavonija|23
Požega|Slavonija|23
Virovitica|Sjeverna Hrvatska|19
Đakovo|Slavonija|18
Poreč|Istra i Kvarner|17
Makarska|Dalmacija|14
""")

NATIONS["serbia"] = dict(
    code="SRB", country="Serbia", coefficient=25.0, strength=-12, style="serbian",
    top=L("Superliga Morava", "Superliga", 16, 2, 2), second=L("Prva Liga Morava", "Prva Liga", 16),
    cup=("Kup Morave", "Kup Morave"), super=("Superkup Morave", "Superkup"),
    stadium=("Nacionalni stadion Morava", "Beograd", 53000),
    facts=facts("Football Association of Serbia", "Orlovi", "Southern Europe", "Beograd", 6.6, "Serbian dinar", 137.0, (70, 70, 90, 72, 58)),
    domestic_weight=64, heritage={"serbian": 100},
    foreign=[("MNE", 1.2), ("BIH", 1.2), ("CRO", 0.3), ("GHA", 0.6), ("NGA", 0.6), ("BRA", 0.5), ("SEN", 0.4), ("CMR", 0.3), ("UKR", 0.3)],
    north=["Beograd", "Vojvodina"],
    south=["Šumadija i Zapadna Srbija", "Južna i Istočna Srbija"],
    towns="""
Beograd|Beograd|1400
Novi Sad|Vojvodina|340
Niš|Južna i Istočna Srbija|260
Kragujevac|Šumadija i Zapadna Srbija|170
Leskovac|Južna i Istočna Srbija|130
Subotica|Vojvodina|120
Pančevo|Vojvodina|115
Kraljevo|Šumadija i Zapadna Srbija|110
Kruševac|Šumadija i Zapadna Srbija|110
Zrenjanin|Vojvodina|105
Čačak|Šumadija i Zapadna Srbija|105
Novi Pazar|Šumadija i Zapadna Srbija|105
Šabac|Šumadija i Zapadna Srbija|105
Smederevo|Šumadija i Zapadna Srbija|97
Valjevo|Šumadija i Zapadna Srbija|82
Vranje|Južna i Istočna Srbija|80
Sombor|Vojvodina|77
Sremska Mitrovica|Vojvodina|75
Loznica|Šumadija i Zapadna Srbija|75
Užice|Šumadija i Zapadna Srbija|70
Požarevac|Južna i Istočna Srbija|70
Jagodina|Šumadija i Zapadna Srbija|65
Pirot|Južna i Istočna Srbija|50
Zaječar|Južna i Istočna Srbija|50
Kikinda|Vojvodina|50
Paraćin|Šumadija i Zapadna Srbija|50
Vršac|Vojvodina|45
Inđija|Vojvodina|45
Bor|Južna i Istočna Srbija|40
Prokuplje|Južna i Istočna Srbija|38
Bačka Topola|Vojvodina|30
Ivanjica|Šumadija i Zapadna Srbija|30
Surdulica|Južna i Istočna Srbija|19
Lučani|Šumadija i Zapadna Srbija|18
Arilje|Šumadija i Zapadna Srbija|18
""")

NATIONS["hungary"] = dict(
    code="HUN", country="Hungary", coefficient=22.0, strength=-13, style="hungarian",
    top=L("Kárpát Liga", "Kárpát Liga", 12, 3, 2), second=L("Kárpát Liga II", "Kárpát II", 16),
    cup=("Köztársasági Kupa", "Köztársasági Kupa"), super=("Kárpát Szuperkupa", "Szuperkupa"),
    stadium=("Nemzeti Stadion a Dunánál", "Budapest", 67000),
    facts=facts("Hungarian Football Federation", "A Magyarok", "Central Europe", "Budapest", 9.6, "Hungarian forint", 470.0,
                (64, 56, 82, 66, 66)),
    domestic_weight=62, heritage={"hungarian": 100},
    foreign=[("SVK", 0.8), ("ROU", 0.8), ("SRB", 0.6), ("UKR", 0.6), ("CRO", 0.5), ("BIH", 0.4), ("NGA", 0.5), ("BRA", 0.4), ("NOR", 0.3),
             ("POR", 0.3)],
    north=["Budapest", "Pest", "Észak-Magyarország", "Észak-Alföld", "Közép-Dunántúl", "Nyugat-Dunántúl"],
    south=["Dél-Alföld", "Dél-Dunántúl"],
    towns="""
Budapest|Budapest|1700
Debrecen|Észak-Alföld|200
Szeged|Dél-Alföld|160
Miskolc|Észak-Magyarország|150
Pécs|Dél-Dunántúl|140
Győr|Nyugat-Dunántúl|130
Nyíregyháza|Észak-Alföld|117
Kecskemét|Dél-Alföld|110
Székesfehérvár|Közép-Dunántúl|95
Szombathely|Nyugat-Dunántúl|77
Szolnok|Észak-Alföld|70
Érd|Pest|68
Tatabánya|Közép-Dunántúl|65
Sopron|Nyugat-Dunántúl|62
Kaposvár|Dél-Dunántúl|60
Veszprém|Közép-Dunántúl|57
Békéscsaba|Dél-Alföld|57
Zalaegerszeg|Nyugat-Dunántúl|56
Eger|Észak-Magyarország|52
Nagykanizsa|Nyugat-Dunántúl|46
Dunaújváros|Közép-Dunántúl|43
Hódmezővásárhely|Dél-Alföld|43
Gödöllő|Pest|35
Vác|Pest|33
Mosonmagyaróvár|Nyugat-Dunántúl|33
Ajka|Közép-Dunántúl|28
Szentendre|Pest|26
Siófok|Dél-Dunántúl|25
Kazincbarcika|Észak-Magyarország|25
Paks|Dél-Dunántúl|18
Kisvárda|Észak-Alföld|16
Mezőkövesd|Észak-Magyarország|16
""")

NATIONS["ukraine"] = dict(
    code="UKR", country="Ukraine", coefficient=21.0, strength=-11, style="ukrainian",
    top=L("Dnipro Premier Liha", "Premier Liha", 16, 2, 2), second=L("Dnipro Persha Liha", "Persha Liha", 16),
    cup=("Kubok Respubliky", "Kubok Respubliky"), super=("Dnipro Superkubok", "Superkubok"),
    stadium=("Natsionalnyi Stadion Dnipro", "Kyiv", 70000),
    facts=facts("Ukrainian Association of Football", "Zhovto-blakytni", "Eastern Europe", "Kyiv", 37.0, "Ukrainian hryvnia", 53.0,
                (68, 64, 86, 68, 50)),
    domestic_weight=64, heritage={"ukrainian": 100},
    foreign=[("BRA", 1.5), ("POL", 0.3), ("SRB", 0.3), ("NGA", 0.5), ("GHA", 0.4), ("SEN", 0.3), ("CRO", 0.3),
             ("ROU", 0.3), ("COL", 0.3)],
    north=["Kyivshchyna", "Zakhid", "Tsentr"],
    south=["Skhid", "Pivden"],
    towns="""
Kyiv|Kyivshchyna|2950
Kharkiv|Skhid|1420
Odesa|Pivden|1010
Dnipro|Tsentr|980
Lviv|Zakhid|720
Zaporizhzhia|Pivden|710
Kryvyi Rih|Tsentr|600
Mykolaiv|Pivden|470
Vinnytsia|Tsentr|370
Chernihiv|Kyivshchyna|285
Poltava|Tsentr|280
Kherson|Pivden|280
Khmelnytskyi|Zakhid|275
Cherkasy|Tsentr|270
Chernivtsi|Zakhid|265
Zhytomyr|Kyivshchyna|260
Sumy|Skhid|255
Rivne|Zakhid|245
Ivano-Frankivsk|Zakhid|240
Kamianske|Tsentr|225
Ternopil|Zakhid|225
Kropyvnytskyi|Tsentr|220
Lutsk|Zakhid|215
Kremenchuk|Tsentr|215
Bila Tserkva|Kyivshchyna|205
Uzhhorod|Zakhid|115
Brovary|Kyivshchyna|110
Mukachevo|Zakhid|85
Oleksandriia|Tsentr|78
Drohobych|Zakhid|75
Izmail|Pivden|70
Irpin|Kyivshchyna|65
Kalush|Zakhid|65
Obukhiv|Kyivshchyna|33
""")

NATIONS["romania"] = dict(
    code="ROU", country="Romania", coefficient=19.0, strength=-13, style="romanian",
    top=L("Liga Dacia", "Liga Dacia", 16, 2, 2), second=L("Liga Dacia Doi", "Dacia 2", 20),
    cup=("Cupa Republicii", "Cupa Republicii"), super=("Supercupa Dacia", "Supercupa"),
    stadium=("Stadionul Național Dacia", "București", 55000),
    facts=facts("Romanian Football Federation", "Tricolorii", "Eastern Europe", "București", 19.0, "Romanian leu", 5.8, (62, 58, 86, 64, 62)),
    domestic_weight=62, heritage={"romanian": 95, "hungarian": 5},
    foreign=[("POR", 1), ("ESP", 0.6), ("SRB", 0.4), ("CRO", 0.4), ("BIH", 0.3), ("BRA", 0.5), ("NGA", 0.4), ("CPV", 0.3), ("HUN", 0.3),
             ("FRA", 0.3)],
    north=["Transilvania", "Moldova", "Maramureș-Crișana"],
    south=["București", "Muntenia", "Oltenia", "Dobrogea", "Banat"],
    towns="""
București|București|1720
Cluj-Napoca|Transilvania|325
Iași|Moldova|290
Constanța|Dobrogea|265
Timișoara|Banat|250
Brașov|Transilvania|240
Craiova|Oltenia|235
Galați|Moldova|220
Oradea|Maramureș-Crișana|185
Ploiești|Muntenia|180
Brăila|Muntenia|155
Arad|Banat|145
Pitești|Muntenia|140
Sibiu|Transilvania|135
Bacău|Moldova|130
Târgu Mureș|Transilvania|115
Baia Mare|Maramureș-Crișana|108
Buzău|Muntenia|103
Satu Mare|Maramureș-Crișana|92
Botoșani|Moldova|90
Râmnicu Vâlcea|Oltenia|90
Suceava|Moldova|85
Piatra Neamț|Moldova|85
Drobeta-Turnu Severin|Oltenia|80
Târgu Jiu|Oltenia|78
Târgoviște|Muntenia|73
Focșani|Moldova|72
Bistrița|Transilvania|70
Tulcea|Dobrogea|65
Alba Iulia|Transilvania|63
Slatina|Oltenia|62
Reșița|Banat|58
Hunedoara|Transilvania|55
Sfântu Gheorghe|Transilvania|54
Voluntari|București|47
Mediaș|Transilvania|45
Miercurea Ciuc|Transilvania|37
Petroșani|Oltenia|33
Mioveni|Muntenia|31
Mangalia|Dobrogea|30
""")

NATIONS["cyprus"] = dict(
    code="CYP", country="Cyprus", coefficient=18.0, strength=-14, style="greek",
    top=L("Liga Afroditis", "Afroditis", 14, 2, 2), second=L("Liga Afroditis B", "Afroditis B", 14),
    cup=("Kypello Nisou", "Kypello Nisou"), super=("Afroditi Super Cup", "Super Cup"),
    stadium=("Ethniko Stadio Afroditis", "Lefkosia", 23000),
    facts=facts("Cyprus Football Association", "Galanolefki", "Southern Europe", "Lefkosia", 1.3, "Euro", 1.17, (45, 40, 82, 52, 70)),
    domestic_weight=50, heritage={"greek": 100},
    foreign=[("GRE", 4), ("POR", 1.5), ("ESP", 1), ("BRA", 1), ("ARG", 0.5), ("SRB", 0.6), ("CRO", 0.4), ("NGA", 0.6), ("SEN", 0.5),
             ("CPV", 0.4), ("NED", 0.3)],
    north=["Lefkosia", "Ammochostos", "Larnaka"],
    south=["Lemesos", "Pafos"],
    towns="""
Lefkosia|Lefkosia|330
Lemesos|Lemesos|240
Larnaka|Larnaka|145
Pafos|Pafos|90
Strovolos|Lefkosia|70
Lakatamia|Lefkosia|40
Kato Polemidia|Lemesos|23
Aradippou|Larnaka|20
Aglantzia|Lefkosia|20
Latsia|Lefkosia|17
Paralimni|Ammochostos|15
Germasogeia|Lemesos|14
Ypsonas|Lemesos|12
Dali|Lefkosia|11
Geroskipou|Pafos|9
Tseri|Lefkosia|8
Xylofagou|Larnaka|7
Dromolaxia|Larnaka|7
Deryneia|Ammochostos|6
Kolossi|Lemesos|6
Peyia|Pafos|5
Athienou|Larnaka|5
Chlorakas|Pafos|5
Ayia Napa|Ammochostos|4
Sotira|Ammochostos|4
Kiti|Larnaka|4
Akaki|Lefkosia|4
Episkopi|Lemesos|4
Achna|Ammochostos|2
Peristerona|Lefkosia|2
Astromeritis|Lefkosia|2
Polis Chrysochous|Pafos|2
""")

NATIONS["slovakia"] = dict(
    code="SVK", country="Slovakia", coefficient=15.0, strength=-14, style="slovak",
    top=L("Tatra Liga", "Tatra Liga", 12, 3, 1), second=L("Tatra Liga 2", "Tatra 2", 16),
    cup=("Pohár Tatier", "Pohár Tatier"), super=("Superpohár Tatier", "Superpohár"),
    stadium=("Národný štadión pod Tatrami", "Bratislava", 22000),
    facts=facts("Slovak Football Association", "Sokoli", "Central Europe", "Bratislava", 5.4, "Euro", 1.17, (60, 56, 76, 64, 68)),
    domestic_weight=62, heritage={"slovak": 88, "hungarian": 12},
    foreign=[("CZE", 2.5), ("HUN", 0.6), ("UKR", 0.5), ("SRB", 0.4), ("CRO", 0.3), ("NGA", 0.5), ("BRA", 0.3), ("POL", 0.3), ("GHA", 0.3)],
    north=["Žilinský", "Prešovský", "Trenčiansky", "Banskobystrický"],
    south=["Bratislavský", "Trnavský", "Nitriansky", "Košický"],
    towns="""
Bratislava|Bratislavský|475
Košice|Košický|228
Prešov|Prešovský|85
Žilina|Žilinský|80
Nitra|Nitriansky|77
Banská Bystrica|Banskobystrický|76
Trnava|Trnavský|63
Trenčín|Trenčiansky|54
Martin|Žilinský|52
Poprad|Prešovský|50
Prievidza|Trenčiansky|44
Zvolen|Banskobystrický|41
Považská Bystrica|Trenčiansky|38
Michalovce|Košický|38
Nové Zámky|Nitriansky|37
Spišská Nová Ves|Košický|36
Komárno|Nitriansky|33
Levice|Nitriansky|32
Humenné|Prešovský|32
Bardejov|Prešovský|32
Liptovský Mikuláš|Žilinský|30
Piešťany|Trnavský|27
Ružomberok|Žilinský|26
Dubnica nad Váhom|Trenčiansky|24
Pezinok|Bratislavský|23
Dunajská Streda|Trnavský|22
Rimavská Sobota|Banskobystrický|22
Senica|Trnavský|20
Skalica|Trnavský|15
Šamorín|Bratislavský|13
Zlaté Moravce|Nitriansky|11
Podbrezová|Banskobystrický|4
""")

# Nation facts and coefficients for the five packs that already existed
# (their own builders write everything else).
EXISTING = {
    "england": (95.0, (None, "London", 90000),
                facts("The Football Association", "The Three Lions", "Northern Europe", "London", 57.0, "Pound sterling", 1.0,
                      (86, 82, 95, 92, 88))),
    "italy": (85.0, (None, "Roma", 72000),
              facts("Italian Football Federation", "Gli Azzurri", "Southern Europe", "Roma", 59.0, "Euro", 1.17, (84, 76, 95, 88, 80))),
    "spain": (80.0, (None, "Madrid", 68000),
              facts("Royal Spanish Football Federation", "La Roja", "Southern Europe", "Madrid", 48.0, "Euro", 1.17, (88, 86, 94, 92, 82))),
    "germany": (75.0, (None, "Berlin", 74000),
                facts("German Football Association", "Die Mannschaft", "Central Europe", "Berlin", 84.0, "Euro", 1.17, (86, 84, 92, 93, 90))),
    "france": (62.0, (None, "Paris", 80000),
               facts("French Football Federation", "Les Bleus", "Western Europe", "Paris", 68.0, "Euro", 1.17, (90, 90, 88, 92, 86))),
}


def nation_block(f, stadium):
    name, city, capacity = stadium
    return {
        "association": f["association"], "short_name": f.get("short", ""), "nickname": f["nickname"], "region": f["region"],
        "capital": f["capital"], "population_m": f["population_m"], "currency": f["currency"], "exchange_rate": f["exchange_rate"],
        "reputation": f["rating"][0], "youth_rating": f["rating"][1], "game_importance": f["rating"][2], "development": f["rating"][3],
        "economy": f["rating"][4], "national_stadium": {"name": name, "city": city, "capacity": capacity},
    }


def update_existing():
    """Adds `coefficient` and `nation` to the five older packs' pack.json, in place."""
    root = os.path.join(os.path.dirname(__file__), "..")
    for key, (coefficient, stadium, f) in EXISTING.items():
        path = os.path.join(root, key, "pack.json")
        with open(path, encoding="utf-8") as fh:
            info = json.load(fh)
        if stadium[0] is None:
            with open(os.path.join(root, key, "naming.json"), encoding="utf-8") as fh:
                stadium = (json.load(fh)["stadium_names"]["national_stadium"],) + stadium[1:]
        info["coefficient"] = coefficient
        info["nation"] = nation_block(f, stadium)
        if key == "england":
            for k in NATIONS:
                if k not in info["abroad"]:
                    info["abroad"].append(k)
        with open(path, "w", encoding="utf-8") as fh:
            json.dump(info, fh, ensure_ascii=False, indent=1)
            fh.write("\n")


def main():
    for key, n in NATIONS.items():
        pack = pack_info(key, n)
        town_list = towns(n["towns"])
        check_regions(pack, town_list)
        clubs = n["top"]["size"] + n["second"]["size"]
        assert len(town_list) >= clubs, (key, len(town_list), clubs)
        prefix = n["code"].lower()
        write(key, {
            "pack.json": pack,
            "towns.json": town_list,
            "competitions.json": leagues(prefix, n),
            "names.json": names(n),
            "naming.json": naming(n["style"], n["stadium"][0]),
            # Real names the generator must avoid once the block is on.
            "blocklist.json": blocklist(key),
        })
        print(key, len(town_list), "towns,", clubs, "clubs")
    update_existing()


def blocklist(key):
    from europe_blocklists import BLOCK
    b = BLOCK[key]
    return {k: sorted(set(b[k])) for k in ("clubs", "stadiums", "people", "words")}


if __name__ == "__main__":
    main()
