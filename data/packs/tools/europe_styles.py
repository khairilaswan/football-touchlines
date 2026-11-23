"""Naming styles and foreign nationalities shared by the wider Europe packs
(build_europe.py). One style per language: club name parts, nicknames,
stadium words and agency names. Every name here is generic: real clubs and
grounds are not reproduced on purpose.
"""

# Nationalities a pack's foreign players can hold: code -> (name, heritage).
FOREIGN = {
    "ENG": ("England", {"english": 80, "west_african": 20}),
    "SCO": ("Scotland", {"scottish": 100}),
    "IRL": ("Republic of Ireland", {"english": 100}),
    "FRA": ("France", {"french": 75, "west_african": 15, "north_african": 10}),
    "ESP": ("Spain", {"spanish": 100}),
    "POR": ("Portugal", {"portuguese": 100}),
    "ITA": ("Italy", {"italian": 100}),
    "GER": ("Germany", {"german": 90, "turkish": 10}),
    "AUT": ("Austria", {"german": 90, "balkan": 10}),
    "SUI": ("Switzerland", {"german": 65, "french": 25, "balkan": 10}),
    "NED": ("Netherlands", {"dutch": 85, "west_african": 15}),
    "BEL": ("Belgium", {"dutch": 50, "french": 40, "west_african": 10}),
    "DEN": ("Denmark", {"danish": 100}),
    "SWE": ("Sweden", {"swedish": 90, "balkan": 10}),
    "NOR": ("Norway", {"norwegian": 100}),
    "POL": ("Poland", {"polish": 100}),
    "CZE": ("Czechia", {"czech": 100}),
    "SVK": ("Slovakia", {"slovak": 100}),
    "HUN": ("Hungary", {"hungarian": 100}),
    "ROU": ("Romania", {"romanian": 100}),
    "UKR": ("Ukraine", {"ukrainian": 100}),
    "CRO": ("Croatia", {"croatian": 100}),
    "SRB": ("Serbia", {"serbian": 100}),
    "BIH": ("Bosnia and Herzegovina", {"balkan": 100}),
    "MNE": ("Montenegro", {"serbian": 60, "balkan": 40}),
    "GRE": ("Greece", {"greek": 100}),
    "CYP": ("Cyprus", {"greek": 100}),
    "TUR": ("Türkiye", {"turkish": 100}),
    "BRA": ("Brazil", {"brazilian": 100}),
    "ARG": ("Argentina", {"argentine": 100}),
    "URU": ("Uruguay", {"argentine": 100}),
    "COL": ("Colombia", {"spanish": 60, "brazilian": 40}),
    "SEN": ("Senegal", {"west_african": 100}),
    "CIV": ("Côte d'Ivoire", {"west_african": 100}),
    "NGA": ("Nigeria", {"west_african": 100}),
    "GHA": ("Ghana", {"west_african": 100}),
    "CMR": ("Cameroon", {"west_african": 100}),
    "MLI": ("Mali", {"west_african": 100}),
    "CPV": ("Cape Verde", {"west_african": 70, "portuguese": 30}),
    "ANG": ("Angola", {"west_african": 80, "portuguese": 20}),
    "MAR": ("Morocco", {"north_african": 100}),
    "ALG": ("Algeria", {"north_african": 100}),
    "TUN": ("Tunisia", {"north_african": 100}),
}


def agency(patterns, words):
    return {"agency_patterns": patterns, "agency_words": words}


STYLES = {}

STYLES["dutch"] = {
    "suffixes": {"FC": 6, "SC": 3, "VV": 3, "Sportclub": 2, "Victoria": 2, "Concordia": 2, "Hercules": 2, "Quick": 2, "Boys": 2},
    "prefixes": ["FC", "SC", "VV", "Sportclub", "Victoria", "Concordia", "Hercules", "Quick"],
    "colours": {"Red": "De Roden", "Blue": "De Blauwen", "Sky Blue": "De Hemelsblauwen", "White": "De Witten", "Black": "De Zwarten",
                "Yellow": "De Gelen", "Green": "De Groenen", "Orange": "De Oranjes", "Purple": "De Paarsen", "Claret": "De Wijnroden"},
    "fallbacks": ["De Adelaars", "De Kanaries", "De Vissers", "De Molenaars", "De Reigers", "De Ooievaars", "De Valken", "De Kraaien",
                  "De Bevers", "De Polderjongens", "De Schippers", "De Herten", "De Uilen", "De Meeuwen", "De Kemphanen", "De Lynxen"],
    "stadium_words": ["Lindenlaan", "Molenweg", "Polderpark", "Dijkzicht", "Waterkant", "Eikenhorst", "Kanaalzijde", "Havenkade", "Wilgenhof",
                      "Heidepark", "Duinzicht", "Beukenlaan", "Vaartweg", "Sluispark", "Weidegrond", "Ridderhof", "Kasteelpark", "Esdoornlaan",
                      "Brugwachter", "Schapendrift"],
    "stadium_types": {"Stadion {first}": 6, "Sportpark {first}": 4, "{first} Arena": 2},
    "surname_share": 0.25,
    **agency(["{surname} Sportmanagement", "{word} Voetbalzaken", "{surname} & Partners", "{word} Talent"],
             ["Kompas", "Vuurtoren", "Horizon", "Anker", "Mijlpaal", "Fundament", "Brug", "Top", "Poolster", "Verte"]),
}

STYLES["flemish"] = {
    "suffixes": {"KV": 3, "Sporting": 3, "Racing": 3, "Union": 2, "Excelsior": 2, "KSV": 3, "RFC": 2, "Olympic": 2, "Patro": 1, "Crossing": 1},
    "prefixes": ["KV", "Sporting", "Racing", "Union", "Excelsior", "KSV", "RFC", "Olympic", "Patro", "Crossing"],
    "colours": {},
    "fallbacks": ["De Kanaries", "Les Loups", "De Kerels", "Les Sangliers", "De Koekoeken", "Les Dogues", "De Bokken", "Les Hirondelles",
                  "De Paters", "Les Faucons", "De Leeuwen", "Les Cerfs", "De Reuzen", "Les Corbeaux", "De Mijnwerkers", "Les Ours"],
    "stadium_words": ["Lindenhof", "Molenveld", "Kasteelpark", "Scheldekaai", "Heidebos", "Beukenhof", "Vijverpark", "Kerkveld", "Ridderveld",
                      "Begijnhof", "Pastorij", "Brouwerij", "Klokketoren", "Wilgendijk", "Leiezicht", "Maaskant", "Kanaalkant", "Abdijveld",
                      "Dennenbos", "Zandberg"],
    "stadium_types": {"Stadion {first}": 6, "Sportpark {first}": 2, "{first} Arena": 1},
    "surname_share": 0.25,
    **agency(["{surname} Sportmanagement", "Agence {surname}", "{word} Sports", "{word} Talent"],
             ["Kompas", "Vuurtoren", "Horizon", "Anker", "Mijlpaal", "Phare", "Brug", "Sommet", "Poolster", "Aube"]),
}

STYLES["portuguese"] = {
    "suffixes": {"Sporting": 4, "União": 4, "Académico": 3, "Desportivo": 3, "Atlético": 2, "Futebol Clube": 3, "Sport Clube": 2, "Clube Desportivo": 2},
    "prefixes": ["Sporting", "União", "Académico", "Desportivo", "Atlético", "Clube Desportivo"],
    "colours": {"Red": "Os Encarnados", "Blue": "Os Azuis", "Green": "Os Verdes", "White": "Os Brancos", "Black": "Os Negros",
                "Yellow": "Os Amarelos", "Orange": "Os Laranjas", "Claret": "Os Grenás", "Gold": "Os Dourados"},
    "fallbacks": ["Os Galos", "Os Falcões", "Os Pescadores", "Os Moleiros", "Os Gansos", "Os Lobos", "Os Corsários", "Os Marinheiros",
                  "Os Gaviões", "Os Touros", "Os Cavaleiros", "Os Lenhadores", "Os Vinhateiros", "Os Navegadores", "Os Mineiros", "Os Serranos"],
    "stadium_words": ["do Rio", "das Oliveiras", "da Ribeira", "do Moinho", "dos Pinheiros", "da Serra", "do Castelo", "da Ponte", "do Mar",
                      "das Laranjeiras", "do Vale", "dos Sobreiros", "da Fonte", "do Farol", "das Vinhas", "do Cais", "da Colina", "dos Loureiros",
                      "da Quinta", "do Largo"],
    "stadium_types": {"Estádio {first}": 7, "Parque {first}": 2, "Arena {first}": 1},
    "surname_share": 0.3,
    **agency(["{surname} Gestão Desportiva", "Agência {surname}", "{word} Sports Management", "{word} Talentos"],
             ["Bússola", "Horizonte", "Farol", "Âncora", "Marco", "Pilar", "Cume", "Aurora", "Rumo", "Estrela"]),
}

STYLES["turkish"] = {
    "suffixes": {"Spor": 8, "Belediyespor": 3, "Gençlik": 2, "İdman Yurdu": 2, "Gücü": 2, "Futbol Kulübü": 2, "Gençlerbirliği": 1},
    "prefixes": [],
    "colours": {"Red": "Kırmızılar", "Blue": "Mavililer", "Green": "Yeşiller", "Yellow": "Sarılar", "White": "Beyazlar", "Black": "Siyahlar",
                "Claret": "Bordolar", "Orange": "Turuncular", "Purple": "Morlar", "Navy": "Laciverttler"},
    "fallbacks": ["Kartallar", "Şahinler", "Kaplanlar", "Boğalar", "Atmacalar", "Kurtlar", "Yıldızlar", "Martılar", "Ceylanlar", "Akıncılar",
                  "Dalgalar", "Turnalar", "Doğanlar", "Kanaryalar", "Yiğitler", "Pars"],
    "stadium_words": ["Çınarlı", "Liman", "Kale", "Pınarbaşı", "Yeşilvadi", "Değirmen", "Kayalar", "Sahil", "Köprübaşı", "Bağlar", "Zeytinlik",
                      "Çamlık", "Gölbaşı", "Tepebaşı", "Meydan", "Bahçeli", "Kavaklı", "Dereboyu", "Ilıca", "Yıldıztepe"],
    "stadium_types": {"{first} Stadyumu": 7, "{first} Arena": 2},
    "surname_share": 0.15,
    **agency(["{surname} Spor Yönetimi", "{word} Menajerlik", "{surname} ve Ortakları", "{word} Futbol Danışmanlık"],
             ["Pusula", "Ufuk", "Fener", "Çapa", "Zirve", "Temel", "Köprü", "Şafak", "Yıldız", "Rota"]),
}

STYLES["czech"] = {
    "suffixes": {"FK": 5, "SK": 4, "Slavoj": 2, "Viktoria": 2, "Spartak": 2, "Slovan": 2, "Sokol": 2, "Baník": 2, "Dynamo": 1, "Jiskra": 2},
    "prefixes": ["FK", "SK", "Slavoj", "Viktoria", "Spartak", "Slovan", "Sokol", "Baník", "Dynamo", "Jiskra"],
    "colours": {},
    "fallbacks": ["Kanonýři", "Sokoli", "Vlci", "Medvědi", "Jeleni", "Havrani", "Orli", "Horníci", "Hutníci", "Vodníci", "Rytíři", "Kohouti",
                  "Bobři", "Rysové", "Bizoni", "Draci"],
    "stadium_words": ["Pod Lipami", "U Mlýna", "Na Výsluní", "Za Řekou", "Na Stráni", "U Brány", "Pod Hradem", "Na Ostrově", "U Rybníka",
                      "Na Pláni", "Pod Lesem", "U Mostu", "Na Návsi", "Za Tratí", "U Kaple", "Na Kopci", "Pod Skálou", "U Potoka", "Na Vyhlídce",
                      "Za Humny"],
    "stadium_types": {"Stadion {first}": 6, "Městský stadion {first}": 3, "Aréna {first}": 1},
    "surname_share": 0.1,
    **agency(["{surname} Sport Management", "Agentura {surname}", "{word} Sport", "{word} Talent"],
             ["Kompas", "Maják", "Obzor", "Kotva", "Milník", "Pilíř", "Vrchol", "Úsvit", "Polárka", "Most"]),
}

STYLES["slovak"] = {
    "suffixes": {"FK": 5, "MFK": 4, "ŠK": 3, "Tatran": 2, "Slovan": 2, "Spartak": 2, "Baník": 2, "Jednota": 2, "Družstevník": 1, "Lokomotíva": 1},
    "prefixes": ["FK", "MFK", "ŠK", "Tatran", "Slovan", "Spartak", "Baník", "Jednota", "Družstevník", "Lokomotíva"],
    "colours": {},
    "fallbacks": ["Sokoli", "Vlci", "Medvede", "Orly", "Horníci", "Hutníci", "Rytieri", "Kamzíci", "Jelene", "Bobri", "Rysy", "Draci",
                  "Kohúti", "Havrany", "Býci", "Zubry"],
    "stadium_words": ["Pod Tatrami", "Pri Mlyne", "Na Lúkach", "Za Riekou", "Pod Hradom", "Pri Moste", "Na Ostrove", "Pod Lesom", "Pri Potoku",
                      "Na Kopci", "Pod Skalou", "Na Výhľade", "Pri Kaplnke", "Na Stráni", "Pri Jazere", "Pod Lipami", "Za Traťou", "Na Planine",
                      "Pri Bráne", "Pod Vinicami"],
    "stadium_types": {"Štadión {first}": 6, "Mestský štadión {first}": 3},
    "surname_share": 0.1,
    **agency(["{surname} Sport Management", "Agentúra {surname}", "{word} Šport", "{word} Talent"],
             ["Kompas", "Maják", "Obzor", "Kotva", "Míľnik", "Pilier", "Vrchol", "Úsvit", "Polárka", "Most"]),
}

STYLES["greek"] = {
    "suffixes": {"AO": 4, "AE": 4, "Asteras": 2, "Ethnikos": 2, "Doxa": 2, "Proodeftiki": 2, "Enosis": 3, "Thyella": 2, "Keravnos": 1},
    "prefixes": ["AO", "AE", "Asteras", "Ethnikos", "Doxa", "Proodeftiki", "Enosis", "Thyella", "Keravnos"],
    "colours": {},
    "fallbacks": ["Oi Aetoi", "Ta Liontaria", "Ta Gerakia", "Oi Kentavroi", "Oi Thalassinoi", "Ta Delfinia", "Oi Polemistes", "Oi Ippotes",
                  "Ta Lykia", "Oi Naftes", "Oi Tavroi", "Ta Elafia", "Oi Glares", "Oi Kyklopes", "Oi Titanes", "Oi Spartiates"],
    "stadium_words": ["Elaionon", "Akropoleos", "Limanakiou", "Platanon", "Kastrou", "Neas Paralias", "Mylon", "Pefkon", "Ampelonon",
                      "Kyparission", "Agiou Georgiou", "Fanariou", "Petras", "Potamou", "Lofou", "Plateias", "Kipon", "Vrysis", "Akti", "Kampou"],
    "stadium_types": {"Gipedo {first}": 6, "Dimotiko Stadio {first}": 3, "Arena {first}": 1},
    "surname_share": 0.2,
    **agency(["{surname} Sports Management", "{word} Athlitiki", "{surname} & Synergates", "{word} Talent"],
             ["Pyxida", "Orizontas", "Faros", "Agkyra", "Korifi", "Themelio", "Gefyra", "Avgi", "Asteri", "Poreia"]),
}

STYLES["norwegian"] = {
    "suffixes": {"IL": 5, "FK": 5, "BK": 3, "Fotball": 2, "SK": 2, "IF": 2},
    "prefixes": [],
    "colours": {"Red": "De røde", "Blue": "De blå", "White": "De hvite", "Black": "De svarte", "Yellow": "De gule", "Green": "De grønne"},
    "fallbacks": ["Ørnene", "Ulvene", "Måkene", "Bjørnene", "Elgene", "Rypene", "Falkene", "Vikingene", "Fjellfolket", "Tyrene", "Ravnene",
                  "Laksene", "Haukene", "Reinsdyrene", "Lunder", "Sjøfolket"],
    "stadium_words": ["Linde", "Fjord", "Elve", "Furu", "Bjørke", "Brygge", "Havne", "Strand", "Eike", "Fjell", "Mølle", "Vika", "Nesset",
                      "Bakke", "Lunde", "Sjø", "Holme", "Dal", "Skog", "Bru"],
    "stadium_types": {"{first} Stadion": 5, "{first}banen": 3, "{first} Arena": 2},
    "surname_share": 0.05,
    **agency(["{surname} Sportsmanagement", "{word} Spilleragentur", "{surname} & Partnere", "{word} Talent"],
             ["Kompass", "Fyrtårn", "Horisont", "Anker", "Milepæl", "Fundament", "Bro", "Topp", "Nordstjerne", "Utsikt"]),
}

STYLES["swedish"] = {
    "suffixes": {"IF": 5, "IK": 4, "FF": 3, "BK": 3, "FC": 2, "BoIS": 1, "GIF": 2},
    "prefixes": [],
    "colours": {"Red": "De röda", "Blue": "De blå", "White": "De vita", "Black": "De svarta", "Yellow": "De gula", "Green": "De gröna"},
    "fallbacks": ["Örnarna", "Vargarna", "Måsarna", "Björnarna", "Älgarna", "Falkarna", "Lejonen", "Tjurarna", "Korparna", "Gäddorna",
                  "Svalorna", "Ugglorna", "Hökarna", "Lodjuren", "Sjöfararna", "Bergsmännen"],
    "stadium_words": ["Linde", "Ek", "Björk", "Strand", "Hamn", "Sjö", "Furu", "Kvarn", "Bro", "Ängs", "Berg", "Älv", "Skogs", "Holm", "Lund",
                      "Dal", "Vik", "Ås", "Hed", "Ström"],
    "stadium_types": {"{first}vallen": 5, "{first} Arena": 3, "{first} IP": 2},
    "surname_share": 0.0,
    **agency(["{surname} Sportmanagement", "{word} Spelaragentur", "{surname} & Partners", "{word} Talang"],
             ["Kompass", "Fyrtorn", "Horisont", "Ankare", "Milstolpe", "Grund", "Bro", "Topp", "Nordstjärna", "Utsikt"]),
}

STYLES["danish"] = {
    "suffixes": {"BK": 5, "IF": 4, "FC": 3, "Boldklub": 3, "GF": 2, "B": 1},
    "prefixes": [],
    "colours": {"Red": "De røde", "Blue": "De blå", "White": "De hvide", "Black": "De sorte", "Yellow": "De gule", "Green": "De grønne"},
    "fallbacks": ["Ørnene", "Ulvene", "Mågerne", "Bjørnene", "Løverne", "Falkene", "Tyrene", "Ravnene", "Vikingerne", "Hjortene", "Svalerne",
                  "Uglerne", "Høgene", "Sælerne", "Storkene", "Fiskerne"],
    "stadium_words": ["Linde", "Fjord", "Strand", "Havne", "Bøge", "Eng", "Mølle", "Skov", "Bro", "Sø", "Å", "Bakke", "Lund", "Holm", "Dal",
                      "Vig", "Hede", "Mark", "Toft", "Klint"],
    "stadium_types": {"{first} Stadion": 6, "{first} Park": 3, "{first} Arena": 1},
    "surname_share": 0.05,
    **agency(["{surname} Sportsmanagement", "{word} Spilleragentur", "{surname} & Partnere", "{word} Talent"],
             ["Kompas", "Fyrtårn", "Horisont", "Anker", "Milepæl", "Fundament", "Bro", "Top", "Nordstjerne", "Udsigt"]),
}

STYLES["polish"] = {
    "suffixes": {"KS": 4, "MKS": 3, "GKS": 3, "Polonia": 2, "Stal": 2, "Górnik": 2, "Olimpia": 2, "Unia": 2, "Sparta": 2, "Warta": 1},
    "prefixes": ["KS", "MKS", "GKS", "Polonia", "Stal", "Górnik", "Olimpia", "Unia", "Sparta", "Warta"],
    "colours": {},
    "fallbacks": ["Orły", "Wilki", "Sokoły", "Niedźwiedzie", "Żubry", "Górnicy", "Hutnicy", "Rycerze", "Kanonierzy", "Nafciarze", "Portowcy",
                  "Kolejarze", "Jastrzębie", "Lwy", "Rysie", "Bociany"],
    "stadium_words": ["przy Lipowej", "nad Rzeką", "pod Lasem", "przy Młynie", "na Wzgórzu", "przy Moście", "nad Jeziorem", "pod Zamkiem",
                      "przy Parku", "na Błoniach", "przy Dworcu", "na Polanie", "pod Dębami", "przy Ogrodach", "nad Portem", "na Skarpie",
                      "przy Wierzbach", "pod Sosnami", "na Łąkach", "przy Kanale"],
    "stadium_types": {"Stadion {first}": 7, "Arena {first}": 2},
    "surname_share": 0.1,
    **agency(["{surname} Sport Management", "Agencja {surname}", "{word} Sport", "{word} Talent"],
             ["Kompas", "Latarnia", "Horyzont", "Kotwica", "Kamień Milowy", "Filar", "Szczyt", "Świt", "Gwiazda Polarna", "Most"]),
}

GERMAN_COLOURS = {"Red": "Die Roten", "Blue": "Die Blauen", "White": "Die Weißen", "Black": "Die Schwarzen", "Yellow": "Die Gelben",
                  "Green": "Die Grünen", "Claret": "Die Weinroten", "Purple": "Die Violetten"}
GERMAN_AGENCY = agency(["{surname} Sportmanagement", "{surname} & Partner", "{word} Spielerberatung", "{word} Sports Consulting"],
                       ["Kompass", "Leuchtturm", "Horizont", "Meilenstein", "Fundament", "Brücke", "Anker", "Gipfel", "Polarstern", "Weitblick"])

STYLES["austrian"] = {
    "suffixes": {"SV": 5, "SK": 4, "FC": 3, "ASK": 2, "Union": 3, "Blau-Weiß": 2, "Sturm": 1, "Admira": 1},
    "prefixes": ["SV", "SK", "FC", "ASK", "Union", "Blau-Weiß", "Sturm", "Admira"],
    "colours": GERMAN_COLOURS,
    "fallbacks": ["Die Adler", "Die Wölfe", "Die Steinböcke", "Die Gämsen", "Die Bären", "Die Falken", "Die Knappen", "Die Hirsche",
                  "Die Löwen", "Die Bergler", "Die Murmeltiere", "Die Luchse", "Die Kraniche", "Die Flößer", "Die Schmiede", "Die Uhus"],
    "stadium_words": ["Alpenblick", "Bergwiese", "Lärchenhain", "Seewinkel", "Almweg", "Zirbenwald", "Mühlgraben", "Donauufer", "Föhrenhof",
                      "Kirchfeld", "Schlossberg", "Lindenhof", "Murufer", "Innsteg", "Krummholz", "Edelweiß", "Sonnhang", "Talboden",
                      "Rosenhügel", "Waldrand"],
    "stadium_types": {"Stadion am {first}": 5, "Sportpark {first}": 3, "{first}-Arena": 2},
    "surname_share": 0.2,
    **GERMAN_AGENCY,
}

STYLES["swiss"] = {
    "suffixes": {"FC": 6, "SC": 3, "AC": 2, "Étoile": 2, "Concordia": 2, "Helvetia": 1, "Red Star": 1},
    "prefixes": ["FC", "SC", "AC", "Étoile", "Concordia", "Helvetia", "Red Star"],
    "colours": {},
    "fallbacks": ["Die Steinböcke", "Les Aigles", "Gli Orsi", "Die Bären", "Les Loups", "Die Adler", "Les Lions", "Die Falken", "Les Cerfs",
                  "Die Wölfe", "Die Murmeli", "Les Bouquetins", "I Lupi", "Die Uhrmacher", "Les Horlogers", "Die Sennen"],
    "stadium_words": ["Seeufer", "Alpenblick", "Lindenhof", "Rheinufer", "Bergwiese", "Kirchfeld", "Schlossgarten", "Uferweg", "Rosenhang",
                      "Tannenhain", "Mühlbach", "Juraweg", "Aareufer", "Sonnenberg", "Gletscherblick", "Rebhang", "Talacker", "Eichholz",
                      "Brückenkopf", "Wiesengrund"],
    "stadium_types": {"Stadion {first}": 6, "Sportplatz {first}": 3, "{first}-Arena": 1},
    "surname_share": 0.1,
    **GERMAN_AGENCY,
}

STYLES["scottish"] = {
    "suffixes": {"Athletic": 3, "Rovers": 3, "Thistle": 3, "United": 3, "City": 2, "Albion": 2, "Wanderers": 2, "Academicals": 1, "Star": 1,
                 "Victoria": 1},
    "prefixes": [],
    "colours": {"Red": "The Reds", "Blue": "The Blues", "Navy": "The Dark Blues", "Yellow": "The Yellows", "Green": "The Greens",
                "Claret": "The Clarets", "Black": "The Blacks", "Amber": "The Ambers", "Maroon": "The Maroons", "White": "The Whites"},
    "fallbacks": ["The Stags", "The Eagles", "The Highlanders", "The Clansmen", "The Ospreys", "The Herons", "The Pipers", "The Miners",
                  "The Weavers", "The Shipbuilders", "The Gulls", "The Foxes", "The Stormers", "The Ferrymen", "The Lums", "The Brigs"],
    "stadium_words": ["Brae", "Loch", "Heather", "Glen", "Burnside", "Kirk", "Mill", "Craig", "Strath", "Links", "Harbour", "Firth", "Moor",
                      "Bridge", "Castle", "Rowan", "Ash", "Pine", "Ferry", "Cairn"],
    "stadium_types": {"Park": 6, "Road": 2, "Stadium": 2},
    "surname_share": 0.1,
    **agency(["{surname} Sports Management", "{surname} & Partners", "{word} Player Management", "{word} Sports"],
             ["Compass", "Lighthouse", "Horizon", "Anchor", "Milestone", "Cornerstone", "Bridge", "Summit", "North Star", "Thistle"]),
}

STYLES["croatian"] = {
    "suffixes": {"NK": 6, "HNK": 4, "Radnik": 2, "Graničar": 2, "Jadran": 2, "Primorac": 2, "Mladost": 2, "Sloga": 1},
    "prefixes": ["NK", "HNK", "Radnik", "Graničar", "Jadran", "Primorac", "Mladost", "Sloga"],
    "colours": {},
    "fallbacks": ["Galebovi", "Vukovi", "Sokolovi", "Orlovi", "Medvjedi", "Rudari", "Mornari", "Ribari", "Vitezovi", "Jeleni", "Lavovi",
                  "Dupini", "Bikovi", "Gavranovi", "Risovi", "Kormorani"],
    "stadium_words": ["Uz Rijeku", "Kod Mlina", "Na Brdu", "Pod Gradom", "Uz More", "Kod Mosta", "Na Otoku", "Pod Borovima", "Kod Luke",
                      "Na Poljani", "Uz Jezero", "Pod Hrastovima", "Kod Crkve", "Na Obali", "Pod Lipama", "Uz Potok", "Na Livadi",
                      "Kod Tvrđave", "Pod Maslinama", "Na Rivi"],
    "stadium_types": {"Stadion {first}": 7, "Gradski stadion {first}": 3},
    "surname_share": 0.1,
    **agency(["{surname} Sport Management", "Agencija {surname}", "{word} Sport", "{word} Talent"],
             ["Kompas", "Svjetionik", "Obzor", "Sidro", "Prekretnica", "Stup", "Vrh", "Zora", "Zvijezda", "Most"]),
}

STYLES["serbian"] = {
    "suffixes": {"FK": 6, "OFK": 2, "Radnički": 3, "Mladost": 3, "Sloga": 2, "Proleter": 2, "Železničar": 2, "Borac": 2},
    "prefixes": ["FK", "OFK", "Radnički", "Mladost", "Sloga", "Proleter", "Železničar", "Borac"],
    "colours": {},
    "fallbacks": ["Orlovi", "Vukovi", "Sokolovi", "Medvedi", "Rudari", "Železničari", "Vitezovi", "Jeleni", "Lavovi", "Ratnici", "Gavranovi",
                  "Bikovi", "Risovi", "Ribari", "Kovači", "Lađari"],
    "stadium_words": ["Kraj Reke", "Kod Mlina", "Na Brdu", "Pod Gradom", "Kod Mosta", "Na Ostrvu", "Pod Borovima", "Kraj Jezera", "Na Poljani",
                      "Pod Hrastovima", "Kod Crkve", "Na Obali", "Pod Lipama", "Kraj Potoka", "Na Livadi", "Kod Tvrđave", "Pod Vinogradima",
                      "Na Keju", "Kraj Šume", "Na Bregu"],
    "stadium_types": {"Stadion {first}": 7, "Gradski stadion {first}": 3},
    "surname_share": 0.1,
    **agency(["{surname} Sport Management", "Agencija {surname}", "{word} Sport", "{word} Talent"],
             ["Kompas", "Svetionik", "Horizont", "Sidro", "Prekretnica", "Stub", "Vrh", "Zora", "Zvezda", "Most"]),
}

STYLES["hungarian"] = {
    "suffixes": {"FC": 5, "SE": 4, "TE": 3, "VSC": 2, "AC": 2, "SC": 2, "ETO": 1},
    "prefixes": [],
    "colours": {},
    "fallbacks": ["A Sasok", "A Farkasok", "A Sólymok", "A Bányászok", "A Kohászok", "A Lovagok", "A Szarvasok", "Az Oroszlánok", "A Hajósok",
                  "A Vasutasok", "A Medvék", "A Bikák", "A Darvak", "A Hollók", "A Hiúzok", "A Gólyák"],
    "stadium_words": ["Ligetes", "Malomkerti", "Dunaparti", "Tisza-parti", "Hegyaljai", "Tölgyes", "Városkapu", "Hídfői", "Kastélykerti",
                      "Szőlőhegyi", "Fenyves", "Rétközi", "Várhegyi", "Tóparti", "Nyárfás", "Gesztenyés", "Kőhídi", "Rózsadombi", "Erdőszéli",
                      "Patakparti"],
    "stadium_types": {"{first} Stadion": 6, "{first} Aréna": 3, "{first} Sporttelep": 1},
    "surname_share": 0.1,
    **agency(["{surname} Sportmenedzsment", "{word} Sportügynökség", "{surname} és Társai", "{word} Tehetség"],
             ["Iránytű", "Világítótorony", "Horizont", "Horgony", "Mérföldkő", "Pillér", "Csúcs", "Hajnal", "Sarkcsillag", "Híd"]),
}

STYLES["ukrainian"] = {
    "suffixes": {"FK": 5, "Metalurh": 2, "Avanhard": 2, "Zirka": 2, "Kolos": 2, "Nyva": 2, "Hirnyk": 2, "Sokil": 2, "Enerhiia": 1},
    "prefixes": ["FK", "Metalurh", "Avanhard", "Zirka", "Kolos", "Nyva", "Hirnyk", "Sokil", "Enerhiia"],
    "colours": {},
    "fallbacks": ["Orly", "Vovky", "Sokoly", "Vedmedi", "Hirnyky", "Metalurhy", "Lytsari", "Kozaky", "Leleky", "Zubry", "Chaiky", "Buhai",
                  "Yastruby", "Leopardy", "Lysy", "Zhuravli"],
    "stadium_words": ["Kashtan", "Lypovyi Hai", "Zoria", "Sosnovyi Bir", "Mlynok", "Prychal", "Stepovyi", "Dubovyi Hai", "Vyshnevyi Sad",
                      "Ozernyi", "Kalynovyi", "Topolia", "Berezovyi", "Nadrichnyi", "Sonyachnyi", "Pahorb", "Kurhan", "Zatoka", "Lis", "Bereh"],
    "stadium_types": {"Stadion {first}": 6, "Arena {first}": 2},
    "surname_share": 0.1,
    **agency(["{surname} Sport Management", "Ahentstvo {surname}", "{word} Sport", "{word} Talent"],
             ["Kompas", "Mayak", "Obrii", "Yakir", "Vershyna", "Opora", "Mist", "Svitanok", "Zirka", "Shliakh"]),
}

STYLES["romanian"] = {
    "suffixes": {"FC": 5, "CS": 4, "ACS": 2, "Sportul": 2, "Unirea": 3, "Gloria": 2, "Viitorul": 2, "Progresul": 2, "Chimia": 1},
    "prefixes": ["FC", "CS", "ACS", "Sportul", "Unirea", "Gloria", "Viitorul", "Progresul", "Chimia"],
    "colours": {},
    "fallbacks": ["Vulturii", "Lupii", "Șoimii", "Urșii", "Minerii", "Feroviarii", "Cavalerii", "Leii", "Marinarii", "Petroliștii", "Zimbrii",
                  "Bourii", "Cerbii", "Corbii", "Pescarii", "Haiducii"],
    "stadium_words": ["de la Râu", "Morii", "Teilor", "Castanilor", "Podului", "Lacului", "Dealului", "Stejarilor", "Gării", "Portului",
                      "Cetății", "Viilor", "Plopilor", "Brazilor", "Izvorului", "Luncii", "Salcâmilor", "Fântânii", "Pădurii", "Malului"],
    "stadium_types": {"Stadionul {first}": 7, "Arena {first}": 2},
    "surname_share": 0.15,
    **agency(["{surname} Sport Management", "Agenția {surname}", "{word} Sport", "{word} Talente"],
             ["Busola", "Far", "Orizont", "Ancora", "Reper", "Pilon", "Vârf", "Zori", "Steaua Polară", "Pod"]),
}
