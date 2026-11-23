"""Real names the generator must never produce for the wider Europe packs
(checked when names::BLOCK_REAL_NAMES is on, before the public release).
A start: the top-flight clubs, their grounds and famous players and coaches.
Extend before release; see tests/fictional.rs."""

BLOCK = {
    "netherlands": {
        "clubs": ["Ajax", "AFC Ajax", "PSV", "PSV Eindhoven", "Feyenoord", "AZ Alkmaar", "AZ", "FC Twente", "FC Utrecht", "Vitesse", "SC Heerenveen", "FC Groningen", "Sparta Rotterdam", "NEC Nijmegen", "Go Ahead Eagles", "Heracles Almelo", "Willem II", "NAC Breda", "Fortuna Sittard", "PEC Zwolle", "RKC Waalwijk", "Excelsior", "Almere City", "FC Volendam"],
        "stadiums": ["Johan Cruijff ArenA", "Amsterdam ArenA", "Philips Stadion", "De Kuip", "AFAS Stadion", "De Grolsch Veste", "Stadion Galgenwaard", "GelreDome", "Abe Lenstra Stadion"],
        "people": ["Johan Cruyff", "Marco van Basten", "Ruud Gullit", "Dennis Bergkamp", "Virgil van Dijk", "Frenkie de Jong", "Arjen Robben", "Robin van Persie", "Clarence Seedorf", "Edwin van der Sar"],
        "words": ["Ajax", "Feyenoord", "PSV"],
    },
    "portugal": {
        "clubs": ["Benfica", "SL Benfica", "Sporting CP", "Sporting Lisbon", "FC Porto", "Porto", "SC Braga", "Braga", "Vitória de Guimarães", "Vitoria Guimaraes", "Boavista", "Rio Ave", "Famalicão", "Gil Vicente", "Moreirense", "Estoril Praia", "Casa Pia", "Arouca", "Santa Clara", "Farense", "Marítimo", "Nacional"],
        "stadiums": ["Estádio da Luz", "Estádio José Alvalade", "Estádio do Dragão", "Estádio Municipal de Braga", "Estádio D. Afonso Henriques", "Estádio do Bessa"],
        "people": ["Cristiano Ronaldo", "Eusébio", "Luís Figo", "José Mourinho", "Bruno Fernandes", "Bernardo Silva", "Rúben Dias", "Rui Costa", "Deco", "Pepe"],
        "words": ["Benfica", "Boavista"],
    },
    "belgium": {
        "clubs": ["Club Brugge", "Anderlecht", "RSC Anderlecht", "Standard Liège", "Standard Liege", "KRC Genk", "Genk", "KAA Gent", "Gent", "Royal Antwerp", "Antwerp", "Union Saint-Gilloise", "Union SG", "Cercle Brugge", "KV Mechelen", "OH Leuven", "Charleroi", "Sint-Truiden", "Westerlo", "KV Kortrijk", "STVV"],
        "stadiums": ["Jan Breydel Stadion", "Lotto Park", "Constant Vanden Stock", "Stade Maurice Dufrasne", "Cegeka Arena", "Ghelamco Arena", "Bosuilstadion", "Stade Joseph Marien", "Koning Boudewijnstadion"],
        "people": ["Kevin De Bruyne", "Eden Hazard", "Romelu Lukaku", "Thibaut Courtois", "Vincent Kompany", "Enzo Scifo", "Jan Ceulemans", "Paul Van Himst"],
        "words": ["Anderlecht", "Saint-Gilloise"],
    },
    "turkey": {
        "clubs": ["Galatasaray", "Fenerbahçe", "Fenerbahce", "Beşiktaş", "Besiktas", "Trabzonspor", "Başakşehir", "Istanbul Basaksehir", "Kasımpaşa", "Konyaspor", "Sivasspor", "Antalyaspor", "Alanyaspor", "Kayserispor", "Gaziantep FK", "Göztepe", "Samsunspor", "Rizespor", "Bursaspor", "Ankaragücü"],
        "stadiums": ["Rams Park", "Türk Telekom Stadyumu", "Şükrü Saracoğlu", "Vodafone Park", "Tüpraş Stadyumu", "Papara Park", "Atatürk Olimpiyat Stadı"],
        "people": ["Hakan Şükür", "Arda Turan", "Hakan Çalhanoğlu", "Fatih Terim", "Rüştü Reçber", "Emre Belözoğlu", "Arda Güler", "Kenan Yıldız"],
        "words": ["Galatasaray", "Fenerbahçe", "Beşiktaş", "Başakşehir", "Trabzonspor"],
    },
    "czechia": {
        "clubs": ["Sparta Prague", "AC Sparta Praha", "Slavia Prague", "SK Slavia Praha", "Viktoria Plzeň", "Viktoria Plzen", "Baník Ostrava", "Banik Ostrava", "Slovan Liberec", "Sigma Olomouc", "Mladá Boleslav", "Bohemians 1905", "Slovácko", "Hradec Králové", "Jablonec", "Teplice", "Zlín", "Dukla Prague"],
        "stadiums": ["Letná", "Generali Arena", "Eden Arena", "Fortuna Arena", "Doosan Arena", "Městský stadion Ostrava", "Stadion u Nisy"],
        "people": ["Pavel Nedvěd", "Petr Čech", "Tomáš Rosický", "Josef Masopust", "Karel Poborský", "Patrik Schick", "Milan Baroš", "Jan Koller"],
        "words": ["Slavia", "Baník"],
    },
    "greece": {
        "clubs": ["Olympiacos", "Olympiakos", "Panathinaikos", "AEK Athens", "PAOK", "Aris Thessaloniki", "OFI Crete", "Asteras Tripolis", "Atromitos", "Panetolikos", "Volos", "Lamia", "Levadiakos", "Panserraikos", "Kifisia", "Athens Kallithea"],
        "stadiums": ["Karaiskakis", "Georgios Karaiskakis Stadium", "Apostolos Nikolaidis", "Leoforos", "OPAP Arena", "Agia Sophia", "Toumba", "Kleanthis Vikelidis", "OAKA"],
        "people": ["Theodoros Zagorakis", "Angelos Charisteas", "Giorgos Karagounis", "Otto Rehhagel", "Vasilis Hatzipanagis", "Kostas Tsimikas", "Giorgos Samaras"],
        "words": ["Olympiacos", "Panathinaikos", "PAOK"],
    },
    "norway": {
        "clubs": ["Rosenborg", "Rosenborg BK", "Bodø/Glimt", "Bodo/Glimt", "Molde", "Molde FK", "Brann", "SK Brann", "Viking", "Viking FK", "Vålerenga", "Lillestrøm", "Strømsgodset", "Sarpsborg 08", "Tromsø", "Odd", "Haugesund", "Sandefjord", "HamKam", "Kristiansund", "Fredrikstad", "KFUM Oslo"],
        "stadiums": ["Lerkendal", "Aspmyra", "Aker Stadion", "Brann Stadion", "SR-Bank Arena", "Intility Arena", "Ullevaal", "Åråsen"],
        "people": ["Erling Haaland", "Martin Ødegaard", "Ole Gunnar Solskjær", "John Arne Riise", "Tore André Flo", "Egil Olsen", "Steffen Iversen"],
        "words": ["Rosenborg", "Glimt", "Vålerenga"],
    },
    "poland": {
        "clubs": ["Legia Warsaw", "Legia Warszawa", "Lech Poznań", "Lech Poznan", "Raków Częstochowa", "Rakow", "Wisła Kraków", "Wisla Krakow", "Górnik Zabrze", "Pogoń Szczecin", "Jagiellonia Białystok", "Jagiellonia", "Śląsk Wrocław", "Cracovia", "Zagłębie Lubin", "Piast Gliwice", "Lechia Gdańsk", "Widzew Łódź", "Korona Kielce", "Radomiak", "Stal Mielec"],
        "stadiums": ["Stadion Wojska Polskiego", "Stadion Miejski Poznań", "Stadion Śląski", "Stadion Narodowy", "Arena Zabrze"],
        "people": ["Robert Lewandowski", "Zbigniew Boniek", "Grzegorz Lato", "Kazimierz Deyna", "Wojciech Szczęsny", "Jerzy Dudek", "Jakub Błaszczykowski", "Piotr Zieliński"],
        "words": ["Legia", "Wisła", "Jagiellonia", "Pogoń"],
    },
    "denmark": {
        "clubs": ["FC Copenhagen", "FC København", "Brøndby", "Brondby IF", "FC Midtjylland", "Midtjylland", "AGF", "Aarhus", "Aalborg BK", "AaB", "OB", "Odense", "Randers FC", "Silkeborg IF", "Viborg FF", "FC Nordsjælland", "Nordsjaelland", "Lyngby", "Vejle", "Sønderjyske", "Esbjerg"],
        "stadiums": ["Parken", "Brøndby Stadion", "MCH Arena", "Ceres Park", "Aalborg Portland Park", "Right to Dream Park"],
        "people": ["Michael Laudrup", "Brian Laudrup", "Peter Schmeichel", "Kasper Schmeichel", "Christian Eriksen", "Allan Simonsen", "Jon Dahl Tomasson", "Rasmus Højlund"],
        "words": ["Brøndby", "Midtjylland", "Nordsjælland"],
    },
    "austria": {
        "clubs": ["Red Bull Salzburg", "RB Salzburg", "Rapid Wien", "SK Rapid", "Austria Wien", "Sturm Graz", "SK Sturm", "LASK", "Wolfsberger AC", "WAC", "TSV Hartberg", "Austria Klagenfurt", "WSG Tirol", "Rheindorf Altach", "Blau-Weiß Linz", "Grazer AK", "Admira Wacker"],
        "stadiums": ["Red Bull Arena Salzburg", "Allianz Stadion", "Generali Arena Wien", "Merkur Arena", "Raiffeisen Arena", "Ernst-Happel-Stadion"],
        "people": ["David Alaba", "Marko Arnautović", "Toni Polster", "Hans Krankl", "Herbert Prohaska", "Ernst Happel", "Marcel Sabitzer"],
        "words": ["LASK", "Admira"],
    },
    "switzerland": {
        "clubs": ["FC Basel", "Basel", "Young Boys", "BSC Young Boys", "FC Zürich", "Grasshoppers", "Grasshopper Club Zürich", "Servette", "FC Lugano", "FC St. Gallen", "FC Luzern", "FC Sion", "FC Winterthur", "Lausanne-Sport", "Yverdon-Sport", "FC Thun"],
        "stadiums": ["St. Jakob-Park", "Wankdorf", "Stadion Wankdorf", "Letzigrund", "Stade de Genève", "Kybunpark", "Swissporarena", "Tourbillon"],
        "people": ["Granit Xhaka", "Xherdan Shaqiri", "Yann Sommer", "Stéphane Chapuisat", "Alexander Frei", "Ottmar Hitzfeld", "Manuel Akanji"],
        "words": ["Grasshoppers", "Grasshopper", "Servette", "Young Boys"],
    },
    "scotland": {
        "clubs": ["Celtic", "Celtic FC", "Rangers", "Rangers FC", "Aberdeen", "Hearts", "Heart of Midlothian", "Hibernian", "Hibs", "Dundee United", "Dundee FC", "Motherwell", "Kilmarnock", "St Mirren", "St Johnstone", "Ross County", "Livingston", "Partick Thistle", "Inverness Caledonian Thistle", "Dunfermline", "Raith Rovers", "Falkirk"],
        "stadiums": ["Celtic Park", "Ibrox", "Ibrox Stadium", "Pittodrie", "Tynecastle", "Easter Road", "Tannadice", "Dens Park", "Fir Park", "Rugby Park", "Hampden Park", "Hampden"],
        "people": ["Kenny Dalglish", "Denis Law", "Alex Ferguson", "Jock Stein", "Graeme Souness", "Andy Robertson", "Scott McTominay", "John McGinn", "Ally McCoist", "Henrik Larsson"],
        "words": ["Celtic", "Hibernian", "Midlothian"],
    },
    "sweden": {
        "clubs": ["Malmö FF", "Malmo FF", "AIK", "Djurgården", "Djurgardens IF", "IFK Göteborg", "IFK Gothenburg", "Hammarby", "BK Häcken", "Hacken", "IF Elfsborg", "Elfsborg", "IFK Norrköping", "Kalmar FF", "IK Sirius", "Mjällby", "Halmstads BK", "GAIS", "Helsingborgs IF", "Örebro"],
        "stadiums": ["Eleda Stadion", "Friends Arena", "Strawberry Arena", "Tele2 Arena", "Gamla Ullevi", "Borås Arena", "Bravida Arena", "Platinumcars Arena"],
        "people": ["Zlatan Ibrahimović", "Henrik Larsson", "Fredrik Ljungberg", "Gunnar Nordahl", "Nils Liedholm", "Sven-Göran Eriksson", "Alexander Isak", "Dejan Kulusevski", "Viktor Gyökeres"],
        "words": ["Djurgården", "Hammarby", "Häcken", "Elfsborg"],
    },
    "croatia": {
        "clubs": ["Dinamo Zagreb", "GNK Dinamo", "Hajduk Split", "HNK Rijeka", "Rijeka", "Osijek", "NK Osijek", "Lokomotiva Zagreb", "Slaven Belupo", "Varaždin", "Istra 1961", "Gorica", "Šibenik"],
        "stadiums": ["Maksimir", "Stadion Maksimir", "Poljud", "Stadion Poljud", "Rujevica", "Opus Arena", "Kantrida"],
        "people": ["Luka Modrić", "Davor Šuker", "Ivan Rakitić", "Ivan Perišić", "Zvonimir Boban", "Robert Prosinečki", "Mario Mandžukić", "Joško Gvardiol", "Zlatko Dalić"],
        "words": ["Hajduk"],
    },
    "serbia": {
        "clubs": ["Red Star Belgrade", "Crvena Zvezda", "Partizan", "Partizan Belgrade", "Vojvodina", "Čukarički", "TSC Bačka Topola", "Radnički Niš", "Novi Pazar", "Napredak Kruševac", "OFK Beograd", "Spartak Subotica", "Mladost Lučani"],
        "stadiums": ["Rajko Mitić", "Marakana", "Stadion Partizana", "Karađorđe", "TSC Arena"],
        "people": ["Dragan Stojković", "Dejan Savićević", "Siniša Mihajlović", "Nemanja Vidić", "Branislav Ivanović", "Dušan Vlahović", "Aleksandar Mitrović", "Dragan Džajić"],
        "words": ["Crvena Zvezda", "Partizan", "Vojvodina"],
    },
    "hungary": {
        "clubs": ["Ferencváros", "Ferencvaros", "Fradi", "Puskás Akadémia", "Fehérvár", "Videoton", "Debreceni VSC", "Debrecen", "Újpest", "Ujpest", "MTK Budapest", "Honvéd", "Budapest Honvéd", "Paksi FC", "Paks", "Kecskeméti TE", "Zalaegerszeg", "Diósgyőr", "Győri ETO", "Nyíregyháza"],
        "stadiums": ["Groupama Aréna", "Pancho Aréna", "Nagyerdei Stadion", "Szusza Ferenc Stadion", "Bozsik Aréna", "Puskás Aréna", "MOL Aréna Sóstó"],
        "people": ["Ferenc Puskás", "Sándor Kocsis", "Nándor Hidegkuti", "Flórián Albert", "Dominik Szoboszlai", "Péter Gulácsi", "Gábor Király", "Marco Rossi"],
        "words": ["Ferencváros", "Honvéd", "Újpest", "Videoton"],
    },
    "ukraine": {
        "clubs": ["Shakhtar Donetsk", "Shakhtar", "Dynamo Kyiv", "Dynamo Kiev", "Dnipro-1", "Zorya Luhansk", "Vorskla Poltava", "Oleksandriya", "Kryvbas", "Polissya Zhytomyr", "Rukh Lviv", "Karpaty Lviv", "Chornomorets Odesa", "Metalist Kharkiv", "Kolos Kovalivka", "Veres Rivne", "Obolon Kyiv"],
        "stadiums": ["Donbas Arena", "Lobanovskyi Dynamo Stadium", "Olimpiyskiy", "NSC Olimpiyskiy", "Arena Lviv", "Metalist Stadium"],
        "people": ["Andriy Shevchenko", "Oleh Blokhin", "Valeriy Lobanovskyi", "Serhiy Rebrov", "Anatoliy Tymoshchuk", "Oleksandr Zinchenko", "Mykhailo Mudryk", "Andriy Yarmolenko"],
        "words": ["Shakhtar", "Zorya", "Vorskla"],
    },
    "romania": {
        "clubs": ["FCSB", "Steaua Bucharest", "Steaua București", "Dinamo Bucharest", "Dinamo București", "CFR Cluj", "Rapid Bucharest", "Rapid București", "Universitatea Craiova", "Universitatea Cluj", "Farul Constanța", "Petrolul Ploiești", "Sepsi OSK", "Oțelul Galați", "Hermannstadt", "UTA Arad", "Politehnica Iași", "Gloria Buzău", "Unirea Slobozia"],
        "stadiums": ["Arena Națională", "Stadionul Ghencea", "Stadionul Steaua", "Dr. Constantin Rădulescu", "Giulești", "Ion Oblemenco", "Cluj Arena"],
        "people": ["Gheorghe Hagi", "Gheorghe Popescu", "Adrian Mutu", "Dan Petrescu", "Cristian Chivu", "Florin Răducioiu", "Mircea Lucescu", "Helmuth Duckadam"],
        "words": ["FCSB", "Steaua", "Oțelul"],
    },
    "cyprus": {
        "clubs": ["APOEL", "APOEL Nicosia", "Omonia", "Omonia Nicosia", "Anorthosis Famagusta", "Apollon Limassol", "AEL Limassol", "Aris Limassol", "AEK Larnaca", "Pafos FC", "Paphos FC", "Nea Salamis", "Ethnikos Achna", "Karmiotissa", "Enosis Neon Paralimni", "Doxa Katokopias", "Olympiakos Nicosia"],
        "stadiums": ["GSP Stadium", "Neo GSP", "Alphamega Stadium", "AEK Arena", "Antonis Papadopoulos", "Stelios Kyriakides", "Tsirion"],
        "people": ["Michalis Konstantinou", "Ioannis Okkas", "Efstathios Aloneftis", "Konstantinos Charalambidis", "Marinos Ouzounidis"],
        "words": ["APOEL", "Omonia", "Anorthosis"],
    },
    "slovakia": {
        "clubs": ["Slovan Bratislava", "ŠK Slovan Bratislava", "Spartak Trnava", "DAC Dunajská Streda", "DAC 1904", "MŠK Žilina", "Zilina", "Ružomberok", "Podbrezová", "Trenčín", "AS Trenčín", "Michalovce", "Košice", "Skalica", "Dukla Banská Bystrica", "Komárno", "Zlaté Moravce"],
        "stadiums": ["Tehelné pole", "Národný futbalový štadión", "City Arena Trnava", "MOL Aréna", "Štadión pod Dubňom", "Košická futbalová aréna"],
        "people": ["Marek Hamšík", "Milan Škriniar", "Martin Škrtel", "Ján Ďurica", "Stanislav Lobotka", "Róbert Vittek", "Ladislav Kubala", "Ján Popluhár"],
        "words": ["DAC 1904", "Ružomberok"],
    },
}
