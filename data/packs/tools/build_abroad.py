"""Writes the nation packs abroad (italy, spain, germany, france).

Run from the repository root:  python3 data/packs/tools/build_abroad.py

Real place names are used for towns and regions. Every league, cup,
club, stadium and person is generated. Real-world names are also supported.
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from cultures import HAIR_STYLES, culture  # noqa: E402

ROOT = os.path.join(os.path.dirname(__file__), "..")

COLOUR_HEX = [
    ("Red", "#C8102E"), ("Blue", "#1D428A"), ("Sky Blue", "#6CABDD"), ("Navy", "#0B1F41"), ("White", "#F5F5F5"), ("Black", "#151515"),
    ("Yellow", "#F2C200"), ("Amber", "#FFA000"), ("Green", "#1B7F3B"), ("Claret", "#7A263A"), ("Orange", "#F26A21"), ("Purple", "#5B2C83"),
    ("Maroon", "#6D1A36"), ("Royal Blue", "#1F4FA3"), ("Gold", "#C9A227"), ("Teal", "#00807F"),
]

FORMATIONS = ["4-4-2", "4-3-3", "4-2-3-1", "4-1-4-1", "3-5-2", "3-4-3", "5-3-2", "4-4-1-1", "4-3-1-2"]


def towns(rows):
    out = []
    for line in rows.strip().splitlines():
        name, region, pop = [x.strip() for x in line.split("|")]
        out.append({"name": name, "region": region, "population_k": int(pop)})
    return out


def regions(north, south):
    return [{"name": r, "half": "north"} for r in north] + [{"name": r, "half": "south"} for r in south]


def nations(domestic, others):
    out = [{"code": domestic[0], "name": domestic[1], "weight": domestic[2], "domestic": True, "heritage": domestic[3]}]
    for code, name, weight, heritage in others:
        out.append({"code": code, "name": name, "weight": weight, "heritage": heritage})
    return out


def write(key, files):
    d = os.path.join(ROOT, key)
    os.makedirs(d, exist_ok=True)
    for name, data in files.items():
        with open(os.path.join(d, name), "w", encoding="utf-8") as f:
            json.dump(data, f, ensure_ascii=False, indent=1)
            f.write("\n")


def check_regions(pack, town_list):
    names = {r["name"] for r in pack["regions"]}
    for t in town_list:
        assert t["region"] in names, (pack["key"], t)
    seen = set()
    for t in town_list:
        assert t["name"] not in seen, t["name"]
        seen.add(t["name"])


def league_set(prefix, top, second, cup, super_cup, sizes, stadium):
    top_size, second_size = sizes
    return [
        {"key": f"{prefix}_div1", "name": top[0], "short_name": top[1], "kind": "league", "tier": 1, "size": top_size,
         "auto_promotion": 0, "playoff_places": None, "relegation": 3, "playable": True,
         "format": f"Double round robin, {2 * (top_size - 1)} matches. Bottom three relegated."},
        {"key": f"{prefix}_div2", "name": second[0], "short_name": second[1], "kind": "league", "tier": 2, "size": second_size,
         "auto_promotion": 2, "playoff_places": [3, 6], "relegation": 0, "playable": False,
         "format": f"Background league simulated with the fast model, {2 * (second_size - 1)} matches. "
                   "Top two promoted, 3rd to 6th play off for one place."},
        {"key": f"{prefix}_cup", "name": cup[0], "short_name": cup[1], "kind": "cup", "eligible_tiers": [1, 2], "playable": True,
         "cup_style": "national",
         "format": "Knockout for both divisions. A first round trims the field to 32 (the strongest clubs wait), "
                   f"then one-off ties with extra time and penalties. Final at the {stadium}."},
        {"key": f"{prefix}_super", "name": super_cup[0], "short_name": super_cup[1], "kind": "cup", "eligible_tiers": [1], "playable": True,
         "cup_style": "super",
         "format": f"One match before the season at the {stadium}: league champion against the cup winner "
                   "(the two best-known top-flight clubs in the first season)."},
    ]


def naming(suffixes, prefixes, colour_nicknames, fallbacks, stadium, agency_patterns, agency_words):
    return {
        "club_suffixes": suffixes,
        "prefix_suffixes": prefixes,
        "colours": [{"name": n, "hex": h, "nickname": colour_nicknames.get(n)} for n, h in COLOUR_HEX],
        "nickname_fallbacks": fallbacks,
        "stadium_names": stadium,
        "formations": FORMATIONS,
        "agency_patterns": agency_patterns,
        "agency_words": agency_words,
        # Press abroad is not modelled yet: journalists all work in the home nation.
        "media_outlets": [],
    }


def names(cultures, nation_list):
    return {
        "cultures": {k: culture(k) for k in cultures},
        "nations": nation_list,
        "hair_styles": HAIR_STYLES,
        "hair_styles_bald_age": 33,
    }


def lines(text):
    return [x.strip() for x in text.strip().splitlines() if x.strip()]


# ---------------------------------------------------------------- Italy

IT_TOWNS = towns("""
Roma|Lazio|2750
Milano|Lombardia|1370
Napoli|Campania|910
Torino|Piemonte|840
Palermo|Sicilia|630
Genova|Liguria|560
Bologna|Emilia-Romagna|390
Firenze|Toscana|360
Bari|Puglia|315
Catania|Sicilia|300
Verona|Veneto|255
Venezia|Veneto|250
Messina|Sicilia|220
Padova|Veneto|205
Trieste|Friuli-Venezia Giulia|200
Brescia|Lombardia|196
Parma|Emilia-Romagna|196
Prato|Toscana|195
Taranto|Puglia|190
Modena|Emilia-Romagna|185
Reggio Calabria|Calabria|170
Reggio Emilia|Emilia-Romagna|170
Perugia|Umbria|162
Ravenna|Emilia-Romagna|155
Livorno|Toscana|155
Cagliari|Sardegna|150
Rimini|Emilia-Romagna|150
Foggia|Puglia|145
Ferrara|Emilia-Romagna|130
Salerno|Campania|128
Latina|Lazio|127
Sassari|Sardegna|125
Monza|Lombardia|123
Bergamo|Lombardia|120
Pescara|Abruzzo|119
Trento|Trentino-Alto Adige|118
Siracusa|Sicilia|117
Forlì|Emilia-Romagna|117
Vicenza|Veneto|110
Terni|Umbria|107
Bolzano|Trentino-Alto Adige|107
Piacenza|Emilia-Romagna|103
Novara|Piemonte|102
Ancona|Marche|99
Udine|Friuli-Venezia Giulia|99
Arezzo|Toscana|98
Andria|Puglia|98
Cesena|Emilia-Romagna|96
Lecce|Puglia|95
Pesaro|Marche|95
La Spezia|Liguria|93
Alessandria|Piemonte|92
Pisa|Toscana|90
Lucca|Toscana|89
Catanzaro|Calabria|88
Treviso|Veneto|85
Brindisi|Puglia|85
Como|Lombardia|84
Varese|Lombardia|80
Cremona|Lombardia|72
Cosenza|Calabria|66
Crotone|Calabria|64
Benevento|Campania|58
Avellino|Campania|54
Empoli|Toscana|49
Lecco|Lombardia|48
Ascoli|Marche|47
Frosinone|Lazio|46
L'Aquila|Abruzzo|69
Potenza|Basilicata|65
Matera|Basilicata|60
Campobasso|Molise|48
Aosta|Valle d'Aosta|34
Savona|Liguria|60
""")

IT_PACK = {
    "key": "italy",
    "name": "Italy: fictional top two divisions",
    "country": "Italy",
    "nation_code": "ITA",
    "start_date": "2026-07-01",
    "regions": regions(
        ["Valle d'Aosta", "Piemonte", "Lombardia", "Liguria", "Trentino-Alto Adige", "Veneto", "Friuli-Venezia Giulia", "Emilia-Romagna", "Toscana"],
        ["Marche", "Umbria", "Lazio", "Abruzzo", "Molise", "Campania", "Puglia", "Basilicata", "Calabria", "Sicilia", "Sardegna"],
    ),
}

IT_STADIUM = "Stadio Nazionale della Penisola"

IT_COMPETITIONS = league_set(
    "ita",
    ("Lega Peninsulare", "Peninsulare"),
    ("Lega Peninsulare Cadetti", "Cadetti"),
    ("Coppa del Tricolore", "Coppa Tricolore"),
    ("Supercoppa Peninsulare", "Supercoppa"),
    (20, 20),
    IT_STADIUM,
)

IT_NAMES = names(
    ["italian", "brazilian", "argentine", "balkan", "west_african", "french", "spanish", "nordic", "polish", "dutch", "portuguese", "north_african"],
    nations(
        ("ITA", "Italy", 62, {"italian": 92, "west_african": 4, "brazilian": 2, "north_african": 2}),
        [
            ("BRA", "Brazil", 3, {"brazilian": 100}),
            ("ARG", "Argentina", 3, {"argentine": 100}),
            ("URU", "Uruguay", 1, {"argentine": 100}),
            ("CRO", "Croatia", 1.5, {"balkan": 100}),
            ("SRB", "Serbia", 1.5, {"balkan": 100}),
            ("SEN", "Senegal", 1.5, {"west_african": 100}),
            ("CIV", "Côte d'Ivoire", 1, {"west_african": 100}),
            ("NGA", "Nigeria", 1, {"west_african": 100}),
            ("FRA", "France", 1.5, {"french": 75, "west_african": 15, "north_african": 10}),
            ("ESP", "Spain", 1, {"spanish": 100}),
            ("POR", "Portugal", 1, {"portuguese": 100}),
            ("NED", "Netherlands", 1, {"dutch": 100}),
            ("POL", "Poland", 1.5, {"polish": 100}),
            ("DEN", "Denmark", 0.8, {"nordic": 100}),
            ("SWE", "Sweden", 0.8, {"nordic": 100}),
            ("MAR", "Morocco", 0.8, {"north_african": 100}),
        ],
    ),
)

IT_NAMING = naming(
    {"Unione": 7, "Sporting": 5, "Polisportiva": 3, "Virtus": 4, "Libertas": 3, "Audace": 2, "Fulgor": 2, "Vigor": 2, "Pro": 2, "Calcio": 3},
    ["Unione", "Sporting", "Polisportiva", "Virtus", "Libertas", "Audace", "Fulgor", "Vigor", "Pro"],
    {"Red": "I Rossi", "Blue": "I Blu", "Sky Blue": "I Celesti", "Navy": "I Blu Notte", "White": "I Bianchi", "Yellow": "I Gialli",
     "Amber": "Gli Ambrati", "Green": "I Verdi", "Claret": "I Bordeaux", "Orange": "Gli Arancioni", "Purple": "I Porpora",
     "Maroon": "I Marroni", "Royal Blue": "I Reali", "Gold": "Gli Ori", "Teal": "I Petrolio"},
    ["I Falchi", "Gli Orsi", "I Cervi", "Le Volpi", "I Gabbiani", "I Castori", "Le Rondini", "I Delfini", "I Mulinai", "I Tessitori",
     "I Barcaioli", "I Vignaioli", "I Fabbri", "I Pescatori", "I Pastori", "Le Civette", "I Ricci", "Gli Stambecchi", "I Gufi", "Le Api"],
    {
        "first_words": ["dei Pini", "del Lago", "dei Tigli", "del Mulino", "della Fonte", "dei Mille", "del Porto", "delle Querce", "del Castello",
                        "dei Cipressi", "della Torre", "del Ponte", "delle Rose", "dei Gelsi", "della Pace", "del Sole", "delle Mura", "della Stazione",
                        "degli Ulivi", "dei Platani"],
        "types": {"Stadio {first}": 8, "Arena {first}": 1, "Campo {first}": 2},
        "surname_share": 0.45,
        "national_stadium": IT_STADIUM,
    },
    ["{surname} Sport Management", "{word} Procuratori", "Agenzia {surname}", "{word} Calcio Talenti"],
    ["Orizzonte", "Bussola", "Ponte", "Faro", "Vela", "Stella Polare", "Quadrante", "Cardine", "Alba", "Meridiana"],
)

IT_BLOCK = {
    "clubs": lines("""
AC Milan
Milan
Inter
Internazionale
FC Internazionale Milano
Juventus
AS Roma
Roma
SS Lazio
Lazio
SSC Napoli
Napoli
ACF Fiorentina
Fiorentina
Atalanta
Bologna FC
Torino FC
Torino
Genoa
Genoa CFC
Sampdoria
UC Sampdoria
Udinese
Hellas Verona
Verona
Sassuolo
Cagliari
Lecce
US Lecce
Empoli
Salernitana
Monza
AC Monza
Spezia
Frosinone
Venezia
Unione Venezia
Cremonese
Parma
Parma Calcio
Como
Como 1907
Palermo
Bari
SSC Bari
Brescia
Pisa
Sudtirol
Südtirol
Cittadella
Modena
Reggiana
Catanzaro
Cosenza
Ternana
Ascoli
Feralpisalò
Lecco
Sampdoria
Chievo
ChievoVerona
Carpi
Benevento
Crotone
Pescara
Perugia
Livorno
Siena
Robur Siena
Novara
Vicenza
LR Vicenza
Padova
Calcio Padova
Triestina
Avellino
Catania
Messina
Foggia
Taranto
Salernitana
Piacenza
Ravenna
Rimini
Cesena
Arezzo
Pistoiese
Lucchese
Carrarese
Pontedera
Gubbio
Viterbese
Latina
Juve Stabia
Casertana
Potenza
Picerno
Monopoli
Andria
Fidelis Andria
Virtus Entella
Entella
Virtus Verona
Virtus Francavilla
Virtus Lanciano
Virtus Bergamo
Pro Vercelli
Pro Patria
Pro Sesto
Pro Piacenza
Audace Cerignola
Vis Pesaro
Alessandria
Novara
Piacenza
Mantova
Spal
SPAL
Treviso
Varese
Pordenone
Trento
Fiorenzuola
Imolese
Siracusa
Trapani
Akragas
Matera
Fermana
Sambenedettese
Olbia
Torres
Arzachena
Cavese
Nocerina
Turris
Giugliano
Sorrento
Savoia
Paganese
Rende
Vibonese
Reggina
Reggio Calabria
Bassano
Legnago
Renate
Albinoleffe
Giana Erminio
Pergolettese
Pro Livorno
Sporting Lucca
Virtus Roma
Virtus Bologna
Fortitudo Bologna
Unione Sanremo
Sanremese
"""),
    "stadiums": lines("""
San Siro
Stadio San Siro
Stadio Giuseppe Meazza
Giuseppe Meazza
Stadio Olimpico
Olimpico
Stadio Diego Armando Maradona
Stadio San Paolo
Allianz Stadium
Juventus Stadium
Stadio delle Alpi
Stadio Artemio Franchi
Artemio Franchi
Stadio Franchi
Stadio Marc'Antonio Bentegodi
Stadio Bentegodi
Stadio Luigi Ferraris
Stadio Ferraris
Stadio Renato Dall'Ara
Stadio Dall'Ara
Gewiss Stadium
Stadio Atleti Azzurri d'Italia
Stadio Friuli
Dacia Arena
Bluenergy Stadium
Mapei Stadium
Stadio Via del Mare
Unipol Domus
Stadio Sant'Elia
Stadio Ennio Tardini
Stadio Tardini
Stadio Arechi
Stadio della Vittoria
Stadio Olimpico Grande Torino
Stadio Euganeo
Stadio Benito Stirpe
Stadio Pierluigi Penzo
Stadio Penzo
Stadio Giovanni Zini
Stadio Zini
Stadio Brianteo
U-Power Stadium
Stadio Carlo Castellani
Stadio Castellani
Stadio Armando Picchi
Stadio Romeo Menti
Stadio Menti
Stadio Renzo Barbera
Stadio Barbera
Stadio Angelo Massimino
Stadio Massimino
Stadio San Nicola
Stadio Ezio Scida
Stadio Nicola Ceravolo
Stadio Ciro Vigorito
Stadio Partenio
Stadio Adriatico
Stadio Renato Curi
Stadio Libero Liberati
Stadio Mario Rigamonti
Stadio Rigamonti
Stadio Alberto Picco
Stadio Picco
Stadio Giuseppe Sinigaglia
Stadio Sinigaglia
Stadio Cino e Lillo Del Duca
Stadio Pino Zaccheria
Stadio Erasmo Iacovone
Stadio Oreste Granillo
Stadio Nereo Rocco
Stadio Paolo Mazza
Stadio Romeo Neri
Stadio Dino Manuzzi
Stadio Silvio Piola
Stadio Leonardo Garilli
Stadio Flaminio
Stadio Marassi
"""),
    "people": lines("""
Lorenzo Pellegrini
Luca Pellegrini
Federico Marchetti
Cristian Zanetti
Paolo Zanetti
Salvatore Esposito
Sebastiano Esposito
Andrea Conti
Giovanni Galli
Filippo Galli
Marco Silvestri
Stefano Fiore
Matteo Ricci
Samuele Ricci
Riccardo Ferri
Lorenzo Colombo
Federico Gatti
Leonardo Mancuso
Massimo Brambilla
Paolo Rossi
Marco Rossi
Giuseppe Rossi
Daniele De Rossi
Francesco Totti
Andrea Pirlo
Roberto Baggio
Paolo Maldini
Alessandro Del Piero
Gianluigi Buffon
Fabio Cannavaro
Antonio Conte
Bruno Conti
Daniele Conti
Roberto Mancini
Carlo Ancelotti
Marco Verratti
Giorgio Chiellini
Leonardo Bonucci
Federico Chiesa
Nicolo Barella
Gianluca Vialli
Alessandro Nesta
Christian Vieri
Filippo Inzaghi
Simone Inzaghi
Gennaro Gattuso
Claudio Ranieri
Luciano Spalletti
Stefano Pioli
Davide Nicola
Vincenzo Italiano
Marco Materazzi
Gianluca Zambrotta
Luca Toni
Ciro Immobile
Lorenzo Insigne
Andrea Belotti
Domenico Berardi
Sandro Tonali
Alessandro Bastoni
Gianluca Mancini
Giacomo Raspadori
Davide Frattesi
Manuel Locatelli
Matteo Politano
Riccardo Calafiori
Andrea Cambiaso
Leonardo Spinazzola
Alessandro Florenzi
Mattia De Sciglio
Antonio Candreva
Claudio Marchisio
Daniele Rugani
Alberto Gilardino
Alberto Aquilani
Massimo Ambrosini
Andrea Barzagli
Gianluigi Donnarumma
Riccardo Orsolini
Matteo Darmian
Federico Dimarco
Francesco Acerbi
Mario Balotelli
Giovanni Di Lorenzo
Nicolo Zaniolo
Moise Kean
Gianluca Scamacca
Mattia Zaccagni
Destiny Udogie
Guglielmo Vicario
Mateo Retegui
Luigi Riva
Dino Zoff
Gianni Rivera
Sandro Mazzola
Giacinto Facchetti
Franco Baresi
Arrigo Sacchi
Marcello Lippi
Fabio Capello
Giovanni Trapattoni
Cesare Prandelli
Valentino Rossi
"""),
    "words": ["Juventus", "Juve", "Inter", "Internazionale", "Milan", "Lazio", "Sampdoria", "Fiorentina", "Atalanta", "Udinese", "Hellas",
              "Chievo", "Reggina", "Spal", "Ternana", "Entella", "Feralpi", "Torres", "Sambenedettese", "Triestina", "Pistoiese", "Lucchese",
              "Carrarese", "Salernitana", "Cremonese", "Reggiana", "Sudtirol", "Real", "Olympique", "Borussia", "Atletico"],
}

# ---------------------------------------------------------------- Spain

ES_TOWNS = towns("""
Madrid|Comunidad de Madrid|3300
Barcelona|Cataluña|1620
Valencia|Comunidad Valenciana|800
Sevilla|Andalucía|685
Zaragoza|Aragón|675
Málaga|Andalucía|580
Murcia|Región de Murcia|460
Palma|Islas Baleares|420
Las Palmas|Islas Canarias|380
Bilbao|País Vasco|345
Alicante|Comunidad Valenciana|340
Córdoba|Andalucía|320
Valladolid|Castilla y León|298
Vigo|Galicia|295
Gijón|Asturias|270
L'Hospitalet|Cataluña|265
Vitoria-Gasteiz|País Vasco|255
A Coruña|Galicia|245
Elche|Comunidad Valenciana|235
Granada|Andalucía|230
Oviedo|Asturias|220
Badalona|Cataluña|220
Terrassa|Cataluña|220
Cartagena|Región de Murcia|215
Sabadell|Cataluña|215
Jerez|Andalucía|212
Móstoles|Comunidad de Madrid|210
Santa Cruz|Islas Canarias|208
Pamplona|Navarra|203
Almería|Andalucía|200
Alcalá|Comunidad de Madrid|195
Fuenlabrada|Comunidad de Madrid|192
Leganés|Comunidad de Madrid|190
San Sebastián|País Vasco|187
Getafe|Comunidad de Madrid|185
Burgos|Castilla y León|175
Albacete|Castilla-La Mancha|173
Santander|Cantabria|172
Castellón|Comunidad Valenciana|172
Alcorcón|Comunidad de Madrid|170
Logroño|La Rioja|150
Badajoz|Extremadura|150
Marbella|Andalucía|145
Salamanca|Castilla y León|143
Huelva|Andalucía|143
Lleida|Cataluña|140
Tarragona|Cataluña|135
León|Castilla y León|122
Algeciras|Andalucía|122
Cádiz|Andalucía|115
Jaén|Andalucía|112
Ourense|Galicia|105
Girona|Cataluña|102
Lugo|Galicia|98
Santiago|Galicia|98
Cáceres|Extremadura|96
Toledo|Castilla-La Mancha|85
Talavera|Castilla-La Mancha|83
Ferrol|Galicia|64
Ponferrada|Castilla y León|64
Mérida|Extremadura|60
Huesca|Aragón|53
Villarreal|Comunidad Valenciana|51
Soria|Castilla y León|40
Eibar|País Vasco|27
""")

ES_PACK = {
    "key": "spain",
    "name": "Spain: fictional top two divisions",
    "country": "Spain",
    "nation_code": "ESP",
    "start_date": "2026-07-01",
    "regions": regions(
        ["Galicia", "Asturias", "Cantabria", "País Vasco", "Navarra", "La Rioja", "Aragón", "Cataluña", "Castilla y León"],
        ["Comunidad de Madrid", "Castilla-La Mancha", "Extremadura", "Comunidad Valenciana", "Región de Murcia", "Andalucía", "Islas Baleares",
         "Islas Canarias"],
    ),
}

ES_STADIUM = "Estadio Nacional de la Meseta"

ES_COMPETITIONS = league_set(
    "esp",
    ("Liga Soberana", "Soberana"),
    ("Segunda Soberana", "Segunda Soberana"),
    ("Copa de la Corona", "Copa Corona"),
    ("Supercopa Soberana", "Supercopa"),
    (20, 22),
    ES_STADIUM,
)

ES_NAMES = names(
    ["spanish", "argentine", "brazilian", "portuguese", "french", "west_african", "north_african", "balkan", "nordic", "dutch"],
    nations(
        ("ESP", "Spain", 64, {"spanish": 93, "west_african": 3, "north_african": 2, "argentine": 2}),
        [
            ("ARG", "Argentina", 3.5, {"argentine": 100}),
            ("URU", "Uruguay", 1.5, {"argentine": 100}),
            ("COL", "Colombia", 1.2, {"argentine": 70, "brazilian": 30}),
            ("MEX", "Mexico", 0.8, {"argentine": 100}),
            ("BRA", "Brazil", 2.5, {"brazilian": 100}),
            ("POR", "Portugal", 2, {"portuguese": 100}),
            ("FRA", "France", 1.5, {"french": 75, "west_african": 15, "north_african": 10}),
            ("MAR", "Morocco", 1.5, {"north_african": 100}),
            ("SEN", "Senegal", 1, {"west_african": 100}),
            ("GHA", "Ghana", 0.8, {"west_african": 100}),
            ("CRO", "Croatia", 0.8, {"balkan": 100}),
            ("SRB", "Serbia", 0.6, {"balkan": 100}),
            ("NED", "Netherlands", 0.6, {"dutch": 100}),
            ("NOR", "Norway", 0.5, {"nordic": 100}),
        ],
    ),
)

ES_NAMING = naming(
    {"Unión": 7, "Sporting": 4, "Racing": 3, "Juventud": 3, "Ciudad": 3, "Gimnástica": 2, "Balompié": 3, "Deportiva": 2},
    ["Unión", "Sporting", "Racing", "Juventud", "Ciudad", "Gimnástica"],
    {"Red": "Los Rojos", "Blue": "Los Azules", "Sky Blue": "Los Celestes", "Navy": "Los Marinos", "White": "Los Blancos",
     "Yellow": "Los Amarillos", "Amber": "Los Ámbar", "Green": "Los Verdes", "Claret": "Los Granates", "Orange": "Los Naranjas",
     "Purple": "Los Morados", "Maroon": "Los Burdeos", "Royal Blue": "Los Reales", "Gold": "Los Dorados", "Teal": "Los Turquesa"},
    ["Los Halcones", "Los Toros", "Los Linces", "Los Lobos de Mar", "Los Molineros", "Los Mineros", "Los Pescadores", "Los Alfareros",
     "Los Carboneros", "Los Gaviotas", "Los Corsarios", "Los Ciervos", "Las Cigüeñas", "Los Viñateros", "Los Pastores", "Los Castores",
     "Los Grullas", "Los Remeros", "Los Herreros", "Los Olivareros"],
    {
        "first_words": ["Los Pinos", "La Alameda", "El Molino", "La Vega", "El Olivar", "La Fuente", "Las Acacias", "El Ejido", "La Ribera",
                        "Los Álamos", "El Puerto", "La Dehesa", "Las Eras", "El Prado", "La Huerta", "Los Llanos", "La Granja", "El Cerro",
                        "La Hoya", "Los Naranjos"],
        "types": {"Estadio {first}": 8, "Campo de {first}": 3, "Nuevo Estadio {first}": 1},
        "surname_share": 0.35,
        "national_stadium": ES_STADIUM,
    },
    ["{surname} Representaciones", "Agencia {surname}", "{word} Sports Group", "{word} Gestión Deportiva"],
    ["Brújula", "Horizonte", "Faro", "Atalaya", "Vértice", "Rumbo", "Cumbre", "Alba", "Estela", "Ancla"],
)

ES_BLOCK = {
    "clubs": lines("""
Real Madrid
FC Barcelona
Barcelona
Barça
Atlético de Madrid
Atletico Madrid
Atlético Madrid
Sevilla FC
Sevilla
Real Betis
Real Betis Balompié
Valencia CF
Valencia
Villarreal
Villarreal CF
Athletic Club
Athletic Bilbao
Real Sociedad
Celta de Vigo
Celta Vigo
RC Celta
Getafe
Getafe CF
Osasuna
CA Osasuna
RCD Mallorca
Mallorca
Real Mallorca
UD Las Palmas
Las Palmas
Deportivo Alavés
Alavés
Granada CF
Granada
Rayo Vallecano
Cádiz CF
Cádiz
Girona FC
Girona
UD Almería
Almería
RCD Espanyol
Espanyol
Elche CF
Elche
Levante UD
Levante
Real Valladolid
Valladolid
SD Eibar
Eibar
CD Leganés
Leganés
Club Deportivo Leganés
Real Oviedo
Oviedo
Sporting de Gijón
Sporting Gijón
Real Sporting de Gijón
Real Zaragoza
Zaragoza
Racing de Santander
Racing Santander
Real Racing Club de Santander
Racing de Ferrol
Racing Ferrol
Deportivo de La Coruña
Deportivo La Coruña
Deportivo
RC Deportivo
SD Huesca
Huesca
Albacete Balompié
Albacete
Burgos CF
Burgos
CD Tenerife
Tenerife
FC Cartagena
Cartagena
CD Mirandés
Mirandés
CD Castellón
Castellón
Córdoba CF
Córdoba
Málaga CF
Málaga
SD Ponferradina
Ponferradina
CD Lugo
Lugo
UD Ibiza
AD Alcorcón
Alcorcón
CF Fuenlabrada
Fuenlabrada
Real Murcia
Murcia
Hércules CF
Hércules
Recreativo de Huelva
Recreativo Huelva
Xerez CD
Xerez
Club Gimnàstic de Tarragona
Gimnàstic de Tarragona
Gimnástic Tarragona
Nàstic
UE Lleida
Lleida Esportiu
CE Sabadell
Sabadell
Terrassa FC
Terrassa
CF Badalona
UE Cornellà
CD Badajoz
Badajoz
CP Cacereño
Cacereño
Mérida AD
CP Mérida
Real Unión
Real Unión de Irún
Unión Deportiva Salamanca
UD Salamanca
Salamanca
Cultural Leonesa
Cultural y Deportiva Leonesa
CD Logroñés
UD Logroñés
SD Logroñés
CD Numancia
Numancia
CD Toledo
Toledo
CF Talavera de la Reina
Talavera
Algeciras CF
Algeciras
Marbella FC
UD Marbella
Real Jaén
Jaén
CD Ourense
UD Ourense
Ourense CF
SD Compostela
Compostela
Racing Club de Ferrol
Pontevedra CF
Real Avilés
Real Jaén CF
Gimnástica Segoviana
Gimnástica de Torrelavega
Gimnástica Torrelavega
Juventud Torremolinos
Ciudad de Murcia
Ciudad de Lucena
Atlético Baleares
CD Atlético Baleares
Real Burgos
Unión Adarve
Sporting Atlético
"""),
    "stadiums": lines("""
Santiago Bernabéu
Estadio Santiago Bernabéu
Camp Nou
Spotify Camp Nou
Estadi Olímpic Lluís Companys
Metropolitano
Wanda Metropolitano
Cívitas Metropolitano
Estadio Metropolitano
Vicente Calderón
Ramón Sánchez-Pizjuán
Estadio Ramón Sánchez-Pizjuán
Benito Villamarín
Estadio Benito Villamarín
Mestalla
Estadio de Mestalla
Estadio de la Cerámica
El Madrigal
San Mamés
Anoeta
Reale Arena
Balaídos
Abanca-Balaídos
Coliseum Alfonso Pérez
El Sadar
Son Moix
Estadio de Gran Canaria
Mendizorroza
Nuevo Los Cármenes
Los Cármenes
Estadio de Vallecas
Nuevo Mirandilla
Ramón de Carranza
Montilivi
Power Horse Stadium
Estadio de los Juegos Mediterráneos
RCDE Stadium
Martínez Valero
Ciutat de València
José Zorrilla
Ipurua
Butarque
Carlos Tartiere
El Molinón
La Romareda
El Sardinero
A Malata
Riazor
El Alcoraz
Carlos Belmonte
El Plantío
Heliodoro Rodríguez López
Cartagonova
Anduva
Nuevo Castalia
El Arcángel
La Rosaleda
El Toralín
Anxo Carro
Santo Domingo
Fernando Torres
Nueva Condomina
José Rico Pérez
Nuevo Colombino
Chapín
Nou Estadi Costa Daurada
Camp d'Esports
Nova Creu Alta
Nuevo Vivero
Helmántico
Reino de León
Las Gaunas
Los Pajaritos
El Salto del Caballo
Nuevo Mirador
Estadio Nacional
"""),
    "people": lines("""
Xavi Hernandez
Jesus Navas
Raul Gonzalez
Pedro Rodriguez
Rodrigo Moreno
Mario Gomez
Alejandro Gomez
Alberto Moreno
Alex Moreno
Hector Herrera
Javier Hernandez
Ruben Blanco
Pablo Hernandez
Carlos Soler
Pedro Leon
Ruben Castro
Jorge Molina
Borja Iglesias
Oscar Gil
Carlos Fernandez
Nacho Fernandez
Mario Suarez
Luis Suarez
Sergio Gonzalez
Victor Sanchez
Antonio Blanco
Fernando Navarro
Ruben Pena
Sergio Escudero
Rafael Benitez
Lucas Hernandez
Theo Hernandez
Sergio Ramos
Fernando Torres
David Villa
Iker Casillas
Andres Iniesta
Carles Puyol
Gerard Pique
Sergio Busquets
Xabi Alonso
David Silva
Juan Mata
Cesc Fabregas
Santi Cazorla
Alvaro Morata
Dani Carvajal
Jordi Alba
Marcos Alonso
Isco Alarcon
Koke Resurreccion
Pau Torres
Ferran Torres
Unai Simon
Unai Emery
Pedri Gonzalez
Gavi Paez
Lamine Yamal
Nico Williams
Inaki Williams
Mikel Oyarzabal
Mikel Merino
Dani Olmo
Rodri Hernandez
Fabian Ruiz
Aymeric Laporte
Marc Cucurella
Alvaro Odriozola
Diego Llorente
Fernando Llorente
Marcos Llorente
Raul Albiol
Pepe Reina
Victor Valdes
David de Gea
Fernando Hierro
Michel Salgado
Joaquin Sanchez
Juan Carlos Valeron
Vicente del Bosque
Luis Aragones
Julen Lopetegui
Pep Guardiola
Luis Enrique
Ernesto Valverde
Diego Simeone
Imanol Alguacil
Andoni Iraola
Jose Bordalas
Quique Setien
"""),
    "words": ["Real", "Atlético", "Atletico", "Athletic", "Betis", "Celta", "Osasuna", "Espanyol", "Alavés", "Alaves", "Rayo", "Hércules",
              "Hercules", "Recreativo", "Cultural", "Numancia", "Mirandés", "Mirandes", "Ponferradina", "Nàstic", "Nastic", "Barça", "Barca",
              "Olympique", "Borussia", "Juventus", "Inter"],
}

# ---------------------------------------------------------------- Germany

DE_TOWNS = towns("""
Berlin|Berlin|3750
Hamburg|Hamburg|1900
München|Bayern|1510
Köln|Nordrhein-Westfalen|1080
Frankfurt|Hessen|770
Stuttgart|Baden-Württemberg|630
Düsseldorf|Nordrhein-Westfalen|620
Leipzig|Sachsen|600
Dortmund|Nordrhein-Westfalen|590
Essen|Nordrhein-Westfalen|585
Bremen|Bremen|570
Dresden|Sachsen|560
Hannover|Niedersachsen|545
Nürnberg|Bayern|525
Duisburg|Nordrhein-Westfalen|500
Bochum|Nordrhein-Westfalen|365
Wuppertal|Nordrhein-Westfalen|355
Bielefeld|Nordrhein-Westfalen|335
Bonn|Nordrhein-Westfalen|330
Münster|Nordrhein-Westfalen|320
Mannheim|Baden-Württemberg|315
Karlsruhe|Baden-Württemberg|308
Augsburg|Bayern|300
Wiesbaden|Hessen|278
Gelsenkirchen|Nordrhein-Westfalen|263
Mönchengladbach|Nordrhein-Westfalen|260
Aachen|Nordrhein-Westfalen|250
Braunschweig|Niedersachsen|250
Kiel|Schleswig-Holstein|247
Chemnitz|Sachsen|245
Halle|Sachsen-Anhalt|240
Magdeburg|Sachsen-Anhalt|240
Freiburg|Baden-Württemberg|233
Krefeld|Nordrhein-Westfalen|228
Mainz|Rheinland-Pfalz|220
Lübeck|Schleswig-Holstein|217
Erfurt|Thüringen|214
Oberhausen|Nordrhein-Westfalen|210
Rostock|Mecklenburg-Vorpommern|210
Kassel|Hessen|202
Hagen|Nordrhein-Westfalen|189
Potsdam|Brandenburg|185
Saarbrücken|Saarland|180
Hamm|Nordrhein-Westfalen|180
Ludwigshafen|Rheinland-Pfalz|172
Oldenburg|Niedersachsen|170
Mülheim|Nordrhein-Westfalen|170
Osnabrück|Niedersachsen|165
Leverkusen|Nordrhein-Westfalen|163
Darmstadt|Hessen|160
Heidelberg|Baden-Württemberg|160
Regensburg|Bayern|153
Paderborn|Nordrhein-Westfalen|152
Ingolstadt|Bayern|138
Offenbach|Hessen|130
Fürth|Bayern|128
Würzburg|Bayern|127
Ulm|Baden-Württemberg|126
Heilbronn|Baden-Württemberg|126
Wolfsburg|Niedersachsen|125
Pforzheim|Baden-Württemberg|125
Göttingen|Niedersachsen|116
Reutlingen|Baden-Württemberg|116
Koblenz|Rheinland-Pfalz|113
Jena|Thüringen|110
Trier|Rheinland-Pfalz|110
Kaiserslautern|Rheinland-Pfalz|100
Cottbus|Brandenburg|99
Schwerin|Mecklenburg-Vorpommern|96
Zwickau|Sachsen|88
""")

DE_PACK = {
    "key": "germany",
    "name": "Germany: fictional top two divisions",
    "country": "Germany",
    "nation_code": "GER",
    "start_date": "2026-07-01",
    "regions": regions(
        ["Schleswig-Holstein", "Hamburg", "Bremen", "Niedersachsen", "Mecklenburg-Vorpommern", "Berlin", "Brandenburg", "Sachsen-Anhalt",
         "Nordrhein-Westfalen"],
        ["Hessen", "Thüringen", "Sachsen", "Rheinland-Pfalz", "Saarland", "Baden-Württemberg", "Bayern"],
    ),
}

DE_STADIUM = "Nationalstadion am Strom"

DE_COMPETITIONS = league_set(
    "ger",
    ("Spitzenliga", "Spitzenliga"),
    ("Spitzenliga Zwei", "Spitzenliga 2"),
    ("Adlerpokal", "Adlerpokal"),
    ("Adler-Supercup", "Supercup"),
    (18, 18),
    DE_STADIUM,
)

DE_NAMES = names(
    ["german", "turkish", "polish", "balkan", "west_african", "north_african", "dutch", "nordic", "french", "brazilian"],
    nations(
        ("GER", "Germany", 62, {"german": 82, "turkish": 8, "polish": 3, "west_african": 4, "balkan": 3}),
        [
            ("AUT", "Austria", 3, {"german": 90, "balkan": 10}),
            ("SUI", "Switzerland", 2, {"german": 70, "french": 15, "balkan": 15}),
            ("TUR", "Türkiye", 2, {"turkish": 100}),
            ("POL", "Poland", 2, {"polish": 100}),
            ("CRO", "Croatia", 1.2, {"balkan": 100}),
            ("BIH", "Bosnia and Herzegovina", 0.8, {"balkan": 100}),
            ("NED", "Netherlands", 1.5, {"dutch": 100}),
            ("DEN", "Denmark", 1.2, {"nordic": 100}),
            ("SWE", "Sweden", 0.8, {"nordic": 100}),
            ("NOR", "Norway", 0.8, {"nordic": 100}),
            ("FRA", "France", 1.5, {"french": 75, "west_african": 15, "north_african": 10}),
            ("GHA", "Ghana", 0.8, {"west_african": 100}),
            ("CMR", "Cameroon", 0.6, {"west_african": 100}),
            ("BRA", "Brazil", 1, {"brazilian": 100}),
        ],
    ),
)

DE_NAMING = naming(
    {"Eintracht": 5, "Fortuna": 4, "Viktoria": 4, "Union": 4, "Germania": 3, "Concordia": 3, "Sportfreunde": 2, "Blau-Weiß": 2,
     "Rot-Weiß": 2, "Grün-Weiß": 2, "Olympia": 2, "Teutonia": 2, "Phönix": 2},
    ["Eintracht", "Fortuna", "Viktoria", "Union", "Germania", "Concordia", "Sportfreunde", "Blau-Weiß", "Rot-Weiß", "Grün-Weiß", "Olympia",
     "Teutonia", "Phönix"],
    {"Red": "Die Roten", "Blue": "Die Blauen", "Sky Blue": "Die Himmelblauen", "Navy": "Die Marineblauen", "White": "Die Weißen",
     "Yellow": "Die Gelben", "Amber": "Die Bernsteinfarbenen", "Green": "Die Grünen", "Claret": "Die Weinroten", "Orange": "Die Orangenen",
     "Purple": "Die Lilanen", "Maroon": "Die Kastanienroten", "Royal Blue": "Die Königsblauen", "Gold": "Die Goldenen", "Teal": "Die Petrolfarbenen"},
    ["Die Falken", "Die Hirsche", "Die Biber", "Die Kraniche", "Die Störche", "Die Knappen", "Die Kumpel", "Die Fischer", "Die Müller",
     "Die Schmiede", "Die Flößer", "Die Winzer", "Die Uhus", "Die Luchse", "Die Dachse", "Die Möwen", "Die Hornissen", "Die Elche",
     "Die Kiebitze", "Die Lotsen"],
    {
        "first_words": ["Lindenhof", "Mühlbach", "Eichenhain", "Birkenweg", "Kiefernwald", "Seeufer", "Brückenkopf", "Hafenkai", "Wiesengrund",
                        "Bergkamp", "Talaue", "Ulmenallee", "Ahornpark", "Schlossgarten", "Uferweg", "Rosenhang", "Kastanienhof", "Fliederweg",
                        "Erlenbruch", "Weidenau"],
        "types": {"Stadion am {first}": 6, "Sportpark {first}": 3, "{first}-Arena": 2},
        "surname_share": 0.25,
        "national_stadium": DE_STADIUM,
    },
    ["{surname} Sportmanagement", "{surname} & Partner", "{word} Spielerberatung", "{word} Sports Consulting"],
    ["Kompass", "Leuchtturm", "Horizont", "Meilenstein", "Fundament", "Brücke", "Anker", "Gipfel", "Polarstern", "Weitblick"],
)

DE_BLOCK = {
    "clubs": lines("""
FC Bayern München
Bayern München
Bayern Munich
Borussia Dortmund
Dortmund
RB Leipzig
RasenBallsport Leipzig
Bayer Leverkusen
Bayer 04 Leverkusen
Leverkusen
Eintracht Frankfurt
VfB Stuttgart
Stuttgart
VfL Wolfsburg
Wolfsburg
Borussia Mönchengladbach
Mönchengladbach
SC Freiburg
Sport-Club Freiburg
Freiburg
TSG Hoffenheim
1. FC Union Berlin
Union Berlin
SV Werder Bremen
Werder Bremen
Bremen
1. FSV Mainz 05
Mainz
Mainz 05
FC Augsburg
Augsburg
1. FC Köln
Köln
Fortuna Köln
SC Fortuna Köln
Viktoria Köln
FC Viktoria Köln
VfL Bochum
Bochum
1. FC Heidenheim
Heidenheim
SV Darmstadt 98
Darmstadt
Hamburger SV
Hamburg
FC St. Pauli
St. Pauli
Hertha BSC
Hertha Berlin
Berlin
Holstein Kiel
Kiel
Hannover 96
Hannover
Fortuna Düsseldorf
Düsseldorf
1. FC Nürnberg
Nürnberg
1. FC Kaiserslautern
Kaiserslautern
Karlsruher SC
Karlsruhe
SC Paderborn 07
Paderborn
SpVgg Greuther Fürth
Greuther Fürth
Fürth
1. FC Magdeburg
Magdeburg
Eintracht Braunschweig
Braunschweig
Hansa Rostock
FC Hansa Rostock
Rostock
SV Elversberg
Elversberg
SSV Ulm 1846
Ulm
Preußen Münster
SC Preußen Münster
Münster
Schalke 04
FC Schalke 04
Gelsenkirchen
Arminia Bielefeld
Bielefeld
Dynamo Dresden
Dresden
Erzgebirge Aue
Wehen Wiesbaden
SV Wehen Wiesbaden
Wiesbaden
FC Ingolstadt 04
Ingolstadt
Jahn Regensburg
SSV Jahn Regensburg
Regensburg
VfL Osnabrück
Osnabrück
MSV Duisburg
Duisburg
Rot-Weiss Essen
Rot-Weiß Essen
Essen
Rot-Weiß Erfurt
FC Rot-Weiß Erfurt
Erfurt
Rot-Weiß Oberhausen
Oberhausen
Rot-Weiß Ahlen
Rot-Weiß Koblenz
TuS Koblenz
Koblenz
Alemannia Aachen
Aachen
1. FC Saarbrücken
Saarbrücken
Waldhof Mannheim
SV Waldhof Mannheim
Mannheim
Stuttgarter Kickers
Kickers Offenbach
Offenbach
Energie Cottbus
FC Energie Cottbus
Cottbus
Hallescher FC
Halle
Chemnitzer FC
Chemnitz
FSV Zwickau
Zwickau
Carl Zeiss Jena
FC Carl Zeiss Jena
Jena
1. FC Lokomotive Leipzig
Lokomotive Leipzig
Chemie Leipzig
BSG Chemie Leipzig
Wuppertaler SV
Wuppertal
KFC Uerdingen
Uerdingen
Krefeld
SV Sandhausen
Sandhausen
Würzburger Kickers
Würzburg
1. FC Schweinfurt
Schweinfurt
SpVgg Unterhaching
Unterhaching
TSV 1860 München
1860 München
München
SSV Reutlingen
Reutlingen
VfR Aalen
SG Sonnenhof Großaspach
Eintracht Trier
SV Eintracht Trier
Trier
Eintracht Norderstedt
Eintracht Hildesheim
Fortuna Sittard
Viktoria Berlin
FC Viktoria 1889 Berlin
Viktoria Aschaffenburg
Union Solingen
Germania Halberstadt
BFC Germania
BFC Dynamo
Tennis Borussia Berlin
Concordia Hamburg
SC Concordia Hamburg
Sportfreunde Lotte
Sportfreunde Siegen
Sportfreunde Baumberg
Blau-Weiß Berlin
Blau-Weiß 90 Berlin
Blau-Weiß Lohne
Blau-Weiß Linz
Grün-Weiß Ahlen
Olympia Bocholt
Teutonia Ottensen
Teutonia Watzenborn
Phönix Lübeck
Phönix Ludwigshafen
Rot-Weiss Frankfurt
Rot-Weiß Frankfurt
Germania Berlin
RasenBallsport
VfB Lübeck
Lübeck
Rasensport Osnabrück
Rasensport Magdeburg
Kickers Emden
SV Meppen
Meppen
VfB Oldenburg
Oldenburg
Goslarer SC
FC Gütersloh
SC Verl
Verl
Hessen Kassel
KSV Hessen Kassel
Kassel
SV Babelsberg 03
Babelsberg
Potsdam
FC Homburg
Homburg
Bonner SC
Bonn
1. FC Pforzheim
Pforzheim
Heilbronn
VfR Heilbronn
1. FC Phönix Lübeck
Phönix Ludwigshafen
Rot-Weiss Frankfurt
Rot-Weiß Frankfurt
Germania Berlin
RasenBallsport
"""),
    "stadiums": lines("""
Allianz Arena
Signal Iduna Park
Westfalenstadion
Red Bull Arena
BayArena
Deutsche Bank Park
Waldstadion
MHPArena
Mercedes-Benz Arena
Neckarstadion
Volkswagen Arena
Borussia-Park
Europa-Park Stadion
Dreisamstadion
PreZero Arena
Stadion An der Alten Försterei
Alte Försterei
Weserstadion
Mewa Arena
WWK Arena
RheinEnergieStadion
Müngersdorfer Stadion
Vonovia Ruhrstadion
Ruhrstadion
Voith-Arena
Merck-Stadion am Böllenfalltor
Böllenfalltor
Volksparkstadion
Millerntor-Stadion
Millerntor
Olympiastadion
Olympiastadion Berlin
Holstein-Stadion
Heinz von Heiden Arena
Niedersachsenstadion
Merkur Spiel-Arena
Rheinstadion
Max-Morlock-Stadion
Frankenstadion
Fritz-Walter-Stadion
Betzenberg
BBBank Wildpark
Wildparkstadion
Home Deluxe Arena
Sportpark Ronhof
Ronhof
MDCC-Arena
Avnet Arena
Eintracht-Stadion
Ostseestadion
Ursapharm-Arena an der Kaiserlinde
Donaustadion
Preußenstadion
Veltins-Arena
Arena AufSchalke
Parkstadion
Schüco Arena
Bielefelder Alm
Alm
Rudolf-Harbig-Stadion
Erzgebirgsstadion
BRITA-Arena
Audi Sportpark
Jahnstadion
Bremer Brücke
Schauinsland-Reisen-Arena
MSV-Arena
Wedaustadion
Stadion an der Hafenstraße
Georg-Melches-Stadion
Steigerwaldstadion
Niederrheinstadion
Tivoli
Ludwigspark
Carl-Benz-Stadion
Gazi-Stadion auf der Waldau
Bieberer Berg
Stadion der Freundschaft
Stadion an der Gellertstraße
Ernst-Abbe-Sportfeld
Bruno-Plache-Stadion
Alfred-Kunze-Sportpark
Stadion am Zoo
Grotenburg-Stadion
Dietmar-Hopp-Stadion
Flyeralarm Arena
Grünwalder Stadion
Kreuzeiche
Moselstadion
Auestadion
Karl-Liebknecht-Stadion
Sportpark Unterhaching
"""),
    "people": lines("""
Thomas Müller
Gerd Müller
Julian Brandt
Jens Lehmann
Robin Koch
Timo Horn
Marius Wolf
Kevin Vogt
Marco Richter
Andreas Beck
Christian Fuchs
Dominik Kaiser
Nico Schulz
Jens Keller
Michael Lang
Tim Walter
Thomas Kessler
Moritz Bauer
Kaan Kurt
Burak Yilmaz
Baris Yilmaz
Manuel Neuer
Toni Kroos
Marco Reus
Mario Götze
Kai Havertz
Leon Goretzka
Joshua Kimmich
Timo Werner
Leroy Sané
Serge Gnabry
Niklas Süle
Antonio Rüdiger
Matthias Ginter
Lukas Podolski
Bastian Schweinsteiger
Philipp Lahm
Michael Ballack
Oliver Kahn
Miroslav Klose
Per Mertesacker
Sami Khedira
Mesut Özil
Ilkay Gündogan
Jürgen Klopp
Thomas Tuchel
Julian Nagelsmann
Hansi Flick
Joachim Löw
Florian Wirtz
Jamal Musiala
Mats Hummels
Jonas Hofmann
Kevin Trapp
Bernd Leno
Marc-André ter Stegen
Lothar Matthäus
Rudi Völler
Jürgen Klinsmann
Franz Beckenbauer
Karl-Heinz Rummenigge
Uli Hoeneß
Sepp Maier
Christian Streich
Marco Rose
Max Kruse
Robin Gosens
David Raum
Jonathan Tah
Benjamin Henrichs
Maximilian Arnold
Christoph Kramer
Kevin Volland
Lars Bender
Sven Bender
Emre Can
Hakan Calhanoglu
Arda Turan
"""),
    "words": ["Bayern", "Borussia", "Hertha", "Werder", "Schalke", "Hoffenheim", "Arminia", "Alemannia", "Hansa", "Dynamo", "Energie",
              "Kickers", "Preußen", "Preussen", "Waldhof", "Jahn", "Holstein", "Greuther", "Lokomotive", "Chemie", "Carl Zeiss", "Erzgebirge",
              "Wehen", "St. Pauli", "Pauli", "Real", "Olympique", "Juventus", "Inter", "Atletico"],
}

# ---------------------------------------------------------------- France

FR_TOWNS = towns("""
Paris|Île-de-France|2100
Marseille|Provence-Alpes-Côte d'Azur|870
Lyon|Auvergne-Rhône-Alpes|520
Toulouse|Occitanie|500
Nice|Provence-Alpes-Côte d'Azur|345
Nantes|Pays de la Loire|320
Montpellier|Occitanie|300
Strasbourg|Grand Est|290
Bordeaux|Nouvelle-Aquitaine|260
Lille|Hauts-de-France|236
Rennes|Bretagne|222
Reims|Grand Est|180
Toulon|Provence-Alpes-Côte d'Azur|180
Saint-Étienne|Auvergne-Rhône-Alpes|173
Le Havre|Normandie|166
Grenoble|Auvergne-Rhône-Alpes|158
Dijon|Bourgogne-Franche-Comté|158
Angers|Pays de la Loire|157
Villeurbanne|Auvergne-Rhône-Alpes|152
Nîmes|Occitanie|150
Clermont-Ferrand|Auvergne-Rhône-Alpes|147
Le Mans|Pays de la Loire|145
Aix-en-Provence|Provence-Alpes-Côte d'Azur|145
Brest|Bretagne|140
Tours|Centre-Val de Loire|137
Amiens|Hauts-de-France|134
Limoges|Nouvelle-Aquitaine|130
Annecy|Auvergne-Rhône-Alpes|130
Perpignan|Occitanie|120
Boulogne-Billancourt|Île-de-France|120
Metz|Grand Est|118
Besançon|Bourgogne-Franche-Comté|117
Orléans|Centre-Val de Loire|116
Saint-Denis|Île-de-France|113
Rouen|Normandie|112
Argenteuil|Île-de-France|110
Montreuil|Île-de-France|110
Mulhouse|Grand Est|108
Caen|Normandie|106
Nancy|Grand Est|104
Roubaix|Hauts-de-France|98
Tourcoing|Hauts-de-France|98
Nanterre|Île-de-France|96
Avignon|Provence-Alpes-Côte d'Azur|92
Créteil|Île-de-France|92
Poitiers|Nouvelle-Aquitaine|89
Dunkerque|Hauts-de-France|87
La Rochelle|Nouvelle-Aquitaine|78
Béziers|Occitanie|78
Pau|Nouvelle-Aquitaine|76
Ajaccio|Corse|72
Colmar|Grand Est|68
Calais|Hauts-de-France|67
Bourges|Centre-Val de Loire|64
Valence|Auvergne-Rhône-Alpes|64
Quimper|Bretagne|63
Troyes|Grand Est|61
Chambéry|Auvergne-Rhône-Alpes|60
Niort|Nouvelle-Aquitaine|59
Lorient|Bretagne|57
Laval|Pays de la Loire|50
Bastia|Corse|48
Châteauroux|Centre-Val de Loire|43
Valenciennes|Hauts-de-France|43
Auxerre|Bourgogne-Franche-Comté|35
Lens|Hauts-de-France|32
""")

FR_PACK = {
    "key": "france",
    "name": "France: fictional top two divisions",
    "country": "France",
    "nation_code": "FRA",
    "start_date": "2026-07-01",
    "regions": regions(
        ["Hauts-de-France", "Normandie", "Bretagne", "Île-de-France", "Grand Est", "Pays de la Loire", "Centre-Val de Loire",
         "Bourgogne-Franche-Comté"],
        ["Nouvelle-Aquitaine", "Occitanie", "Auvergne-Rhône-Alpes", "Provence-Alpes-Côte d'Azur", "Corse"],
    ),
}

FR_STADIUM = "Grand Stade de l'Hexagone"

FR_COMPETITIONS = league_set(
    "fra",
    ("Ligue Hexagonale", "Hexagonale"),
    ("Ligue Hexagonale Deux", "Hexagonale 2"),
    ("Coupe de la République", "Coupe République"),
    ("Trophée de l'Hexagone", "Trophée"),
    (18, 18),
    FR_STADIUM,
)

FR_NAMES = names(
    ["french", "west_african", "north_african", "caribbean_french", "portuguese", "spanish", "brazilian", "balkan", "dutch", "nordic"],
    nations(
        ("FRA", "France", 60, {"french": 64, "west_african": 15, "north_african": 12, "caribbean_french": 6, "portuguese": 3}),
        [
            ("SEN", "Senegal", 2.5, {"west_african": 100}),
            ("MLI", "Mali", 1.5, {"west_african": 100}),
            ("CIV", "Côte d'Ivoire", 2, {"west_african": 100}),
            ("CMR", "Cameroon", 1.5, {"west_african": 100}),
            ("ALG", "Algeria", 2, {"north_african": 100}),
            ("MAR", "Morocco", 2, {"north_african": 100}),
            ("TUN", "Tunisia", 1, {"north_african": 100}),
            ("BEL", "Belgium", 1.5, {"french": 50, "dutch": 40, "west_african": 10}),
            ("SUI", "Switzerland", 0.8, {"french": 60, "balkan": 40}),
            ("POR", "Portugal", 1.5, {"portuguese": 100}),
            ("ESP", "Spain", 0.8, {"spanish": 100}),
            ("BRA", "Brazil", 1.2, {"brazilian": 100}),
            ("CRO", "Croatia", 0.6, {"balkan": 100}),
            ("DEN", "Denmark", 0.5, {"nordic": 100}),
        ],
    ),
)

FR_NAMING = naming(
    {"Union": 6, "Étoile": 5, "Avenir": 4, "Entente": 4, "Sporting": 3, "Stade": 3, "Jeunesse": 3, "Espoir": 2, "Athlétique": 2},
    ["Union", "Étoile", "Avenir", "Entente", "Sporting", "Stade", "Jeunesse", "Espoir"],
    {"Red": "Les Rouges", "Blue": "Les Bleus", "Sky Blue": "Les Ciels", "Navy": "Les Marines", "White": "Les Blancs", "Yellow": "Les Jaunes",
     "Amber": "Les Ambrés", "Green": "Les Verts", "Claret": "Les Bordeaux", "Orange": "Les Orange", "Purple": "Les Violets",
     "Maroon": "Les Grenats", "Royal Blue": "Les Royaux", "Gold": "Les Dorés", "Teal": "Les Sarcelles"},
    ["Les Faucons", "Les Cerfs", "Les Castors", "Les Hiboux", "Les Mouettes", "Les Meuniers", "Les Tisserands", "Les Vignerons",
     "Les Pêcheurs", "Les Bateliers", "Les Forgerons", "Les Lynx", "Les Hérons", "Les Abeilles", "Les Cigognes", "Les Bergers",
     "Les Potiers", "Les Corsaires", "Les Renards", "Les Martinets"],
    {
        "first_words": ["des Tilleuls", "de la Source", "du Moulin", "des Peupliers", "du Lac", "des Remparts", "du Port", "de la Prairie",
                        "des Platanes", "du Château", "de la Gare", "des Vignes", "du Pont", "des Marronniers", "de l'Étang", "des Chênes",
                        "du Canal", "des Roses", "de la Colline", "des Saules"],
        "types": {"Stade {first}": 8, "Parc {first}": 2, "Arena {first}": 1},
        "surname_share": 0.35,
        "national_stadium": FR_STADIUM,
    },
    ["{surname} Sport Conseil", "Agence {surname}", "{word} Management Sportif", "{word} Talents"],
    ["Boussole", "Horizon", "Phare", "Cap", "Étoile Polaire", "Jalon", "Pilier", "Sommet", "Aube", "Ancre"],
)

FR_BLOCK = {
    "clubs": lines("""
Paris Saint-Germain
PSG
Paris FC
Olympique de Marseille
Marseille
Olympique Lyonnais
Lyon
AS Monaco
Monaco
LOSC Lille
Lille
Lille OSC
OGC Nice
Nice
RC Lens
Racing Club de Lens
Lens
Stade Rennais
Rennes
Stade de Reims
Reims
Stade Brestois
Stade Brestois 29
Brest
FC Nantes
Nantes
Toulouse FC
Toulouse
Montpellier HSC
Montpellier
RC Strasbourg
Racing Club de Strasbourg
Racing Strasbourg
Strasbourg
Girondins de Bordeaux
FC Girondins de Bordeaux
Bordeaux
Union Bordeaux Bègles
Union Bordeaux
AJ Auxerre
Auxerre
Angers SCO
Angers
Le Havre AC
Le Havre
AS Saint-Étienne
Saint-Étienne
FC Lorient
Lorient
FC Metz
Metz
Clermont Foot
Clermont
Clermont-Ferrand
Stade Malherbe Caen
SM Caen
Caen
ESTAC Troyes
Troyes
Troyes AC
Espérance Sportive Troyes Aube Champagne
AC Ajaccio
Ajaccio
Gazélec Ajaccio
SC Bastia
Sporting Club de Bastia
Sporting Bastia
Bastia
EA Guingamp
En Avant Guingamp
Guingamp
Grenoble Foot 38
Grenoble
Amiens SC
Amiens
Dijon FCO
Dijon
Valenciennes FC
Valenciennes
Chamois Niortais
Niort
Stade Lavallois
Laval
Pau FC
Pau
Rodez AF
Rodez
Quevilly-Rouen
US Quevilly-Rouen Métropole
FC Rouen
Rouen
Red Star
Red Star FC
Annecy
FC Annecy
Nîmes Olympique
Nîmes
Sochaux
FC Sochaux-Montbéliard
AS Nancy-Lorraine
Nancy
Le Mans FC
Le Mans
US Orléans
Orléans
Tours FC
Tours
Châteauroux
LB Châteauroux
Dunkerque
USL Dunkerque
US Boulogne
Boulogne
Concarneau
US Concarneau
Martigues
FC Martigues
Villefranche
Sedan
CS Sedan Ardennes
Béziers
AS Béziers
US Créteil
US Créteil-Lusitanos
Créteil
Évian Thonon Gaillard
Thonon Évian
Arles-Avignon
AC Arles-Avignon
Istres
FC Istres
Gueugnon
FC Gueugnon
Mulhouse
FC Mulhouse
Toulon
Sporting Toulon
SC Toulon
Sporting Club Toulon
Racing Besançon
Besançon
Limoges FC
Limoges
Stade Poitevin
Poitiers
La Roche VF
Calais RUFC
Calais
Cannes
AS Cannes
Stade Bordelais
Stade Français
Stade Toulousain
Stade Lausanne
Union Saint-Jean
Union Saint-Gilloise
Royale Union Saint-Gilloise
Étoile Carouge
Étoile Fréjus Saint-Raphaël
Étoile Sportive du Sahel
Entente Sannois Saint-Gratien
Entente SSG
Jeunesse Esch
Avenir Beggen
Stade Briochin
Stade Plabennécois
Stade Montois
Stade Aurillacois
Espoir Saint-Luc
Racing Club de France
Racing Paris
Olympique Lillois
Olympique Alès
Olympique de Valence
"""),
    "stadiums": lines("""
Parc des Princes
Stade de France
Stade Vélodrome
Orange Vélodrome
Groupama Stadium
Parc Olympique Lyonnais
Stade de Gerland
Gerland
Stade Louis-II
Stade Louis II
Stade Pierre-Mauroy
Allianz Riviera
Stade Bollaert-Delelis
Bollaert
Roazhon Park
Stade de la Route de Lorient
Stade Auguste-Delaune
Stade Francis-Le Blé
Stade de la Beaujoire
La Beaujoire
Stadium de Toulouse
Stadium Municipal
Stade de la Mosson
La Mosson
Stade de la Meinau
La Meinau
Matmut Atlantique
Stade Chaban-Delmas
Parc Lescure
Stade de l'Abbé-Deschamps
Stade Raymond-Kopa
Stade Océane
Stade Geoffroy-Guichard
Geoffroy-Guichard
Stade du Moustoir
Stade Saint-Symphorien
Saint-Symphorien
Stade Gabriel-Montpied
Stade Michel-d'Ornano
Stade de l'Aube
Stade François-Coty
Stade Armand-Cesari
Furiani
Stade du Roudourou
Stade des Alpes
Stade de la Licorne
Stade Gaston-Gérard
Stade du Hainaut
Stade René-Gaillard
Stade Francis-Le Basser
Nouste Camp
Stade Paul-Lignon
Stade Robert-Diochon
Stade Bauer
Parc des Sports d'Annecy
Stade des Costières
Stade Bonal
Stade Marcel-Picot
MMArena
Stade de la Source
Stade de la Vallée du Cher
Stade Gaston-Petit
Stade Marcel-Tribut
Stade de la Libération
Stade Dominique-Duvauchelle
Stade Vélodrome de Marseille
Stade de la Pépinière
"""),
    "people": lines("""
Thomas Muller
Lucas Hernandez
Theo Hernandez
Benjamin Andre
Thomas Meunier
Jeremy Morel
Paul Joly
Lucas Chevalier
Antoine Griezmann
Hugo Lloris
Kylian Mbappe
Olivier Giroud
Paul Pogba
Raphael Varane
Thomas Lemar
Kevin Gameiro
Florian Thauvin
Dimitri Payet
Lucas Digne
Benjamin Pavard
Clement Lenglet
Nabil Fekir
Adrien Rabiot
Mathieu Valbuena
Nicolas Anelka
Thierry Henry
Laurent Blanc
Didier Deschamps
Zinedine Zidane
Robert Pires
Youri Djorkaeff
Fabien Barthez
Lilian Thuram
Marcel Desailly
Patrick Vieira
Claude Makelele
Franck Ribery
Samir Nasri
Michel Platini
Eric Cantona
Jean-Pierre Papin
Just Fontaine
Raymond Kopa
Aime Jacquet
Arsene Wenger
Christophe Galtier
Rudi Garcia
Claude Puel
Laurent Koscielny
Alexandre Lacazette
Corentin Tolisso
Jordan Veretout
Ousmane Dembele
Kingsley Coman
Aurelien Tchouameni
Eduardo Camavinga
Jules Kounde
Mike Maignan
William Saliba
Dayot Upamecano
Ibrahima Konate
Randal Kolo Muani
Marcus Thuram
Bradley Barcola
Antoine Dupont
Thomas Ramos
Karim Benzema
Yacine Brahimi
Karim Ziani
Riyad Mahrez
Moussa Konate
Ibrahima Traore
Abdoulaye Diallo
Pape Gueye
Lamine Kone
Seydou Keita
Souleymane Camara
Adama Traore
Mamadou Sarr
Pape Sarr
Lamine Camara
Abdoulaye Toure
Seydou Doumbia
Christian Kouame
Souleymane Coulibaly
Mamadou Coulibaly
Ibrahima Diallo
Ibrahima Kone
Salif Keita
Moussa Ndiaye
Pape Ndiaye
Lamine Gueye
Mamadou Niang
Facundo Medina
"""),
    "words": ["Olympique", "Girondins", "Saint-Germain", "Chamois", "Malherbe", "Lavallois", "Rennais", "Brestois", "Lyonnais", "Red Star",
              "Gazélec", "Gazelec", "Quevilly", "Sochaux", "Real", "Borussia", "Juventus", "Inter", "Atletico"],
}

# People blocked in every pack: famous players whose combination a shared
# culture could produce wherever it is used.
SHARED_PEOPLE = lines("""
Thiago Silva
Danilo Pereira
Lucas Moura
Everton Ribeiro
Wellington Silva
Rafael Silva
Lucas Silva
Bruno Alves
Douglas Santos
Matheus Pereira
Marcos Rocha
Gabriel Barbosa
Lucas Lima
Vinicius Souza
Danilo Barbosa
Pedro Rocha
Anderson Silva
Cristian Romero
Nicolas Dominguez
Joaquin Correa
Ezequiel Ponce
Franco Vazquez
Santiago Gimenez
Nahuel Molina
Lautaro Acosta
Maximiliano Romero
Matias Rojas
Cristian Medina
Ivan Juric
Nemanja Matic
Stefan Savic
Dario Simic
Luka Ilic
Ivan Ilic
Petar Stojanovic
Lazar Markovic
Luka Modric
Ivan Rakitic
Ivan Perisic
Dusan Vlahovic
Aleksandar Mitrovic
""")


def main():
    packs = [
        ("italy", IT_PACK, IT_TOWNS, IT_COMPETITIONS, IT_NAMES, IT_NAMING, IT_BLOCK),
        ("spain", ES_PACK, ES_TOWNS, ES_COMPETITIONS, ES_NAMES, ES_NAMING, ES_BLOCK),
        ("germany", DE_PACK, DE_TOWNS, DE_COMPETITIONS, DE_NAMES, DE_NAMING, DE_BLOCK),
        ("france", FR_PACK, FR_TOWNS, FR_COMPETITIONS, FR_NAMES, FR_NAMING, FR_BLOCK),
    ]
    for key, pack, town_list, comps, nm, naming_def, block in packs:
        check_regions(pack, town_list)
        block = dict(block)
        block["people"] = sorted(set(block["people"]) | set(SHARED_PEOPLE))
        block["clubs"] = sorted(set(block["clubs"]))
        block["stadiums"] = sorted(set(block["stadiums"]))
        write(key, {
            "pack.json": pack,
            "towns.json": town_list,
            "competitions.json": comps,
            "names.json": nm,
            "naming.json": naming_def,
            "blocklist.json": block,
        })
        print(key, len(town_list), "towns,", len(block["clubs"]), "blocked clubs")
    # Nation facts and coefficients live in build_europe.py for every pack.
    from build_europe import update_existing
    update_existing()


if __name__ == "__main__":
    main()
