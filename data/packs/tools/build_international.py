"""National teams for international football (U6 Phase A).

Writes data/international/nations.json: every national team in the world
(the 47 nations whose players already live in the packs, 72 "shadow
nations" that have a national team and a player pool but no league, and 51
"light" nations that have a national team only), and the name cultures
their players are drawn from.

Run: python3 -B data/packs/tools/build_international.py
"""

import json
import os

LIGHT = [45, 38, 10, 4, 2, 1]
MED = [25, 45, 20, 6, 2, 2]
OLIVE = [5, 25, 40, 20, 7, 3]
TAN = [0, 10, 35, 35, 15, 5]
DARK = [0, 0, 2, 15, 45, 38]
MIXED = [10, 15, 20, 20, 20, 15]
EAST_ASIAN = [10, 55, 30, 5, 0, 0]

DARK_HAIR = {"Black": 55, "Dark brown": 40, "Brown": 5}
BLACK_HAIR = {"Black": 95, "Dark brown": 5}
FAIR_HAIR = {"Blond": 25, "Light brown": 30, "Brown": 30, "Dark brown": 12, "Red": 3}
MID_HAIR = {"Brown": 35, "Dark brown": 40, "Light brown": 15, "Black": 10}


def c(first, last, skin, hair, first_from=None, first_mix=None):
    d = {"first": first.split(), "last": last.split(), "skin": skin, "hair": hair}
    if first_from:
        d["first_from"] = first_from
    if first_mix is not None:
        d["first_mix"] = first_mix
    return d


CULTURES = {
    "south_asian": c("Aditya Akash Amrinder Anirudh Anwar Apuia Ashique Bipin Brandon Gurpreet Irfan Jeakson Lallianzuala Liston Mandar Manvir Naorem Nikhil Pritam Rahul Sahal Sandesh Subhasish Suresh Udanta Vikram",
                     "Ali Bheke Bose Chhangte Colaco Das Desai Fernandes Gill Jhingan Kotal Kumar Mahesh Mishra Nair Pandita Pillai Rai Rajan Rao Samad Sandhu Sharma Singh Thapa Wangjam Yadav",
                     [0, 0, 15, 40, 35, 10], BLACK_HAIR),
    "cantonese": c("Chun Ho Hin Jun Ka Kin Lok Man Ming Philip Shing Siu Tak Tsz Wai Wang Wing Yat Yiu Yu",
                   "Au Chan Cheng Cheung Chow Fung Ho Huang Ip Lam Lau Law Lee Leung Li Lo Ng Poon Sun Tam Tan Tsang Wong Wu Yip Yu Yuen",
                   EAST_ASIAN, BLACK_HAIR),
    "west_african_en": c("Abdoulie Abdul Alhaji Alieu Ansu Assan Bubacarr Ebrima Emmanuel Foday Ibrahim James Kei Lamin Mohamed Momodou Musa Mustapha Omar Oscar Patrick Samuel Sheriff Sulayman Yankuba Yusupha",
                         "Bah Bangura Barrow Bojang Camara Ceesay Colley Conteh Cooper Darboe Fofana Gomez Jallow Jammeh Janneh Johnson Kamara Kanu Kargbo Koroma Mansaray Minteh Njie Sanneh Sanyang Sesay Sillah Touray Turay",
                         DARK, BLACK_HAIR),
    "lusophone_african": c("Alfa Beto Bruno Bura Carlos Clesio Domingos Edmilson Elias Emilio Fali Geny Iban Jefferson Jesus Joao Jorge Jose Judilson Manuel Mario Marcelo Nanu Pablo Pepe Reinildo Sori Stanley Witi Zito",
                           "Balde Bonde Bikoro Camara Cande Catamo Cassama Djalo Dabo Embalo Esono Fernandes Ganet Gomes Lopes Mabil Mandava Mane Mendes Mendy Miquissone Nlavo Nsue Obiang Owono Pinto Rodrigues Salvador Sanca Semedo",
                           DARK, BLACK_HAIR),
    "comorian": c("Abdallah Ahmed Ali Anfane Bendjaloud Benjaloud Chaker Faiz Fouad Ibrahim Iyad Kassim Mohamed Myziane Nakibou Rafidine Said Salim Yacine Youssouf Zaydou",
                  "Abdou Ahamada Ali Aboubakari Bachirou Bakari Boina Boura Changama Hassan M'Changama M'Dahoma Maolida Mattoir Mogni Mohamed Oussoufa Said Selemani Soilihi Youssouf Zahary",
                  DARK, BLACK_HAIR),
    "malagasy": c("Andry Anicet Arnaud Carolus Clavin Dax Faneva Hakim Ibrahim Jean Jerome Johann Lalaina Loic Marco Melvin Njiva Pascal Rayan Romain Tendry Thomas Toky Warren",
                  "Abel Amada Andriamahitsinoro Andriamatsinoro Andrianarimanana Bapasy Caddy Couturier Dabo Fontaine Ilaimaharitra Lapoussin Metanire Morel Mombris Nomenjanahary Paulin Raheriniaina Rakotoharimalala Randriamanampy Randrianantenaina Randrianasolo Ratsimbazafy Raveloson Razakanantenaina",
                  [0, 0, 10, 35, 40, 15], BLACK_HAIR),
    "great_lakes": c("Abedi Ange Bienvenue Bonfils Christian Claude Cyubahiro Dieudonne Djihad Eric Frank Gael Haruna Innocent Jean Jordan Kevin Lague Muhadjiri Olivier Patrick Saido Saidi Thierry Yannick",
                     "Bigirimana Bimenyimana Bizimana Hakizimana Imanishimwe Kagere Kanakimana Mangwende Manzi Mugisha Mukunzi Mutsinzi Ndayishimiye Ndikumana Ngando Ngendakumana Niyomugabo Niyonkuru Niyonzima Nkundimana Nshimiyimana Nshuti Omborenga Rwatubyaye Tuyisenge",
                     DARK, BLACK_HAIR),
    "ethiopian": c("Abel Abubeker Aschalew Beneyam Biniyam Bereket Canaan Dawa Fasil Gatoch Getaneh Girma Mesfin Mesud Mignot Ramadan Shemeket Shimeles Surafel Suleman Tafesse Wegene Yared Yohannes",
                   "Abebe Alemu Assefa Bekele Belay Bogale Desta Fikre Gebremariam Gebremichael Girma Gugsa Hamid Hotessa Kebede Lemma Markneh Mohammed Nasir Panom Solomon Tadesse Tamene Teklemariam Tesfaye Worku Yusuf",
                   [0, 0, 5, 30, 45, 20], BLACK_HAIR),
    "somali": c("Abdi Abdirahman Abdulkadir Abdullahi Ahmed Ali Anwar Ayub Faysal Guled Hamza Hassan Ibrahim Ismail Liban Mohamed Mohamud Mukhtar Omar Said Yasin Yusuf Zakaria",
                "Abdi Abdullahi Abukar Aden Ahmed Ali Awale Dahir Duale Farah Gedi Hassan Hersi Hussein Ibrahim Isse Jama Mohamed Muse Nur Omar Osman Sheikh Warsame Yusuf",
                [0, 0, 2, 25, 50, 23], BLACK_HAIR),
    "eritrean": c("Abel Alexander Amanuel Biniam Daniel Dawit Ermias Filmon Henok Isaias Kidane Meron Merhawi Metkel Mohammed Natnael Robel Samuel Senai Simon Yonas Yosief",
                  "Abraha Andom Araya Asfaha Berhane Fessehaye Gebremeskel Ghebreab Ghirmay Habte Habtemariam Haile Kahsay Kidane Medhanie Mehari Mesfin Okbay Solomon Tecle Tekle Tesfagabir Tesfay Weldu Yohannes",
                  [0, 0, 5, 30, 45, 20], BLACK_HAIR),
    "albanian": c("Arber Ardit Armando Bekim Besart Blerim Dardan Elsid Endrit Ermir Fatos Flamur Gentian Ilir Klaus Kristjan Ledian Mergim Nedim Odise Rey Sokol Taulant Valon Xhuliano Ylber",
                  "Abazi Ademi Bajrami Basha Berisha Bytyqi Cana Dervishi Gashi Hasani Hoxha Hysaj Islami Kastrati Krasniqi Kryeziu Lila Mehmeti Muriqi Musliu Rama Rexhepi Sadiku Shala Shehu Toska Veliu Xhaka Zeqiri Kurti",
                  OLIVE, DARK_HAIR),
    "armenian": c("Aram Arman Artur Davit Edgar Erik Gagik Gor Hovhannes Karen Levon Narek Norayr Petros Robert Sargis Tigran Vahe Varazdat Zhirayr",
                  "Avetisyan Barseghyan Bichakhchyan Ghazaryan Grigoryan Hakobyan Harutyunyan Hovhannisyan Karapetyan Khachatryan Manucharyan Margaryan Martirosyan Mkrtchyan Petrosyan Sargsyan Simonyan Tadevosyan Vardanyan Yeghiazaryan Zakaryan Aghasyan",
                  OLIVE, DARK_HAIR),
    "azeri": c("Abbas Ali Anar Bahlul Elvin Emin Farid Gara Hasan Huseyn Ilkin Kamran Mahir Mahmud Murad Namik Orkhan Rahid Ramil Renat Rufat Tural Vugar",
                "Abdullayev Aliyev Bayramov Dadashov Emreli Guliyev Hasanov Huseynov Ibrahimli Isayev Jafarov Mammadov Mustafayev Nazarov Qurbanov Rzayev Safarov Salahli Sheydayev Taghiyev Valiyev Yusifov",
                OLIVE, DARK_HAIR),
    "belarusian": c("Aleksei Andrei Anton Artem Denis Dmitri Egor Ivan Kirill Maksim Mikhail Nikita Pavel Roman Sergei Stanislav Vadim Vitali Vladislav Yuri",
                    "Antilevski Baga Bykov Chernik Ebong Gromyko Kalachev Kislyak Korzun Kovalev Lisakovich Martynovich Melnikov Nekhaichik Polyakov Shevchenko Sivakov Skavysh Volkov Yablonski Zabelin",
                    LIGHT, FAIR_HAIR),
    "bulgarian": c("Aleksandar Atanas Bozhidar Dimitar Georgi Hristo Iliya Ivan Kaloyan Kiril Martin Nikolay Petar Plamen Radoslav Spas Stanislav Stefan Todor Valentin Viktor Yordan",
                   "Antov Chochev Despodov Dimitrov Georgiev Hristov Iliev Ivanov Kostadinov Krastev Minchev Nedelev Nikolov Petkov Petrov Popov Stoyanov Tsvetkov Yankov Zhelev Kraev",
                   MED, MID_HAIR),
    "estonian": c("Andres Ats Erik Henri Hindrek Joonas Karl Kevin Kristo Markus Martin Mattias Rasmus Robi Rocco Siim Taijo Tanel Vlasi Rauno",
                  "Ainsalu Anier Kait Kams Kuusk Lepik Liivak Mets Miller Ojamaa Paskotsi Poom Puri Saar Sappinen Tamm Teniste Vetkal Zenjov Sinyavskiy",
                  LIGHT, FAIR_HAIR),
    "faroese": c("Ari Arni Bardur Brandur Gunnar Gilli Hallur Heini Joan Jakup Klaemint Odmar Petur Rene Solvi Sonni Teitur Viljormur",
                 "Baldvinsson Benjaminsen Davidsen Edmundsson Faero Frederiksberg Hansen Joensen Johannesen Jacobsen Lamhauge Nattestad Olsen Poulsen Radosavljevic Samuelsen Sorensen Vatnhamar",
                 LIGHT, FAIR_HAIR),
    "finnish": c("Aapo Daniel Eero Glen Ilmari Jaakko Joel Jukka Kaan Leo Lukas Matti Miro Niko Oliver Onni Otto Pyry Robin Teemu Tuomas Urho",
                 "Alho Hamalainen Hostikka Jensen Kairinen Karjalainen Lappalainen Lod Niskanen Pohjanpalo Raitala Riski Schuller Skrabb Soiri Tenho Toivio Uronen Vaisanen Valakari Virtanen Korhonen",
                 LIGHT, FAIR_HAIR),
    "georgian": c("Anzor Budu Davit Giorgi Giga Gela Guram Irakli Jaba Levan Lasha Luka Mamuka Nika Otar Saba Sandro Shota Tornike Vakhtang Zuriko",
                  "Abuladze Beridze Chakvetadze Davitashvili Gagnidze Gocholeishvili Kashia Kiteishvili Kochorashvili Kvaratskhelia Kvekveskiri Lochoshvili Mamardashvili Mikautadze Shengelia Tabatadze Zivzivadze Gugeshashvili Lobjanidze Kakabadze",
                  OLIVE, DARK_HAIR),
    "gibraltarian": c("Aaron Adam Ayoub Bernardo Dayle Ethan Graeme James Jayce Joseph Julian Kian Lee Liam Louie Nicholas Roy Tjay",
                      "Annesley Badr Bosio Casciaro Chipolina Coombes Gomez Hernandez Jolley Lopes Mouelhi Olivero Pons Ronan Santos Scanlon Valarino Walker Torrilla Britto",
                      MED, MID_HAIR),
    "icelandic": c("Albert Aron Arnor Birkir Bjarki Daniel Gisli Gudmundur Hakon Hordur Isak Johann Jon Kolbeinn Mikael Orri Rurik Sverrir Thorir Viðar Willum",
                   "Arnarsson Bjarnason Einarsson Finnbogason Gudjohnsen Gudmundsson Gunnarsson Haraldsson Helgason Ingason Johannesson Jonsson Kristjansson Magnusson Oskarsson Palsson Sigurdsson Skulason Thorsteinsson Traustason",
                   LIGHT, FAIR_HAIR),
    "hebrew": c("Amit Dor Eden Eli Eran Gavriel Idan Itay Liel Manor Mohammad Nir Oscar Ofir Omer Raz Roy Sean Shon Tai Yonatan Yuval",
                "Abada Atzili Baribo Biton Cohen Dasa Elhamed Gloukh Haziza Hemed Kanichowsky Lavi Levi Marciano Peretz Revivo Safouri Shua Solomon Turgeman Zahavi Golasa",
                OLIVE, DARK_HAIR),
    "kazakh": c("Abzal Aibol Alibek Askhat Baktiyar Bauyrzhan Dastan Islambek Maxim Marat Nuraly Ramazan Sergei Stanislav Timur Yan Yerkebulan Zhaslan",
                "Abiken Alip Astanov Bystrov Dosmagambetov Islamkhan Kairov Kuat Marochkin Muzhikov Nurgaliyev Samorodov Seydakhmet Shomko Suyumbayev Tagybergen Valiullin Vorogovsky Zhaksylykov Zainutdinov",
                [5, 30, 45, 15, 5, 0], DARK_HAIR),
    "latvian": c("Alvis Andrejs Antonijs Arturs Daniels Davis Deniss Eduards Gints Janis Kristers Marko Martins Raimonds Roberts Roberts Vitalijs Vladislavs",
                 "Balodis Cernomordijs Emsis Gutkovskis Ikaunieks Jaunzems Jurkovskis Karklins Krollis Lipuska Ontuzans Ozols Purins Regza Savalnieks Steinbors Tobers Uldrikis Vapne Zjuzins",
                 LIGHT, FAIR_HAIR),
    "lithuanian": c("Armandas Arvydas Domantas Edvinas Fedor Gratas Gvidas Justas Karolis Linas Mantas Modestas Paulius Pijus Rokas Tomas Vilius Vykintas",
                    "Baravykas Cernych Dapkus Girdvainis Golubickas Gineitis Kazlauskas Lasickas Matulevicius Novikovas Petrauskas Sirgedas Slivka Stankevicius Sveikauskas Utkus Vaitkunas Vorobjovas Gertmonas Upstas",
                    LIGHT, FAIR_HAIR),
    "liechtensteiner": c("Andreas Aron Fabio Jens Kenny Lars Livio Lukas Marcel Martin Maximilian Michele Nicolas Noah Philipp Sandro Severin Simon",
                         "Brandle Buchel Frick Goppel Hasler Hofer Kaiser Kaufmann Luchinger Malin Marxer Meier Notaro Ritter Sele Wolfinger Yildiz Zund Schadler Kieber",
                         LIGHT, MID_HAIR),
    "luxembourgish": c("Aiman Alessio Christopher Danel Dirk Enes Eric Florian Gerson Laurent Leandro Maxime Mica Olivier Sebastien Seid Tim Vincent Yvandro",
                       "Barreiro Bohnert Borges Carlson Chanot Curci Dardari Gerson Jans Martins Mahmutovic Moris Olesen Pinto Rodrigues Selimovic Sinani Skenderovic Thill Moreira",
                       MED, MID_HAIR),
    "maltese": c("Andrei Brandon Cain Ferdinando Gabriel Ian James Jean Juan Jurgen Kemar Kurt Luke Matthew Paul Rodney Ryan Shaun Steve Teddy Yannick Zach",
                 "Agius Attard Borg Bonello Camilleri Caruana Corbalan Dimech Ellul Grech Guillaumier Mbong Muscat Overend Pace Satariano Shaw Teuma Vella Yankam Zammit Xuereb",
                 OLIVE, DARK_HAIR),
    "moldovan": c("Alexandru Artur Andrei Catalin Cristian Dan Denis Dumitru Eugen Ion Maxim Mihail Nichita Oleg Radu Serafim Sergiu Victor Vadim Veaceslav Vitalie",
                  "Ambros Baboglo Bodisteanu Caimacov Cojocari Craciun Dros Ginsari Ionita Jardan Mudrac Nicolaescu Platica Postolachi Racu Rata Reabciuk Revenco Stina Bors",
                  MED, MID_HAIR),
    "macedonian": c("Aleksandar Andrej Bojan Boban Daniel Darko Dimitar Egzon Enis Eljif Ezgjan Gjorgji Isnik Jani Kristijan Marjan Milan Nikola Stefan Visar",
                    "Alioski Atanasov Babunski Bardhi Churlinov Dimoski Elmas Gjorgjev Ilievski Kostadinov Miovski Murati Musliu Nestorovski Ristevski Ristovski Spirovski Trajkovski Velkovski Zajkov",
                    MED, DARK_HAIR),
    "sammarinese": c("Alessandro Andrea Dante Davide Enrico Filippo Fabio Giacomo Lorenzo Luca Manuel Marcello Matteo Michele Mirko Nicola Simone Tommaso",
                     "Battistini Benvenuti Berardi Brolli Ceccaroli Cevoli Fabbri Gasperoni Golinucci Grandoni Lazzari Mularoni Nanni Palazzi Rossi Simoncini Tomassini Valentini Zonzini Vitaioli",
                     MED, DARK_HAIR),
    "slovenian": c("Adam Andraz Benjamin Domen David Erik Jaka Jan Jasmin Jure Jost Luka Miha Nejc Petar Sandi Tim Timi Vanja Zan Zeljko Ziga",
                   "Bijol Blazic Brekalo Cerin Drkusic Elsnik Gnezda Horvat Ilicic Karnicnik Kurtic Lovric Mlakar Obrestad Oblak Sesko Sporar Stankovic Stojanovic Verbic Zeljkovic Zajc",
                   LIGHT, MID_HAIR),
    "andorran": c("Aaron Adria Albert Alex Bernat Cristian Eric Jordi Joan Marc Max Moises Pau Ricard Ruben Sergi Txus Victor",
                  "Alavedra Babot Cervos Clemente Garcia Gomes Lima Llovera Martinez Pujol Rebes Rodriguez Rubio San Nicolas Sanchez Valls Vieira Vales Rosas",
                  MED, DARK_HAIR),
    "kosovar": c("Amir Arbnor Arijan Atdhe Bersant Donat Edon Elbasan Elvis Florent Fidan Ilir Kreshnik Leart Lumbardh Mergim Milot Valon Vedat Zymer",
                 "Aliti Avdijaj Bajraktari Berisha Dresevic Hadergjonaj Halimi Kololli Krasniqi Loshaj Muriqi Nuhiu Paqarada Rashica Rrahmani Shala Tahiri Vojvoda Zhegrova Rexhbecaj",
                 OLIVE, DARK_HAIR),
    # Rest of the world
    "latin": c("Alan Alexis Bryan Carlos Cristian Darwin Diego Edison Enner Felix Franco Gonzalo Jhon Jonathan Jose Juan Kevin Luis Moises Nicolas Pervis Piero Renato Sebastian Willian Yeferson",
               "Acosta Aguirre Almada Alvarado Arboleda Benitez Caicedo Castillo Cuero Delgado Estupinan Flores Gonzalez Gutierrez Hincapie Lopez Mena Morales Ortiz Paredes Plata Quinonez Ramirez Romero Sosa Torres Valencia Vargas Vera Zambrano",
               [5, 20, 30, 25, 15, 5], DARK_HAIR),
    "chilean": c("Alexis Arturo Ben Claudio Charles Dario Diego Eduardo Erick Felipe Gabriel Guillermo Ignacio Mauricio Marcelino Paulo Rodrigo Tomas Victor",
                 "Alarcon Brereton Bravo Cortes Diaz Echeverria Galdames Gonzalez Isla Lichnovsky Loyola Maripan Medel Morales Nunez Osorio Pulgar Sierralta Suazo Valdes Vidal Zavala",
                 [10, 30, 35, 20, 5, 0], DARK_HAIR),
    "andean": c("Adrian Alex Andre Bryan Carlos Christian Diego Edison Erick Gianluca Hernan Jefferson Joao Jose Luis Marcos Miguel Oliver Paolo Pedro Raziel Renato Sergio Yoshimar",
                "Advincula Abram Callens Carrillo Cartagena Castillo Chavez Cueva Flores Gonzales Grimaldo Lapadula Lopez Mamani Quispe Ramos Santamaria Tapia Vaca Villca Yotun Zambrano Lora",
                [0, 10, 40, 35, 12, 3], DARK_HAIR),
    "american": c("Aidan Brenden Caleb Chris Christian Cole DeAndre Diego Ethan Gio Haji Jack Jesus Johnny Jordan Josh Malik Matt Miles Ricardo Sergino Tim Tyler Walker Weston Zack",
                  "Adams Aaronson Brooks Carter-Vickers Cowell Dest Ferreira Freeman Hughes Johnson Lund McKenzie Miller Morris Pepi Reyna Richards Robinson Sargent Scally Smith Steffen Tillman Turner Vazquez Weah Wright Yedlin",
                  MIXED, MID_HAIR),
    "canadian": c("Alphonso Ali Cyle David Derek Ismael Jacob Jonathan Kamal Liam Luc Mathieu Maxime Moise Niko Richie Samuel Stephen Tajon Theo",
                  "Adekugbe Ahmed Bombito Buchanan Choiniere Cornelius Crepeau Davies Eustaquio Fraser Hoilett Johnston Kone Laryea Larin Miller Osorio Piette Shaffelburg Sigur Waterman Millar",
                  MIXED, MID_HAIR),
    "central_american": c("Alberth Andy Anthony Bryan Carlos Celso Cesar Denil Edgar Eric Fidel Jairo Joel Jose Kervin Luis Michael Orbelin Pablo Rolando Romell Yoel",
                          "Aguilar Alvarado Arboine Barcenas Benguche Blackburn Calderon Carrasquilla Diaz Elis Escobar Godoy Lopez Martinez Mena Murillo Najar Palacios Quioto Rodriguez Rosales Waterman Zuniga Ugalde",
                          [0, 15, 30, 30, 18, 7], DARK_HAIR),
    "haitian": c("Bryan Carlens Danley Derrick Duckens Frantzdy Garven Jean-Kevin Jean-Ricner Johny Leverton Mechack Melchie Ricardo Steeven Wilde-Donald Yassin",
                 "Arcus Bellegarde Deedson Etienne Experience Jerome Lacroix Metusala Nazon Pierre Pierrot Placide Ade Saint-Juste Duverger Jean-Jacques Francois Joseph Louicius",
                 DARK, BLACK_HAIR),
    "trinidadian": c("Aubrey Andre Daniel Dantaye Jaheim Jesse Joevin Justin Kevin Kevon Levi Marvin Neveal Real Reon Ryan Shannon Sheldon Triston",
                     "Bateau Cyrus David Fortune Garcia Hackshaw Hodge Jones Joseph Moore Mitchell Molino Paul Phillips Rampersad Ranjitsingh Telfer Thomas Molino Lewis",
                     DARK, BLACK_HAIR),
    "curacao": c("Brandley Cuco Elson Eloy Gervane Godfried Jarchinio Jeremy Juninho Jurien Kenji Leandro Riechedly Roshon Sontje Tahith Vurnon",
                 "Antonia Bacuna Bazoer Brenet Chong Comenencia Cooper Doornbos Floranus Gaari Hansen Janga Kastaneer Locadia Martina Room Roemeratoe Hooi Felida Margaritha",
                 [0, 5, 15, 30, 35, 15], BLACK_HAIR),
    "egyptian": c("Ahmed Akram Amr Emam Hamdi Hossam Ibrahim Karim Mahmoud Marwan Mohamed Mostafa Mohanad Omar Ramadan Tarek Trezeguet Yasser Zizo",
                  "Abdelmonem Ashour Attia El Shenawy Elneny Fathi Gabaski Hamdy Hany Hegazi Kamal Kouka Marmoush Mohsen Rabia Sobhi Soliman Tawfik Zizo Fatouh",
                  TAN, BLACK_HAIR),
    "south_african": c("Aubrey Bongokuhle Evidence Grant Iqraam Khuliso Lyle Mihlali Mothobi Oswin Percy Relebohile Ronwen Sipho Siyabonga Teboho Themba Thapelo Tshepang Yaya",
                       "Appollis Foster Hlongwane Mayambela Mbatha Mbule Modiba Mokoena Morena Moremi Mudau Ndamane Ngcobo Ngezana Rayners Sibisi Tau Williams Xulu Zungu Sithole",
                       [3, 7, 10, 20, 35, 25], BLACK_HAIR),
    "central_african": c("Aaron Arthur Brian Cedric Chancel Dylan Fiston Gael Grady Jackson Joris Merveille Meschack Moise Nathanael Silas Theo Yannick Yoane Samuel",
                         "Bakambu Banza Bayindula Bongonda Elia Inonga Kakuta Kalulu Kayembe Kusa Masuaku Mbemba Mayele Mpasi Moutoussamy Mukau Pickel Tuanzebe Wissa Batubinsika Bolingi",
                         DARK, BLACK_HAIR),
    "east_african": c("Allan Aziz Bevis Collins Dennis Emmanuel Enock Fashion Frank Isaac Jerome Joseph Kings Klaus Lameck Moses Patson Rogers Steven Travis",
                      "Banda Bwalya Chama Daka Kangwa Kapumbu Mukwala Musonda Mwepu Okello Onyango Sakala Sserwadda Sunzu Kizza Kaweesa Mutyaba Ochaya Wasswa Chisamba",
                      DARK, BLACK_HAIR),
    "gulf": c("Abdullah Abdulrahman Ahmed Ali Fahad Faisal Firas Hamad Hassan Hussain Khalid Mohammed Musab Nasser Nawaf Saleh Salem Saud Sultan Yasser",
              "Al-Bulayhi Al-Dawsari Al-Faraj Al-Ghannam Al-Hamdan Al-Malki Al-Najei Al-Owais Al-Shahrani Al-Tambakti Afif Al-Haydos Al-Rawi Boudiaf Khoukhi Muntari Hassan Salman Al-Mandhar Kanno",
              TAN, BLACK_HAIR),
    "levantine": c("Ahmad Ali Amjad Aref Bashar Ehsan Hamza Ibrahim Jehad Mahmoud Mohammad Mousa Musa Nizar Omar Rami Saleh Yazan Yousef Zaid",
                   "Abu Zrayq Al-Arab Al-Mardi Al-Naimat Al-Rashdan Al-Taamari Al-Soma Haddad Khribin Kharbin Nasib Olwan Qasem Rawashdeh Sabra Shalabi Ubaid Yasin Bani Yaseen Alwan",
                   OLIVE, BLACK_HAIR),
    "iraqi": c("Ali Amjad Aymen Bashar Frans Hussein Ibrahim Jalal Karrar Mohanad Muntadher Osama Rebin Safaa Zidane Youssef Merchas Ahmed",
               "Adnan Al-Hamadi Attwan Bayesh Doski Farhan Hadi Hashim Hussein Iqbal Jassim Kadhim Natiq Rashid Sulaka Tariq Younis Zaid Ali Sadiq",
               TAN, BLACK_HAIR),
    "persian": c("Ali Alireza Amir Ehsan Hossein Majid Mehdi Milad Mohammad Morteza Payam Ramin Reza Roozbeh Saeid Sardar Shoja Vahid Saman Hamed Omid",
                 "Ahmadzadeh Beiranvand Cheshmi Ezatolahi Ghoddos Gholizadeh Hajsafi Hosseini Jahanbakhsh Kanaani Karimi Moharrami Mohebi Nourollahi Pouraliganji Rezaei Safari Taremi Torabi Yazdani Asadi Ebrahimi",
                 OLIVE, BLACK_HAIR),
    "uzbek": c("Abbosbek Abdukodir Akmal Azizbek Bobur Eldor Igor Jaloliddin Jamshid Khojimat Odiljon Otabek Oston Rustam Sherzod Umar Utkir Abbos",
               "Abdullaev Alikulov Ashurmatov Eshmurodov Fayzullaev Hamrobekov Iskanderov Khusanov Masharipov Nasrullaev Shomurodov Sergeev Shukurov Turgunboev Urunov Yusupov Erkinov Alijonov",
               [5, 30, 45, 15, 5, 0], DARK_HAIR),
    "japanese": c("Ayase Daichi Daizen Hidemasa Hiroki Junya Kaoru Keito Ko Koki Kota Kyogo Mao Ritsu Shogo Shuto Takefusa Takumi Takehiro Wataru Yuito Yukinari Zion Kaishu",
                  "Asano Doan Endo Furuhashi Hatate Ito Kamada Kubo Machida Maeda Minamino Mitoma Morita Nakamura Ozeki Sano Sugawara Suzuki Takai Tanaka Tomiyasu Ueda Watanabe Yamane Kobayashi Hayashi",
                  EAST_ASIAN, {"Black": 90, "Dark brown": 10}),
    "korean": c("Byeong-kwan Chang-hoon Dong-gyeong Gue-sung Hee-chan In-beom Jae-sung Jin-su Jun-ho Kang-in Min-jae Moon-hwan Seung-ho Seung-gyu Sung-yueng Tae-hwan Ui-jo Woo-yeong Yong-woo Young-woo Hyun-jun",
                "Bae Cho Hong Hwang Jeong Jo Kim Kwon Lee Moon Oh Paik Park Seol Son Song Yang Yoon Jung Na Seo Han",
                EAST_ASIAN, {"Black": 92, "Dark brown": 8}),
    "chinese": c("Bin Chenjie Fei Gang Hao Jiale Jun Lei Ming Peng Qiang Rui Shihao Tao Tianyi Wei Wu Xi Xiaoting Yang Yu Zhen Zhipeng",
                 "Chen Dai Fan Gao Han He Hu Huang Jiang Li Lin Liu Ma Sun Tan Wang Wei Wu Xie Xu Yan Yang Zhang Zhao Zhou Zhu",
                 EAST_ASIAN, {"Black": 95, "Dark brown": 5}),
    "southeast_asian": c("Anan Bambang Chanathip Dang Do Duy Egy Ekanit Hoang Marselino Nguyen Pratama Quang Rizky Supachok Suphanat Teerasil Thanh Tien Witan Asnawi Sandy",
                         "Arhan Chaiyawat Doan Hai Hoang Ketsatha Mueanta Nguyen Pham Phan Sarachat Sirisak Struick Hubner Tran Vu Witthaya Ridho Sayuri Jayadi Asnawi Pratama",
                         [0, 25, 45, 25, 5, 0], {"Black": 95, "Dark brown": 5}),
    "australian": c("Aiden Ajdin Alessandro Awer Bailey Cameron Craig Harry Jackson Jason Jordan Kai Keanu Kusini Lewis Martin Mathew Mitchell Nestory Riley Ryan Thomas",
                    "Baccus Behich Bos Boyle Circati Degenek Duke Goodwin Hrustic Irankunda Irvine Jurman Leckie McGree Metcalfe Miller O'Neill Rowles Ryan Souttar Vasilj Yengi Kuol",
                    [30, 35, 15, 10, 6, 4], MID_HAIR),
    "kiwi": c("Callan Ben Bill Chris Elijah Finn Joe Kosta Liberato Logan Marco Matthew Max Michael Nando Oliver Ryan Sarpreet Storm Tim Tyler",
              "Bell Boxall Barbarouses Bindon Cacace Elliot Garbett Just Payne Pijnaker Randall Reid Rogerson Rufer Sail Singh Stamenic Surman Tuiloma Waine Wood Old",
              [35, 30, 15, 12, 6, 2], MID_HAIR),
    "pacific": c("Alvin Ben Christopher Etonia Iosefa Jone Kavaia Kinson Laisenia Merrill Napolioni Rusiate Roy Setareki Sitiveni Taniela Tevita Tukana Waisake",
                 "Bulivou Dau Ganilau Kautoga Kumar Lal Matanisiga Naidu Nakalevu Raikuna Rabo Ralulu Roqica Tuivuna Turagabeci Vakatalesau Vasuitoga Waqa Krishna Tuimoce",
                 [0, 5, 15, 35, 35, 10], BLACK_HAIR),
    "melanesian": c("Alwin Atkin Benjamin Cesar Emile Felix Georges Jacques Joel Kenny Micah Michel Nathaniel Raphael Rex Tommy Wilson Yorick Zapata",
                    "Aisa Bako Dorre Gope-Fenepej Hmae Kakou Kawa Komboi Lauru Longo Mairi Naiwo Poatinda Sale Tale Tiko Wadrobert Waheo Wetewea Xowie",
                    [0, 0, 5, 25, 45, 25], BLACK_HAIR),
    "tahitian": c("Alvin Axel Emile Gervais Heirauarii Hiro Kavaia Mikael Raimana Roonui Sandro Taumihau Teaonui Tehau Teheiura Temarii Tumata Vaiarii",
                  "Aitamai Bennett Chong Hue Faatiarau Hnanyine Kauhane Labaste Lehaussois Mataitai Mauri Moux Roche Tauira Tehau Tepa Vahirua Vallar Varua Tamarii",
                  [0, 10, 30, 35, 20, 5], BLACK_HAIR),
    "west_african_fr": c("Abdoul Adama Bertrand Blati Cheick Dango Edmond Gustavo Hassane Issa Issoufou Lassina Mamadou Mohamed Naby Ousmane Sega Serhou Steve Ibrahim Moussa",
                         "Bayo Camara Conte Diallo Doumbouya Guilavogui Kaba Kouyate Kone Ouattara Sangare Sylla Toure Traore Zongo Dayo Bande Tapsoba Kabore Mounie Sessegnon Dossou",
                         DARK, BLACK_HAIR),
    "gabonese": c("Aaron Alexander Andre Bruno Denis Didier Guelor Jim Lloyd Mario Pierre-Emerick Shavy Sidney Ulrich Yrondu Johann",
                  "Allevinah Aubameyang Bouanga Ecuele Manga Kanga Lemina Meye Moucketou Mouandza Ndong Obiang Oyono Poko Sambissa Ndoumbou Bounga Akoue",
                  DARK, BLACK_HAIR),
}

# code, name, confed, strength, rep, dev, eco, imp, capital, stadium, capacity, nickname, colours, culture weights, language, leagues abroad
SHADOW = [
    ("ALB", "Albania", "Europe", 70, 58, 56, 46, 90, "Tirana", "Arena Kombetare", 22000, "Red and Blacks", ["#E41E20", "#000000"], {"albanian": 100}, "Albanian", ["ITA", "TUR", "GRE", "SUI"]),
    ("AND", "Andorra", "Europe", 48, 30, 34, 60, 60, "Andorra la Vella", "Estadi Nacional", 3300, "Tricolours", ["#10069F", "#FEDF00"], {"andorran": 100}, "Catalan", ["ESP", "FRA"]),
    ("ARM", "Armenia", "Europe", 62, 45, 50, 42, 85, "Yerevan", "Vazgen Sargsyan Republican Stadium", 14400, "The Eagles", ["#D90012", "#0033A0"], {"armenian": 100}, "Armenian", ["UKR", "ROU", "CYP"]),
    ("AZE", "Azerbaijan", "Europe", 60, 44, 50, 52, 82, "Baku", "Baku Olympic Stadium", 68700, "The Crescents", ["#00B5E2", "#EF3340"], {"azeri": 100}, "Azerbaijani", ["TUR", "UKR"]),
    ("BLR", "Belarus", "Europe", 60, 42, 54, 46, 84, "Minsk", "Dinamo Stadium", 22000, "The Whites", ["#C8313E", "#4AA657"], {"belarusian": 100}, "Belarusian", ["UKR", "POL", "SRB"]),
    ("BUL", "Bulgaria", "Europe", 62, 50, 54, 48, 88, "Sofia", "Vasil Levski National Stadium", 43000, "The Lions", ["#FFFFFF", "#00966E"], {"bulgarian": 100}, "Bulgarian", ["ROU", "GRE", "TUR", "POL"]),
    ("EST", "Estonia", "Europe", 56, 40, 52, 70, 78, "Tallinn", "A. Le Coq Arena", 14300, "Blue-Black-Whites", ["#0072CE", "#000000"], {"estonian": 100}, "Estonian", ["NOR", "SWE", "POL", "DEN"]),
    ("FRO", "Faroe Islands", "Europe", 52, 34, 46, 72, 72, "Torshavn", "Torsvollur", 5000, "The Islanders", ["#FFFFFF", "#0065BD"], {"faroese": 100}, "Faroese", ["DEN", "NOR", "SWE"]),
    ("FIN", "Finland", "Europe", 65, 52, 64, 86, 78, "Helsinki", "Helsinki Olympic Stadium", 36200, "Eagle-owls", ["#FFFFFF", "#002F6C"], {"finnish": 100}, "Finnish", ["SWE", "NOR", "DEN", "GER", "SCO"]),
    ("GEO", "Georgia", "Europe", 72, 58, 58, 44, 92, "Tbilisi", "Boris Paichadze Dinamo Arena", 54200, "The Crusaders", ["#FFFFFF", "#DA291C"], {"georgian": 100}, "Georgian", ["FRA", "ESP", "GER", "TUR", "GRE"]),
    ("GIB", "Gibraltar", "Europe", 44, 26, 30, 70, 55, "Gibraltar", "Europa Point Stadium", 8000, "The Rock", ["#DA291C", "#FFFFFF"], {"gibraltarian": 100}, "English", ["ENG", "ESP"]),
    ("ISL", "Iceland", "Europe", 64, 52, 60, 84, 82, "Reykjavik", "Laugardalsvollur", 9800, "Our Boys", ["#02529C", "#DC1E35"], {"icelandic": 100}, "Icelandic", ["DEN", "NOR", "SWE", "NED", "BEL"]),
    ("ISR", "Israel", "Europe", 66, 55, 62, 80, 85, "Jerusalem", "Teddy Stadium", 31700, "The Blue and Whites", ["#FFFFFF", "#0038B8"], {"hebrew": 100}, "Hebrew", ["BEL", "AUT", "GRE", "CYP"]),
    ("KAZ", "Kazakhstan", "Europe", 60, 42, 50, 56, 80, "Astana", "Astana Arena", 30200, "The Steppe Eagles", ["#00AFCA", "#FEC50C"], {"kazakh": 100}, "Kazakh", ["UKR", "TUR", "POL"]),
    ("KVX", "Kosovo", "Europe", 66, 46, 52, 38, 90, "Pristina", "Fadil Vokrri Stadium", 13900, "Dardanians", ["#244AA5", "#D0A650"], {"kosovar": 100}, "Albanian", ["SUI", "GER", "AUT", "SWE", "NOR", "BEL"]),
    ("LVA", "Latvia", "Europe", 55, 38, 50, 64, 76, "Riga", "Daugava Stadium", 10500, "Red-White-Reds", ["#9E3039", "#FFFFFF"], {"latvian": 100}, "Latvian", ["POL", "CZE", "SVK", "NOR"]),
    ("LIE", "Liechtenstein", "Europe", 46, 28, 36, 99, 55, "Vaduz", "Rheinpark Stadion", 7600, "The Blue-Reds", ["#002B7F", "#CE1126"], {"liechtensteiner": 100}, "German", ["SUI", "AUT"]),
    ("LTU", "Lithuania", "Europe", 56, 40, 50, 66, 76, "Vilnius", "LFF Stadium", 5000, "Yellow-Green-Reds", ["#FDB913", "#006A44"], {"lithuanian": 100}, "Lithuanian", ["POL", "CZE", "SVK", "HUN"]),
    ("LUX", "Luxembourg", "Europe", 60, 42, 58, 99, 70, "Luxembourg", "Stade de Luxembourg", 9400, "The Red Lions", ["#EA141D", "#00A1DE"], {"luxembourgish": 100}, "Luxembourgish", ["BEL", "FRA", "GER", "POR"]),
    ("MLT", "Malta", "Europe", 50, 34, 42, 76, 72, "Valletta", "National Stadium, Ta' Qali", 16700, "The Knights", ["#FFFFFF", "#CF142B"], {"maltese": 100}, "Maltese", ["ITA", "CYP"]),
    ("MDA", "Moldova", "Europe", 54, 34, 44, 36, 74, "Chisinau", "Zimbru Stadium", 10400, "The Tricolours", ["#0046AE", "#FFD200"], {"moldovan": 100}, "Romanian", ["ROU", "UKR", "CYP"]),
    ("MKD", "North Macedonia", "Europe", 64, 50, 54, 42, 86, "Skopje", "Tose Proeski Arena", 33000, "The Red Lions", ["#D20000", "#FFE600"], {"macedonian": 100}, "Macedonian", ["ITA", "TUR", "CRO", "SRB", "GRE"]),
    ("SMR", "San Marino", "Europe", 40, 22, 28, 80, 50, "San Marino", "San Marino Stadium", 7000, "La Serenissima", ["#5EB6E4", "#FFFFFF"], {"sammarinese": 100}, "Italian", ["ITA"]),
    ("SVN", "Slovenia", "Europe", 72, 60, 64, 76, 86, "Ljubljana", "Stozice Stadium", 16000, "The Dragons", ["#FFFFFF", "#005CE6"], {"slovenian": 100}, "Slovene", ["ITA", "GER", "AUT", "CRO", "SUI"]),
    ("BOL", "Bolivia", "South America", 60, 48, 46, 38, 92, "La Paz", "Estadio Hernando Siles", 41100, "La Verde", ["#007934", "#FFFFFF"], {"andean": 100}, "Spanish", ["POR", "ESP", "SUI"]),
    ("CHI", "Chile", "South America", 70, 66, 64, 62, 95, "Santiago", "Estadio Nacional", 46000, "La Roja", ["#D52B1E", "#0039A6"], {"chilean": 100}, "Spanish", ["ESP", "ITA", "POR", "TUR"]),
    ("ECU", "Ecuador", "South America", 76, 70, 64, 48, 96, "Quito", "Estadio Rodrigo Paz Delgado", 41500, "La Tri", ["#FFD100", "#034EA2"], {"latin": 100}, "Spanish", ["ENG", "ESP", "NED", "BEL", "GER", "ITA"]),
    ("PAR", "Paraguay", "South America", 73, 66, 60, 46, 96, "Asuncion", "Estadio Defensores del Chaco", 42400, "La Albirroja", ["#D52B1E", "#FFFFFF"], {"latin": 100}, "Spanish", ["ESP", "POR", "ITA", "ENG"]),
    ("PER", "Peru", "South America", 66, 62, 56, 50, 95, "Lima", "Estadio Nacional", 50000, "La Blanquirroja", ["#FFFFFF", "#D91023"], {"andean": 100}, "Spanish", ["ITA", "NED", "POR", "ESP"]),
    ("VEN", "Venezuela", "South America", 68, 58, 54, 34, 90, "Caracas", "Estadio Monumental de Maturin", 51800, "La Vinotinto", ["#7B1E2B", "#FFFFFF"], {"latin": 100}, "Spanish", ["ESP", "POR", "ITA", "TUR"]),
    ("USA", "United States", "North America", 76, 74, 76, 96, 85, "Washington", "MetLife Stadium", 82500, "The Stars and Stripes", ["#FFFFFF", "#0A3161"], {"american": 100}, "English", ["ENG", "GER", "NED", "ITA", "ESP", "FRA"]),
    ("CAN", "Canada", "North America", 74, 66, 70, 92, 80, "Ottawa", "BMO Field", 45000, "The Canucks", ["#D80621", "#FFFFFF"], {"canadian": 100}, "English", ["ENG", "BEL", "FRA", "GER", "POR"]),
    ("CRC", "Costa Rica", "North America", 66, 58, 56, 54, 92, "San Jose", "Estadio Nacional de Costa Rica", 35100, "Los Ticos", ["#CE1126", "#002B7F"], {"central_american": 100}, "Spanish", ["POR", "ESP", "BEL", "DEN"]),
    ("PAN", "Panama", "North America", 66, 56, 54, 56, 90, "Panama City", "Estadio Rommel Fernandez", 32000, "Los Canaleros", ["#DA121A", "#FFFFFF"], {"central_american": 100}, "Spanish", ["ESP", "POR", "BEL", "CRO"]),
    ("HON", "Honduras", "North America", 62, 52, 50, 40, 92, "Tegucigalpa", "Estadio Olimpico Metropolitano", 37300, "Los Catrachos", ["#00BCE4", "#FFFFFF"], {"central_american": 100}, "Spanish", ["ESP", "POR", "GRE"]),
    ("SLV", "El Salvador", "North America", 56, 44, 46, 42, 90, "San Salvador", "Estadio Cuscatlan", 44800, "La Selecta", ["#0F47AF", "#FFFFFF"], {"central_american": 100}, "Spanish", ["ESP", "POR"]),
    ("GUA", "Guatemala", "North America", 58, 46, 46, 44, 90, "Guatemala City", "Estadio Doroteo Guamuch Flores", 26000, "La Bicolor", ["#4997D0", "#FFFFFF"], {"central_american": 100}, "Spanish", ["ESP", "POR", "GRE"]),
    ("HAI", "Haiti", "North America", 58, 42, 40, 26, 90, "Port-au-Prince", "Stade Sylvio Cator", 10500, "Les Grenadiers", ["#00209F", "#D21034"], {"haitian": 100}, "French", ["FRA", "BEL", "SUI"]),
    ("TRI", "Trinidad and Tobago", "North America", 54, 44, 46, 58, 86, "Port of Spain", "Hasely Crawford Stadium", 23000, "The Soca Warriors", ["#CE1126", "#000000"], {"trinidadian": 100}, "English", ["ENG", "SCO"]),
    ("CUW", "Curacao", "North America", 58, 40, 46, 60, 80, "Willemstad", "Ergilio Hato Stadium", 15000, "The Blue Wave", ["#002B7F", "#F9E814"], {"curacao": 100}, "Dutch", ["NED", "BEL"]),
    ("EGY", "Egypt", "Africa", 74, 70, 60, 50, 97, "Cairo", "Cairo International Stadium", 75000, "The Pharaohs", ["#CE1126", "#FFFFFF"], {"egyptian": 100}, "Arabic", ["ENG", "FRA", "BEL", "POR", "TUR"]),
    ("RSA", "South Africa", "Africa", 68, 60, 58, 56, 92, "Pretoria", "FNB Stadium", 94700, "Bafana Bafana", ["#007749", "#FFB81C"], {"south_african": 100}, "English", ["ENG", "BEL", "POR", "SCO"]),
    ("COD", "DR Congo", "Africa", 70, 60, 54, 28, 95, "Kinshasa", "Stade des Martyrs", 80000, "The Leopards", ["#007FFF", "#CE1021"], {"central_african": 100}, "French", ["FRA", "BEL", "ENG", "GER"]),
    ("BFA", "Burkina Faso", "Africa", 68, 58, 50, 26, 95, "Ouagadougou", "Stade du 4-Aout", 29800, "The Stallions", ["#EF2B2D", "#009E49"], {"west_african_fr": 100}, "French", ["FRA", "BEL", "GER", "POR"]),
    ("GUI", "Guinea", "Africa", 66, 56, 50, 26, 95, "Conakry", "Stade du 28 Septembre", 25000, "Syli Nationale", ["#CE1126", "#FCD116"], {"west_african_fr": 100}, "French", ["FRA", "BEL", "ESP", "GER"]),
    ("GAB", "Gabon", "Africa", 64, 54, 50, 44, 92, "Libreville", "Stade de l'Amitie", 40000, "The Panthers", ["#009E60", "#FCD116"], {"gabonese": 100}, "French", ["FRA", "BEL", "ESP"]),
    ("ZAM", "Zambia", "Africa", 62, 52, 48, 32, 92, "Lusaka", "National Heroes Stadium", 60000, "Chipolopolo", ["#198A00", "#EF7D00"], {"east_african": 100}, "English", ["ENG", "AUT", "BEL", "SWE"]),
    ("UGA", "Uganda", "Africa", 58, 46, 46, 28, 90, "Kampala", "Mandela National Stadium", 45000, "The Cranes", ["#FCDC04", "#000000"], {"east_african": 100}, "English", ["SWE", "DEN", "BEL", "TUR"]),
    ("BEN", "Benin", "Africa", 60, 48, 46, 30, 90, "Porto-Novo", "Stade de l'Amitie", 20000, "The Cheetahs", ["#008751", "#FCD116"], {"west_african_fr": 100}, "French", ["FRA", "BEL", "SUI"]),
    ("JPN", "Japan", "Asia", 78, 74, 82, 92, 92, "Tokyo", "Japan National Stadium", 68000, "The Blues", ["#000555", "#FFFFFF"], {"japanese": 100}, "Japanese", ["GER", "ENG", "NED", "BEL", "FRA", "POR", "SCO"]),
    ("IRN", "Iran", "Asia", 72, 66, 60, 52, 96, "Tehran", "Azadi Stadium", 78100, "Team Melli", ["#FFFFFF", "#DA0000"], {"persian": 100}, "Persian", ["POR", "NED", "BEL", "GRE", "TUR"]),
    ("KOR", "South Korea", "Asia", 76, 72, 78, 90, 92, "Seoul", "Seoul World Cup Stadium", 66700, "The Taeguk Warriors", ["#C60C30", "#FFFFFF"], {"korean": 100}, "Korean", ["ENG", "GER", "FRA", "SCO", "BEL", "GRE"]),
    ("AUS", "Australia", "Asia", 72, 66, 72, 92, 88, "Canberra", "Stadium Australia", 83500, "The Roos", ["#FFCD00", "#00843D"], {"australian": 100}, "English", ["SCO", "ENG", "DEN", "NED", "BEL"]),
    ("QAT", "Qatar", "Asia", 64, 54, 66, 99, 80, "Doha", "Lusail Stadium", 88900, "The Maroons", ["#8A1538", "#FFFFFF"], {"gulf": 100}, "Arabic", ["BEL", "ESP", "AUT"]),
    ("KSA", "Saudi Arabia", "Asia", 66, 58, 62, 92, 92, "Riyadh", "King Fahd Sports City", 68000, "The Green Falcons", ["#006C35", "#FFFFFF"], {"gulf": 100}, "Arabic", ["ESP", "POR", "BEL"]),
    ("IRQ", "Iraq", "Asia", 63, 52, 50, 50, 95, "Baghdad", "Basra International Stadium", 65000, "Lions of Mesopotamia", ["#007A3D", "#FFFFFF"], {"iraqi": 100}, "Arabic", ["SWE", "NOR", "DEN", "TUR", "NED"]),
    ("UZB", "Uzbekistan", "Asia", 66, 54, 58, 44, 90, "Tashkent", "Milliy Stadium", 34000, "The White Wolves", ["#0099B5", "#FFFFFF"], {"uzbek": 100}, "Uzbek", ["TUR", "UKR", "POR", "ITA"]),
    ("UAE", "United Arab Emirates", "Asia", 60, 50, 58, 98, 82, "Abu Dhabi", "Zayed Sports City Stadium", 43000, "The Whites", ["#FFFFFF", "#00732F"], {"gulf": 100}, "Arabic", ["BEL", "POR"]),
    ("JOR", "Jordan", "Asia", 62, 50, 52, 46, 92, "Amman", "Amman International Stadium", 17600, "Al-Nashama", ["#CE1126", "#FFFFFF"], {"levantine": 100}, "Arabic", ["FRA", "BEL", "TUR", "CYP"]),
    ("OMA", "Oman", "Asia", 58, 46, 50, 66, 88, "Muscat", "Sultan Qaboos Sports Complex", 39000, "The Reds", ["#DB161B", "#FFFFFF"], {"gulf": 100}, "Arabic", ["BEL", "POR"]),
    ("CHN", "China", "Asia", 58, 52, 56, 76, 85, "Beijing", "Workers' Stadium", 68000, "Team Dragon", ["#EE1C25", "#FFFF00"], {"chinese": 100}, "Mandarin", ["POR", "ESP", "BEL", "NED"]),
    ("BHR", "Bahrain", "Asia", 55, 42, 46, 76, 84, "Manama", "Bahrain National Stadium", 24000, "Al-Ahmar", ["#CE1126", "#FFFFFF"], {"gulf": 100}, "Arabic", ["BEL", "POR"]),
    ("SYR", "Syria", "Asia", 56, 44, 42, 22, 90, "Damascus", "Abbasiyyin Stadium", 30000, "Qasioun Eagles", ["#CE1126", "#000000"], {"levantine": 100}, "Arabic", ["SWE", "GER", "NED", "TUR", "CYP"]),
    ("THA", "Thailand", "Asia", 54, 44, 52, 60, 88, "Bangkok", "Rajamangala Stadium", 51500, "The War Elephants", ["#241D4F", "#A51931"], {"southeast_asian": 100}, "Thai", ["BEL", "POR", "AUT"]),
    ("VIE", "Vietnam", "Asia", 54, 44, 52, 46, 92, "Hanoi", "My Dinh National Stadium", 40200, "The Golden Stars", ["#DA251D", "#FFFF00"], {"southeast_asian": 100}, "Vietnamese", ["BEL", "POR", "AUT"]),
    ("IDN", "Indonesia", "Asia", 56, 46, 50, 52, 95, "Jakarta", "Gelora Bung Karno Stadium", 77200, "The Garuda", ["#FF0000", "#FFFFFF"], {"southeast_asian": 100}, "Indonesian", ["NED", "BEL", "ITA", "ENG"]),
    ("NZL", "New Zealand", "Oceania", 62, 48, 60, 90, 72, "Wellington", "Eden Park", 50000, "The All Whites", ["#FFFFFF", "#000000"], {"kiwi": 100}, "English", ["ENG", "SCO", "NED", "DEN", "NOR"]),
    ("FIJ", "Fiji", "Oceania", 46, 30, 38, 44, 70, "Suva", "HFC Bank Stadium", 15000, "The Bula Boys", ["#68BFE5", "#FFFFFF"], {"pacific": 100}, "English", ["ENG", "SCO"]),
    ("NCL", "New Caledonia", "Oceania", 44, 28, 36, 70, 66, "Noumea", "Stade Numa-Daly", 16000, "Les Cagous", ["#0035AD", "#ED4135"], {"melanesian": 100}, "French", ["FRA", "BEL"]),
    ("PNG", "Papua New Guinea", "Oceania", 42, 26, 34, 34, 66, "Port Moresby", "Sir John Guise Stadium", 15000, "Kapuls", ["#000000", "#CE1126"], {"melanesian": 100}, "English", ["ENG", "SCO"]),
    ("SOL", "Solomon Islands", "Oceania", 44, 28, 34, 30, 74, "Honiara", "Lawson Tama Stadium", 22000, "Bonitos", ["#0051BA", "#FCD116"], {"melanesian": 100}, "English", ["ENG", "SCO"]),
    ("TAH", "Tahiti", "Oceania", 42, 26, 36, 66, 66, "Papeete", "Stade Pater", 11700, "Toa Aito", ["#CE1126", "#FFFFFF"], {"tahitian": 100}, "French", ["FRA", "BEL"]),
]

# Nations already in the world (their players live in the packs): their
# confederation, team colours, strength for teams without a league here
# (0 = worked out from the players) and where top-ups go.
EXISTING = [
    ("ENG", "England", "Europe", 0, ["#FFFFFF", "#CE1124"], "The Three Lions"),
    ("SCO", "Scotland", "Europe", 0, ["#003078", "#FFFFFF"], "The Tartan Army"),
    ("WAL", "Wales", "Europe", 0, ["#C8102E", "#00AB39"], "The Dragons"),
    ("NIR", "Northern Ireland", "Europe", 0, ["#00843D", "#FFFFFF"], "The Green and White Army"),
    ("IRL", "Ireland", "Europe", 0, ["#169B62", "#FF883E"], "The Boys in Green"),
    ("FRA", "France", "Europe", 0, ["#002395", "#ED2939"], "Les Bleus"),
    ("ESP", "Spain", "Europe", 0, ["#C60B1E", "#FFC400"], "La Roja"),
    ("GER", "Germany", "Europe", 0, ["#FFFFFF", "#000000"], "Die Mannschaft"),
    ("ITA", "Italy", "Europe", 0, ["#0066CC", "#FFFFFF"], "The Azzurri"),
    ("NED", "Netherlands", "Europe", 0, ["#FF6600", "#21468B"], "Oranje"),
    ("POR", "Portugal", "Europe", 0, ["#C8102E", "#046A38"], "A Selecao"),
    ("BEL", "Belgium", "Europe", 0, ["#ED2939", "#000000"], "The Red Devils"),
    ("SUI", "Switzerland", "Europe", 0, ["#DA291C", "#FFFFFF"], "La Nati"),
    ("AUT", "Austria", "Europe", 0, ["#ED2939", "#FFFFFF"], "Das Team"),
    ("POL", "Poland", "Europe", 0, ["#FFFFFF", "#DC143C"], "The White Eagles"),
    ("DEN", "Denmark", "Europe", 0, ["#C8102E", "#FFFFFF"], "Danish Dynamite"),
    ("NOR", "Norway", "Europe", 0, ["#BA0C2F", "#00205B"], "The Lions"),
    ("SWE", "Sweden", "Europe", 0, ["#FECC02", "#006AA7"], "Blagult"),
    ("CRO", "Croatia", "Europe", 0, ["#FFFFFF", "#FF0000"], "The Fiery Ones"),
    ("SRB", "Serbia", "Europe", 0, ["#C6363C", "#0C4076"], "The Eagles"),
    ("MNE", "Montenegro", "Europe", 64, ["#C40308", "#D3AE3B"], "The Brave Falcons"),
    ("BIH", "Bosnia and Herzegovina", "Europe", 68, ["#002395", "#FECB00"], "The Dragons"),
    ("TUR", "Türkiye", "Europe", 0, ["#E30A17", "#FFFFFF"], "The Crescent-Stars"),
    ("CZE", "Czechia", "Europe", 0, ["#D7141A", "#11457E"], "The Czech Lions"),
    ("SVK", "Slovakia", "Europe", 0, ["#FFFFFF", "#0B4EA2"], "The Falcons"),
    ("UKR", "Ukraine", "Europe", 0, ["#FFD500", "#005BBB"], "The Blue-Yellows"),
    ("GRE", "Greece", "Europe", 0, ["#0D5EAF", "#FFFFFF"], "Ethniki"),
    ("CYP", "Cyprus", "Europe", 0, ["#FFFFFF", "#002395"], "The Cypriots"),
    ("HUN", "Hungary", "Europe", 0, ["#CE2939", "#477050"], "The Magyars"),
    ("ROU", "Romania", "Europe", 0, ["#FCD116", "#002B7F"], "The Tricolours"),
    ("BRA", "Brazil", "South America", 82, ["#FFDF00", "#009C3B"], "A Selecao"),
    ("ARG", "Argentina", "South America", 83, ["#75AADB", "#FFFFFF"], "La Albiceleste"),
    ("URU", "Uruguay", "South America", 78, ["#5CBFEB", "#000000"], "La Celeste"),
    ("COL", "Colombia", "South America", 77, ["#FCD116", "#003893"], "Los Cafeteros"),
    ("MEX", "Mexico", "North America", 74, ["#006847", "#FFFFFF"], "El Tri"),
    ("JAM", "Jamaica", "North America", 62, ["#FED100", "#009B3A"], "The Reggae Boyz"),
    ("NGA", "Nigeria", "Africa", 74, ["#008751", "#FFFFFF"], "The Super Eagles"),
    ("GHA", "Ghana", "Africa", 70, ["#FFFFFF", "#006B3F"], "The Black Stars"),
    ("SEN", "Senegal", "Africa", 76, ["#FFFFFF", "#00853F"], "The Lions of Teranga"),
    ("MLI", "Mali", "Africa", 68, ["#14B53A", "#FCD116"], "The Eagles"),
    ("CIV", "Côte d'Ivoire", "Africa", 74, ["#FF8200", "#009E60"], "The Elephants"),
    ("ANG", "Angola", "Africa", 60, ["#CC092F", "#000000"], "Palancas Negras"),
    ("CPV", "Cape Verde", "Africa", 62, ["#003893", "#CF2027"], "The Blue Sharks"),
    ("CMR", "Cameroon", "Africa", 70, ["#007A5E", "#FCD116"], "The Indomitable Lions"),
    ("MAR", "Morocco", "Africa", 78, ["#C1272D", "#006233"], "The Atlas Lions"),
    ("ALG", "Algeria", "Africa", 72, ["#FFFFFF", "#006633"], "The Desert Foxes"),
    ("TUN", "Tunisia", "Africa", 68, ["#E70013", "#FFFFFF"], "The Eagles of Carthage"),
]

# Top-up destinations for the existing nations without a league here.
# Nations that only make up the fields of the continental tournaments and
# their qualifying. Real players of theirs in a world are picked as for any
# nation; the rest of the squad are stand-ins. No pool of theirs is put into
# clubs, so they do not crowd out the players a world already has. They come
# last in the file: a nation's place in it numbers its stand-ins in saves.
LIGHT_NATIONS = [
    ("MAS", "Malaysia", "Asia", 52, 42, 50, 58, 92, "Kuala Lumpur", "Bukit Jalil National Stadium", 87411, "Harimau Malaya", ["#FFCC00", "#010066"], {"southeast_asian": 100}, "Malay", []),
    ("IND", "India", "Asia", 48, 38, 46, 46, 60, "New Delhi", "Salt Lake Stadium", 68000, "The Blue Tigers", ["#1F4E9E", "#FF9933"], {"south_asian": 100}, "Hindi", []),
    ("SIN", "Singapore", "Asia", 47, 36, 46, 88, 78, "Singapore", "National Stadium", 55000, "The Lions", ["#EE2536", "#FFFFFF"], {"southeast_asian": 60, "south_asian": 40}, "English", []),
    ("KGZ", "Kyrgyzstan", "Asia", 52, 36, 44, 30, 80, "Bishkek", "Dolen Omurzakov Stadium", 23000, "The White Falcons", ["#E8112D", "#FFEF00"], {"uzbek": 100}, "Kyrgyz", ["RUS", "GER"]),
    ("PRK", "North Korea", "Asia", 54, 38, 48, 18, 88, "Pyongyang", "Rungrado 1st of May Stadium", 114000, "Chollima", ["#ED1C27", "#024FA2"], {"korean": 100}, "Korean", []),
    ("PLE", "Palestine", "Asia", 55, 40, 44, 22, 90, "Ramallah", "Faisal Al-Husseini International Stadium", 12500, "The Fida'i", ["#149954", "#FFFFFF"], {"levantine": 100}, "Arabic", ["SWE", "BEL"]),
    ("TJK", "Tajikistan", "Asia", 53, 36, 44, 20, 86, "Dushanbe", "Pamir Stadium", 20000, "The Persian Lions", ["#CC0000", "#006600"], {"uzbek": 100}, "Tajik", []),
    ("TKM", "Turkmenistan", "Asia", 48, 32, 42, 44, 78, "Ashgabat", "Ashgabat Stadium", 20000, "The Akhal-Tekes", ["#00843D", "#FFFFFF"], {"uzbek": 100}, "Turkmen", []),
    ("KUW", "Kuwait", "Asia", 51, 42, 46, 84, 88, "Kuwait City", "Jaber Al-Ahmad International Stadium", 60000, "Al-Azraq", ["#007A3D", "#FFFFFF"], {"gulf": 100}, "Arabic", []),
    ("YEM", "Yemen", "Asia", 46, 30, 38, 12, 88, "Sanaa", "Althawra Sports City Stadium", 30000, "The Red Devils", ["#CE1126", "#FFFFFF"], {"gulf": 100}, "Arabic", []),
    ("LBN", "Lebanon", "Asia", 51, 38, 42, 34, 74, "Beirut", "Camille Chamoun Sports City Stadium", 49500, "The Cedars", ["#EE161F", "#FFFFFF"], {"levantine": 100}, "Arabic", ["GER", "SWE"]),
    ("PHI", "Philippines", "Asia", 48, 32, 40, 42, 44, "Manila", "Rizal Memorial Stadium", 12873, "The Azkals", ["#0038A8", "#CE1126"], {"southeast_asian": 80, "latin": 20}, "Filipino", []),
    ("HKG", "Hong Kong", "Asia", 47, 36, 44, 86, 66, "Hong Kong", "Kai Tak Stadium", 50000, "The Strength", ["#DE2910", "#FFFFFF"], {"cantonese": 100}, "Cantonese", []),
    ("GAM", "Gambia", "Africa", 62, 46, 46, 20, 92, "Banjul", "Independence Stadium", 20000, "The Scorpions", ["#CE1126", "#3A7728"], {"west_african_en": 100}, "English", ["ITA", "BEL"]),
    ("GNB", "Guinea-Bissau", "Africa", 60, 44, 44, 16, 90, "Bissau", "Estadio 24 de Setembro", 20000, "The Wild Dogs", ["#CE1126", "#009E49"], {"lusophone_african": 100}, "Portuguese", ["POR", "FRA"]),
    ("CGO", "Congo", "Africa", 58, 48, 44, 34, 90, "Brazzaville", "Stade Alphonse Massemba-Debat", 33037, "The Red Devils", ["#DC241F", "#009543"], {"central_african": 100}, "French", ["FRA", "BEL"]),
    ("SLE", "Sierra Leone", "Africa", 57, 42, 42, 16, 90, "Freetown", "Siaka Stevens Stadium", 45000, "The Leone Stars", ["#1EB53A", "#0072C6"], {"west_african_en": 100}, "English", ["SWE", "ENG"]),
    ("ZIM", "Zimbabwe", "Africa", 58, 44, 44, 24, 88, "Harare", "National Sports Stadium", 60000, "The Warriors", ["#FFD200", "#006400"], {"south_african": 100}, "English", ["ENG", "RSA"]),
    ("TOG", "Togo", "Africa", 58, 46, 44, 22, 90, "Lome", "Stade de Kegue", 30000, "The Sparrowhawks", ["#FFCE00", "#006A4E"], {"west_african_fr": 100}, "French", ["FRA", "BEL"]),
    ("KEN", "Kenya", "Africa", 56, 42, 46, 36, 84, "Nairobi", "Moi International Sports Centre", 60000, "The Harambee Stars", ["#BB0000", "#006600"], {"east_african": 100}, "English", ["SWE"]),
    ("MTN", "Mauritania", "Africa", 58, 42, 44, 22, 88, "Nouakchott", "Stade Cheikha Ould Boidiya", 8200, "The Lions of Chinguetti", ["#00A95C", "#FFC400"], {"north_african": 100}, "Arabic", ["FRA"]),
    ("LBR", "Liberia", "Africa", 52, 40, 40, 14, 90, "Monrovia", "Samuel Kanyon Doe Sports Complex", 22000, "The Lone Stars", ["#BF0A30", "#002868"], {"west_african_en": 100}, "English", ["USA"]),
    ("COM", "Comoros", "Africa", 60, 40, 42, 20, 88, "Moroni", "Stade de Moroni", 10000, "The Coelacanths", ["#3D8E33", "#FFFFFF"], {"comorian": 100}, "French", ["FRA"]),
    ("EQG", "Equatorial Guinea", "Africa", 60, 44, 42, 40, 90, "Malabo", "Nuevo Estadio de Malabo", 15250, "The National Thunder", ["#E32118", "#3E9A00"], {"lusophone_african": 100}, "Spanish", ["ESP"]),
    ("MAD", "Madagascar", "Africa", 58, 40, 42, 14, 82, "Antananarivo", "Kianja Barea", 40880, "The Barea", ["#FC3D32", "#007E3A"], {"malagasy": 100}, "French", ["FRA"]),
    ("RWA", "Rwanda", "Africa", 54, 38, 44, 24, 88, "Kigali", "Amahoro Stadium", 45000, "The Wasps", ["#00A1DE", "#FAD201"], {"great_lakes": 100}, "French", ["BEL", "SWE"]),
    ("NAM", "Namibia", "Africa", 56, 40, 42, 40, 80, "Windhoek", "Independence Stadium", 25000, "The Brave Warriors", ["#003580", "#D21034"], {"south_african": 100}, "English", ["RSA"]),
    ("NIG", "Niger", "Africa", 54, 38, 40, 14, 86, "Niamey", "Stade General Seyni Kountche", 35000, "The Mena", ["#E05206", "#0DB02B"], {"west_african_fr": 100}, "French", ["FRA"]),
    ("MOZ", "Mozambique", "Africa", 59, 40, 42, 18, 88, "Maputo", "Estadio do Zimpeto", 42000, "The Mambas", ["#DE2010", "#007168"], {"lusophone_african": 100}, "Portuguese", ["POR"]),
    ("TAN", "Tanzania", "Africa", 57, 42, 46, 28, 92, "Dodoma", "Benjamin Mkapa Stadium", 60000, "The Taifa Stars", ["#1EB53A", "#00A3DD"], {"east_african": 100}, "Swahili", []),
    ("SDN", "Sudan", "Africa", 57, 40, 42, 14, 92, "Khartoum", "Al-Merrikh Stadium", 43000, "The Falcons of Jediane", ["#D21034", "#007229"], {"north_african": 100}, "Arabic", []),
    ("LBY", "Libya", "Africa", 56, 42, 42, 46, 90, "Tripoli", "Tripoli International Stadium", 50000, "The Mediterranean Knights", ["#239E46", "#E70013"], {"north_african": 100}, "Arabic", []),
    ("BOT", "Botswana", "Africa", 55, 38, 42, 44, 84, "Gaborone", "Obed Itani Chilume Stadium", 26000, "The Zebras", ["#6DA9D2", "#000000"], {"south_african": 100}, "English", ["RSA"]),
    ("BDI", "Burundi", "Africa", 54, 36, 40, 10, 88, "Gitega", "Intwari Stadium", 10000, "The Swallows", ["#CE1126", "#1EB53A"], {"great_lakes": 100}, "French", ["BEL"]),
    ("CTA", "Central African Republic", "Africa", 54, 36, 38, 10, 88, "Bangui", "Barthelemy Boganda Stadium", 20000, "The Wild Beasts", ["#003082", "#FFFFFF"], {"central_african": 100}, "French", ["FRA"]),
    ("ETH", "Ethiopia", "Africa", 53, 38, 42, 20, 86, "Addis Ababa", "Addis Ababa Stadium", 35000, "The Walias", ["#078930", "#FCDD09"], {"ethiopian": 100}, "Amharic", []),
    ("MWI", "Malawi", "Africa", 53, 36, 42, 12, 88, "Lilongwe", "Bingu National Stadium", 41100, "The Flames", ["#CE1126", "#000000"], {"south_african": 100}, "English", []),
    ("LES", "Lesotho", "Africa", 49, 32, 38, 18, 84, "Maseru", "Setsoto Stadium", 20000, "The Crocodiles", ["#00209F", "#009543"], {"south_african": 100}, "English", []),
    ("SOM", "Somalia", "Africa", 46, 30, 32, 10, 86, "Mogadishu", "Mogadishu Stadium", 35000, "The Ocean Stars", ["#4189DD", "#FFFFFF"], {"somali": 100}, "Somali", []),
    ("ERI", "Eritrea", "Africa", 47, 30, 30, 10, 84, "Asmara", "Cicero Stadium", 10000, "The Red Sea Boys", ["#4189DD", "#EA0437"], {"eritrean": 100}, "Tigrinya", []),
    ("SSD", "South Sudan", "Africa", 49, 30, 36, 10, 84, "Juba", "Juba National Stadium", 7000, "The Bright Stars", ["#078930", "#000000"], {"east_african": 100}, "English", ["AUS"]),
    ("CUB", "Cuba", "North America", 48, 34, 42, 30, 60, "Havana", "Estadio Pedro Marrero", 28000, "The Lions of the Caribbean", ["#CF142B", "#002A8F"], {"latin": 100}, "Spanish", ["ESP"]),
    ("GUY", "Guyana", "North America", 50, 34, 40, 48, 74, "Georgetown", "Synthetic Track and Field Facility", 3000, "The Golden Jaguars", ["#009E49", "#FCD116"], {"trinidadian": 100}, "English", ["ENG"]),
    ("LCA", "Saint Lucia", "North America", 47, 28, 36, 40, 72, "Castries", "Daren Sammy Cricket Ground", 15000, "The Piton Boys", ["#66CCFF", "#FCD116"], {"trinidadian": 100}, "English", []),
    ("VIN", "Saint Vincent and the Grenadines", "North America", 48, 28, 36, 32, 74, "Kingstown", "Arnos Vale Stadium", 18000, "Vincy Heat", ["#0072C6", "#FCD116"], {"trinidadian": 100}, "English", []),
    ("SUR", "Suriname", "North America", 58, 42, 42, 36, 82, "Paramaribo", "Franklin Essed Stadion", 7000, "The Natio", ["#377E3F", "#FFFFFF"], {"curacao": 100}, "Dutch", ["NED", "BEL"]),
    ("NCA", "Nicaragua", "North America", 52, 34, 40, 22, 62, "Managua", "Estadio Nacional de Futbol", 20000, "The Blue and White", ["#0067C6", "#FFFFFF"], {"central_american": 100}, "Spanish", ["CRC"]),
    ("DOM", "Dominican Republic", "North America", 51, 32, 40, 46, 40, "Santo Domingo", "Estadio Olimpico Felix Sanchez", 27000, "The Tricolour", ["#002D62", "#CE1126"], {"latin": 100}, "Spanish", ["ESP"]),
    ("GRN", "Grenada", "North America", 48, 28, 36, 40, 74, "St. George's", "Kirani James Athletic Stadium", 8000, "The Spice Boys", ["#CE1126", "#FCD116"], {"trinidadian": 100}, "English", ["ENG"]),
    ("SKN", "Saint Kitts and Nevis", "North America", 47, 28, 36, 58, 72, "Basseterre", "Warner Park", 4000, "The Sugar Boyz", ["#009E49", "#CE1126"], {"trinidadian": 100}, "English", ["ENG"]),
    ("PUR", "Puerto Rico", "North America", 48, 30, 38, 66, 40, "San Juan", "Juan Ramon Loubriel Stadium", 22000, "The Blue Hurricane", ["#EF0000", "#0050EF"], {"latin": 100}, "Spanish", ["USA"]),
]

EXISTING_LEAGUES = {
    "BRA": ["POR", "ESP", "ITA", "ENG", "FRA", "GER"], "ARG": ["ESP", "ITA", "POR", "ENG"], "URU": ["ESP", "ITA", "POR"],
    "COL": ["ESP", "POR", "ITA", "NED"], "MEX": ["ESP", "NED", "POR", "BEL"], "JAM": ["ENG", "SCO"], "NGA": ["ENG", "BEL", "FRA", "TUR"],
    "GHA": ["ENG", "BEL", "ITA", "DEN"], "SEN": ["FRA", "BEL", "ENG", "ITA"], "MLI": ["FRA", "BEL", "AUT"], "CIV": ["FRA", "BEL", "ENG", "ITA"],
    "ANG": ["POR", "FRA"], "CPV": ["POR", "NED", "FRA"], "CMR": ["FRA", "BEL", "ENG", "POR"], "MAR": ["ESP", "FRA", "BEL", "NED"],
    "ALG": ["FRA", "BEL", "POR"], "TUN": ["FRA", "BEL", "GER", "SUI"], "MNE": ["SRB", "ITA", "CRO"], "BIH": ["CRO", "GER", "AUT", "SRB"],
}
EXISTING_CULTURES = {
    "BRA": {"brazilian": 100}, "ARG": {"argentine": 100}, "URU": {"argentine": 100}, "COL": {"latin": 100}, "MEX": {"latin": 100},
    "JAM": {"caribbean": 100}, "NGA": {"nigerian": 100}, "GHA": {"ghanaian": 100}, "SEN": {"senegalese": 100}, "MLI": {"west_african": 100},
    "CIV": {"west_african": 100}, "ANG": {"west_african": 100}, "CPV": {"west_african": 100}, "CMR": {"west_african": 100},
    "MAR": {"north_african": 100}, "ALG": {"north_african": 100}, "TUN": {"north_african": 100}, "MNE": {"balkan": 100}, "BIH": {"balkan": 100},
}


def main():
    nations = []
    for (code, name, confed, strength, rep, dev, eco, imp, capital, stadium, capacity, nickname, colours, culture, lang, leagues) in SHADOW:
        for k in culture:
            assert k in CULTURES, k
        nations.append({
            "code": code, "name": name, "confed": confed, "shadow": True, "strength": strength,
            "reputation": rep, "development": dev, "economy": eco, "game_importance": imp,
            "capital": capital, "stadium": stadium, "capacity": capacity, "nickname": nickname,
            "colours": colours, "cultures": culture, "language": lang, "leagues": leagues,
        })
    for (code, name, confed, strength, colours, nickname) in EXISTING:
        nations.append({
            "code": code, "name": name, "confed": confed, "shadow": False, "strength": strength,
            "colours": colours, "nickname": nickname,
            "cultures": EXISTING_CULTURES.get(code, {}), "leagues": EXISTING_LEAGUES.get(code, []),
        })
    for (code, name, confed, strength, rep, dev, eco, imp, capital, stadium, capacity, nickname, colours, culture, lang, leagues) in LIGHT_NATIONS:
        for k in culture:
            # North African names come from the game's own packs.
            assert k in CULTURES or k == "north_african", k
        nations.append({
            "code": code, "name": name, "confed": confed, "shadow": True, "light": True, "strength": strength,
            "reputation": rep, "development": dev, "economy": eco, "game_importance": imp,
            "capital": capital, "stadium": stadium, "capacity": capacity, "nickname": nickname,
            "colours": colours, "cultures": culture, "language": lang, "leagues": leagues,
        })
    codes = [n["code"] for n in nations]
    assert len(codes) == len(set(codes)), "duplicate nation"
    by = {}
    for n in nations:
        by[n["confed"]] = by.get(n["confed"], 0) + 1
    print(len(nations), "nations", by)
    assert by["Europe"] == 54
    out = os.path.join(os.path.dirname(__file__), "..", "..", "international", "nations.json")
    with open(out, "w", encoding="utf-8") as f:
        json.dump({"nations": nations, "cultures": CULTURES}, f, ensure_ascii=False, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
