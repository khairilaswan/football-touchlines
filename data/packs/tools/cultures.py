"""Name cultures shared by the nation packs abroad.

Every name here is a common given name or surname. Pools leave out the
surnames of famous footballers and managers, and each pack's blocklist
catches the well-known combinations that remain possible.
"""

LIGHT = [45, 38, 10, 4, 2, 1]
MED = [25, 45, 20, 6, 2, 2]
DARK = [0, 0, 2, 15, 45, 38]

C = {}

C["italian"] = {
    "first": """Alessandro Andrea Antonio Christian Claudio Daniele Davide Diego Edoardo Emanuele Enrico Fabrizio Federico Filippo Francesco
Gabriele Giacomo Gianluca Giorgio Giovanni Giulio Giuseppe Jacopo Leonardo Lorenzo Luca Manuel Marco Mattia Matteo Michele Mirko Nicolo
Pietro Raffaele Riccardo Roberto Salvatore Samuele Simone Stefano Tommaso Valerio Vincenzo Alberto Angelo Carlo Cristian Dario Elia Ettore
Fausto Flavio Gaetano Ivan Lapo Massimo Nicola Paolo Renato Sergio Tiziano Umberto""".split(),
    "last": """Amato Barbieri Bellini Benedetti Bernardi Bertolini Bianchetti Bonetti Bruno Caruso Cattaneo Colombo Conti Costanzo D'Amico
De Luca De Santis Esposito Fabbri Farina Ferraro Fiore Fontana Galli Gentile Giordano Grasso Greco Guerra Leone Lombardi Longo Mancuso
Marchetti Mariani Martinelli Mazza Messina Monti Morelli Moretti Negri Orlando Palumbo Parisi Pellegrini Pozzi Rinaldi Rizzo Romano Ruggiero
Russo Sala Sanna Santoro Serra Silvestri Sorrentino Testa Valentini Vitale Zanetti Zanella Basile Bellucci Carbone Ceccarelli Cirillo Coppola
D'Angelo Donati Ferri Gatti Lorusso Marini Mele Melis Neri Ricci Riva Rossetti Sartori Tedesco Villa Zanotti Arena Bonfanti Brambilla
Castelli Cocco Corsini Dell'Orto Fadda Lazzari Masiero Pagano Piras Scotti Tosi Vianello""".split(),
    "skin": [30, 45, 17, 5, 2, 1],
    "hair": {"Dark brown": 50, "Black": 30, "Brown": 17, "Light brown": 3},
}

C["spanish"] = {
    "first": """Adrian Alberto Alejandro Alex Alvaro Andres Angel Antonio Asier Borja Carlos Cristian Daniel David Diego Eduardo Enrique Fernando
Francisco Gonzalo Guillermo Hector Hugo Ignacio Iker Ivan Javier Jesus Jon Jorge Jose Juan Julen Lucas Luis Manuel Marc Marcos Mario Martin
Miguel Nacho Oscar Pablo Pau Pedro Rafael Raul Roberto Ruben Samuel Santiago Sergio Unai Victor Xavi Aitor Gorka Joel Oriol Rodrigo Mikel""".split(),
    "last": """Aguilar Alvarez Arias Benitez Blanco Bravo Caballero Calvo Campos Cano Carmona Carrasco Castillo Castro Cortes Crespo Cruz Delgado Diez
Duran Esteban Fernandez Flores Fuentes Gallego Garrido Gil Gimenez Gomez Gonzalez Guerrero Gutierrez Hernandez Herrera Herrero Hidalgo
Iglesias Jimenez Leon Lorenzo Lozano Marin Marquez Martin Medina Mendez Molina Montero Mora Morales Moreno Munoz Navarro Nieto Nunez Ortega
Ortiz Pascual Pastor Pena Prieto Rodriguez Roman Rubio Saez Sanchez Santana Santiago Serrano Soler Soto Suarez Vargas Velasco Vicente
Vidal Aranda Ballesteros Bermudez Cabrera Cuesta Escudero Ferrer Lara Luque Manzano Moya Pardo Quintana Robles Salinas Toledo Valero
Etxeberria Goikoetxea Arrieta Aldekoa Puig Riera Vila Pujol Sola""".split(),
    "skin": [25, 45, 20, 6, 2, 2],
    "hair": {"Dark brown": 50, "Black": 33, "Brown": 15, "Light brown": 2},
}

C["german"] = {
    "first": """Alexander Andreas Benedikt Benjamin Christian Christoph Daniel David Dennis Dominik Elias Fabian Felix Finn Florian Frederik
Jan Jannik Jakob Johannes Jonas Julian Kai Kevin Lars Leon Lennart Luca Lukas Malte Marcel Marco Marius Mario Markus Matthias Max
Maximilian Michael Moritz Nico Niklas Nils Noah Oliver Pascal Patrick Paul Philipp Robin Sebastian Simon Stefan Sven Tim Timo Tobias
Tom Torben Yannick Henrik Jens Ole Hannes Lasse Bastian""".split(),
    "last": """Bauer Becker Beck Berger Brandt Braun Busch Dietrich Ebert Engel Fischer Frank Friedrich Fuchs Graf Hahn Hartmann Haas Heinrich
Hermann Hoffmann Horn Huber Jung Kaiser Keller Klein Koch Kraft Kraus Krueger Kuhn Lang Lehmann Lorenz Ludwig Maier Mayer Meier Moeller
Neumann Otto Peters Pohl Richter Roth Sauer Schaefer Scholz Schreiber Schubert Schulte Schulz Schumann Schwarz Seidel Simon Sommer Stein
Thomas Vogel Vogt Voigt Wagner Walter Weber Wendt Winkler Wolf Ziegler Zimmermann Albrecht Brunner Dorn Eckert Falk Gerber Hagemann
Heller Jansen Kessler Lindner Marquardt Nowak Pfeiffer Rieger Sander Seifert Stahl Thiel Ulrich Wenzel""".split(),
    "skin": [55, 35, 6, 2, 1, 1],
    "hair": {"Brown": 38, "Light brown": 25, "Blond": 22, "Dark brown": 13, "Ginger": 2},
}

C["french"] = {
    "first": """Adrien Alexandre Antoine Arthur Axel Baptiste Bastien Benjamin Camille Clement Corentin Damien Dylan Enzo Etienne Fabien Florian
Gabriel Gaetan Guillaume Hugo Jeremy Jordan Julien Kevin Leo Loic Louis Lucas Mathieu Mathis Maxime Nathan Nicolas Noah Olivier Paul
Pierre Quentin Raphael Remi Romain Sacha Samuel Simon Thibault Thomas Tom Valentin Victor Vincent Yanis Yann Aurelien Benoit Cedric
Jules Matteo Robin Tristan""".split(),
    "last": """Andre Arnaud Aubert Barbier Baron Bertin Bertrand Blanc Blanchard Bonnet Boucher Bourgeois Brun Carpentier Caron Charpentier
Chevalier Clement Colin Collet Dumas Dumont Dupuis Durand Fabre Faure Fleury Fontaine Fournier Gaillard Garnier Gauthier Gerard Girard
Guerin Guillaume Henry Hubert Jacob Joly Lacroix Lambert Laurent Leclerc Lefevre Legrand Lemaire Leroux Leroy Lucas Marchand Martin
Masson Mathieu Mercier Meunier Michel Moreau Morel Muller Nicolas Noel Perrin Petit Picard Renard Renaud Rey Richard Robin Roche Roger
Rousseau Roussel Roux Simon Vidal Vincent Bailly Besson Chauvin Delorme Gilbert Huet Marechal Olivier Poulain Riviere Tessier""".split(),
    "skin": [35, 38, 14, 7, 4, 2],
    "hair": {"Brown": 40, "Dark brown": 30, "Black": 18, "Blond": 10, "Light brown": 2},
}

C["portuguese"] = {
    "first": "Andre Bruno Diogo Duarte Goncalo Joao Nuno Pedro Rafael Ricardo Rui Tiago Vitor Hugo Fabio Miguel Sergio Tomas Rodrigo Francisco".split(),
    "last": "Almeida Baptista Cardoso Carvalho Correia Costa Ferreira Gomes Lopes Machado Marques Mendes Moreira Nogueira Pinto Rocha Sousa Teixeira Vieira Pereira Antunes Fonseca".split(),
    "skin": [20, 40, 25, 10, 3, 2],
    "hair": {"Dark brown": 50, "Black": 35, "Brown": 15},
}

C["brazilian"] = {
    "first": """Gabriel Lucas Matheus Guilherme Rafael Felipe Bruno Thiago Vinicius Caio Igor Leandro Rodrigo Diego Gustavo Murilo Wesley
Everton Douglas Anderson Jefferson Wellington Renan Luan Marcos Danilo Henrique Joao Pedro Arthur""".split(),
    "last": """Silva Santos Oliveira Souza Lima Pereira Ferreira Alves Ribeiro Carvalho Gomes Martins Araujo Barbosa Rocha Dias Nascimento Moreira
Cardoso Teixeira Correia Mendes Freitas Monteiro Vieira Batista Cavalcanti Moura Campos Pinheiro""".split(),
    "skin": [10, 25, 25, 20, 13, 7],
    "hair": {"Black": 55, "Dark brown": 35, "Brown": 10},
}

C["argentine"] = {
    "first": """Agustin Facundo Franco Gonzalo Joaquin Juan Lautaro Leandro Lucas Matias Maximiliano Nahuel Nicolas Santiago Tomas Valentin
Ezequiel Federico Emiliano Ignacio Thiago Bruno Mauro Rodrigo Cristian Gaston""".split(),
    "last": """Acosta Benitez Cabrera Correa Dominguez Farias Gimenez Godoy Herrera Juarez Ledesma Luna Medina Molina Ojeda Paz Ponce
Quiroga Rios Rojas Romero Sosa Suarez Toledo Vazquez Villalba Zarate Aguirre Barrios Coronel""".split(),
    "skin": [30, 45, 17, 5, 2, 1],
    "hair": {"Dark brown": 50, "Black": 35, "Brown": 15},
}

C["balkan"] = {
    "first": "Luka Marko Ivan Nikola Stefan Filip Josip Mateo Ante Dario Milan Dusan Nemanja Uros Vladimir Lazar Petar Bojan Aleksandar Mihailo".split(),
    "last": """Babic Bozic Juric Kovacevic Knezevic Markovic Pavlovic Petrovic Jovanovic Nikolic Ilic Stojanovic Popovic Simic Lukic Vukovic
Tomic Radic Maric Peric Kovac Grgic Matic Savic""".split(),
    "skin": [50, 40, 7, 1, 1, 1],
    "hair": {"Dark brown": 45, "Brown": 35, "Black": 15, "Light brown": 5},
}

C["west_african"] = {
    "first": """Moussa Ibrahima Cheikh Mamadou Abdoulaye Ousmane Pape Lamine Seydou Modibo Yacouba Souleymane Adama Bakary Kalidou Salif
Franck Serge Wilfried Junior Christian Jean Eric Patrick Emmanuel Samuel Joel Arnaud""".split(),
    "last": """Ba Badji Camara Cisse Coulibaly Diakite Diallo Diarra Diop Doumbia Fofana Gueye Kante Keita Kone Konate Mbaye Ndiaye Niang Sangare
Sarr Seck Sidibe Sow Traore Toure Bamba Kouame Yao Kouassi Gnagnon Mbarga Ekambi Nkoulou""".split(),
    "skin": [0, 0, 2, 12, 44, 42],
    "hair": {"Black": 100},
}

C["north_african"] = {
    "first": "Karim Mehdi Yacine Riyad Sofiane Nabil Ilyes Amine Bilal Hakim Youssef Achraf Hamza Ismael Anis Rayan Ayoub Walid Zakaria Samir Farid Nassim".split(),
    "last": """Benali Bensaid Boudjema Brahimi Haddad Hamdani Kaddour Khelifi Mansouri Mebarki Meziani Rahmani Saadi Slimani Taleb Ziani
Amrani Belkacem Chaouch Djebbar El Idrissi Bennani Tazi Lahlou Ouali""".split(),
    "skin": [12, 35, 35, 13, 4, 1],
    "hair": {"Black": 60, "Dark brown": 38, "Brown": 2},
}

C["turkish"] = {
    "first": "Emre Mert Burak Can Kerem Ozan Serkan Yusuf Enes Furkan Hakan Onur Baris Cem Arda Kaan Deniz Eren Tolga Volkan".split(),
    "last": "Yilmaz Kaya Demir Sahin Celik Yildiz Yildirim Ozturk Aydin Ozdemir Arslan Dogan Kilic Aslan Cetin Kara Koc Kurt Ozkan Simsek Polat Erdem".split(),
    "skin": [15, 40, 33, 9, 2, 1],
    "hair": {"Black": 55, "Dark brown": 42, "Brown": 3},
}

C["dutch"] = {
    "first": "Bram Daan Jesper Joost Lars Luuk Milan Niels Ruben Sem Stijn Thijs Wout Jelle Rik Sven Tim Koen Bas Mats".split(),
    "last": "Bakker Bosman de Boer de Graaf de Wit van Dam van den Berg van der Linden Hendriks Jansen Kuipers Meijer Mulder Postma Smit Visser Vos Wouters".split(),
    "skin": [45, 35, 8, 6, 4, 2],
    "hair": {"Blond": 35, "Brown": 35, "Light brown": 20, "Dark brown": 10},
}

C["polish"] = {
    "first": "Bartosz Damian Dawid Filip Jakub Kacper Kamil Krystian Lukasz Mateusz Michal Pawel Piotr Szymon Tomasz Wojciech Patryk Marcin".split(),
    "last": "Adamczyk Baran Gorski Jablonski Kaczmarek Kowalczyk Krawczyk Lis Majewski Michalski Nowicki Pawlak Sikora Sobczak Wieczorek Wojcik Zalewski Zielinski Mazur".split(),
    "skin": [55, 38, 4, 1, 1, 1],
    "hair": {"Brown": 40, "Light brown": 25, "Blond": 25, "Dark brown": 10},
}

C["nordic"] = {
    "first": "Anders Erik Fredrik Henrik Jonas Kasper Magnus Mikkel Nils Oskar Rasmus Sander Sindre Tobias Viktor Emil Mathias Jesper".split(),
    "last": "Aasgaard Berg Dahl Hagen Halvorsen Holm Johansen Lund Lindqvist Moen Nygaard Pedersen Rasmussen Solberg Strand Vik Andersson Bergstrom Nyberg".split(),
    "skin": [65, 28, 3, 2, 1, 1],
    "hair": {"Blond": 45, "Light brown": 30, "Brown": 20, "Ginger": 5},
}

C["english"] = {
    "first": "Jack Harry George Oliver Charlie Thomas James William Joe Sam Ben Daniel Luke Ryan Callum Lewis Josh Jordan Adam Liam Tom Alfie".split(),
    "last": "Ashworth Barlow Bentley Birch Bramwell Brook Burton Carver Chadwick Clayton Cooke Crossley Dalton Denton Dixon Eastwood Fletcher Fowler Hartley Holden".split(),
    "skin": [40, 35, 12, 6, 4, 3],
    "hair": {"Brown": 40, "Dark brown": 25, "Blond": 15, "Black": 8, "Ginger": 7, "Light brown": 5},
}

C["caribbean_french"] = {
    "first_from": "french",
    "first_mix": 0.0,
    "last": "Alexis Bellance Calvaire Desire Edouard Elisabeth Fortune Jean-Baptiste Lafleur Lucien Marie-Rose Narcisse Placide Saint-Clair Theophile Victorin".split(),
    "skin": [0, 2, 10, 28, 38, 22],
    "hair": {"Black": 95, "Dark brown": 5},
}

# ---------------------------------------------------------------- added with the wider Europe packs
# "<culture>_home" pools are larger copies for a nation's own pack, so the
# older packs that borrow the short pools keep generating the same people.

C["scottish"] = {
    "first": """Callum Ross Scott Fraser Craig Euan Lewis Jamie Kyle Liam Ryan Connor Cameron Aidan Calum Dylan Kieran Lachlan Murray Alasdair
Iain Gregor Hamish Finlay Rory Stuart Graeme Grant Logan Blair Ewan Andrew Kenny Neil Darren Barry Gary Mark Steven Sean""".split(),
    "last": """MacDonald Campbell Stewart Robertson Thomson Anderson Reid Murray Taylor Clark Ross Paterson Young Mitchell Watson Morrison
Fraser Henderson Hamilton Gibson Grant Kerr Cameron McKenzie Duncan Graham Simpson Johnstone Hunter Sinclair MacLeod Ferguson Gordon
Hogg Kennedy McIntyre Munro Cunningham Boyle Docherty McGregor Lindsay Buchanan Galloway Laing Rennie Baird Crawford Drummond Kirk""".split(),
    "skin": [62, 30, 4, 2, 1, 1],
    "hair": {"Brown": 38, "Light brown": 22, "Ginger": 14, "Dark brown": 16, "Blond": 10},
}

C["czech"] = {
    "first": """Jakub Jan Tomas Lukas Ondrej Matej Adam Vojtech Filip David Petr Martin Michal Pavel Josef Jiri Marek Daniel Stepan Vaclav
Dominik Radek Roman Libor Milan Ales Zdenek Patrik Antonin Krystof Lubos Vit Jaroslav Stanislav Miroslav""".split(),
    "last": """Novak Svoboda Novotny Dvorak Cerny Prochazka Kucera Vesely Horak Nemec Pokorny Marek Pospisil Hajek Kral Jelinek Ruzicka Benes
Fiala Sedlacek Dolezal Zeman Kolar Navratil Cermak Urban Vanek Blazek Kriz Kovar Bartos Vlcek Polak Musil Kopecky Simek Konecny
Maly Holub Stastny Hruby Sykora Bures Kadlec Mares Lukas Sevcik""".split(),
    "skin": [62, 32, 3, 1, 1, 1],
    "hair": {"Brown": 40, "Light brown": 28, "Dark brown": 17, "Blond": 15},
}

C["slovak"] = {
    "first": """Marek Martin Peter Tomas Lukas Matus Jakub Michal Patrik Filip Samuel Adam Juraj Dominik Erik Jan Milan Lubomir Stefan Rastislav
Miroslav Dusan Igor Vladimir Branislav Roman Matej Simon Richard Andrej""".split(),
    "last": """Horvath Kovac Varga Toth Nagy Balaz Szabo Molnar Baranek Lukac Kral Hudak Polak Gajdos Sedlak Ruzicka Krajci Bartos Kollar
Mikula Oravec Hrncar Benko Cernak Durica Galik Janosik Kubik Lacko Pavlik Rusnak Simko Stefanik Urban Zeman""".split(),
    "skin": [60, 33, 4, 1, 1, 1],
    "hair": {"Brown": 42, "Light brown": 25, "Dark brown": 20, "Blond": 13},
}

C["greek"] = {
    "first": """Giorgos Dimitris Nikos Kostas Giannis Christos Panagiotis Vasilis Thanasis Michalis Stelios Alexandros Lefteris Sotiris Manolis
Antonis Spyros Petros Stavros Andreas Theodoros Konstantinos Ilias Apostolos Charalambos Marios Savvas Fotis Angelos Pavlos""".split(),
    "last": """Papadopoulos Pappas Georgiou Nikolaou Dimitriou Konstantinidis Papanikolaou Vasileiou Ioannou Christodoulou Karagiannis
Oikonomou Alexiou Athanasiou Antoniou Panagiotou Makris Theodorou Kyriakou Michailidis Papadakis Stavrou Lambrou Petridis Angelopoulos
Anastasiou Kostopoulos Economou Galanis Liakos Mavridis Nikolaidis Raptis Sideris Triantafyllou Tsoukalas Vlachos Zervas Kontos
Chatzis Demetriou Kyprianou Charalambous Savva Constantinou Panayiotou Christofi Michael Neophytou Hadjigeorgiou""".split(),
    "skin": [25, 50, 18, 5, 1, 1],
    "hair": {"Dark brown": 48, "Black": 35, "Brown": 15, "Light brown": 2},
}

C["hungarian"] = {
    "first": """Bence Mate Levente Adam David Daniel Balazs Gergo Zsolt Peter Laszlo Attila Tamas Krisztian Norbert Roland Akos Marton Barnabas
Dominik Gabor Istvan Janos Kristof Milan Richard Szabolcs Viktor Zoltan Botond""".split(),
    "last": """Nagy Kovacs Toth Szabo Horvath Varga Kiss Molnar Nemeth Farkas Balogh Papp Takacs Juhasz Lakatos Meszaros Olah Simon Racz Fekete
Szilagyi Torok Feher Balazs Gal Kis Szucs Kocsis Orsos Pinter Fodor Szalai Sipos Magyar Lukacs Gulyas Biro Kiraly Katona Laszlo""".split(),
    "skin": [55, 37, 5, 1, 1, 1],
    "hair": {"Brown": 40, "Dark brown": 28, "Light brown": 20, "Blond": 10, "Black": 2},
}

C["romanian"] = {
    "first": """Andrei Alexandru Mihai Stefan Ionut Florin Adrian Razvan Bogdan Cristian Gabriel Marius Ciprian Catalin Vlad Darius Denis Sorin
Daniel Cosmin Alin Robert Sergiu Ovidiu Valentin Tudor Radu Paul Lucian Rares""".split(),
    "last": """Popescu Ionescu Popa Pop Constantin Stan Dumitru Dima Stoica Gheorghe Matei Ciobanu Rusu Munteanu Moldovan Florea Mocanu Ene
Lungu Barbu Serban Ilie Neagu Toma Marin Tudor Cristea Nistor Dobre Iordache Sandu Voicu Marinescu Preda Oprea Diaconu Radu Badea""".split(),
    "skin": [35, 45, 14, 4, 1, 1],
    "hair": {"Dark brown": 48, "Brown": 28, "Black": 20, "Light brown": 4},
}

C["ukrainian"] = {
    "first": """Oleksandr Andriy Serhiy Dmytro Mykola Vitaliy Yevhen Artem Bohdan Taras Volodymyr Maksym Oleh Roman Ihor Denys Vladyslav Yuriy
Ruslan Pavlo Kyrylo Nazar Danylo Illia Mykhailo Vasyl Anatoliy Viktor Ivan Rostyslav""".split(),
    "last": """Kovalenko Bondarenko Tkachenko Kravchenko Shevchuk Boyko Melnyk Koval Oliynyk Shevchenko Polishchuk Lysenko Moroz Marchenko
Savchenko Rudenko Pavlenko Klymenko Petrenko Kuzmenko Ponomarenko Levchenko Hrytsenko Bilyk Danylyuk Holovko Ivanenko Kostenko
Lytvyn Moskalenko Nazarenko Ostapenko Romanenko Semenko Tymoshenko Vasylenko Yakovenko Zinchenko Hnatyuk Karpenko""".split(),
    "skin": [55, 38, 4, 1, 1, 1],
    "hair": {"Brown": 40, "Light brown": 25, "Dark brown": 22, "Blond": 13},
}

C["croatian"] = {
    "first": """Luka Ivan Marko Josip Ante Mateo Filip Karlo Dario Tomislav Domagoj Mario Marin Nikola Petar Antonio Duje Kristijan Lovro Bruno
Matej Toni Fran Roko Ivo Zvonimir Davor Mislav Hrvoje Tin""".split(),
    "last": """Horvat Kovacevic Babic Maric Juric Novak Kovacic Knezevic Vukovic Markovic Petrovic Matic Tomic Pavlovic Bozic Grgic Pavic Blazevic
Radic Peric Sostaric Vidovic Barisic Bilic Cosic Galic Jelic Lovric Mandic Mikulic Perkovic Rukavina Santic Tadic Vrdoljak Zebic Bartolic""".split(),
    "skin": [52, 40, 5, 1, 1, 1],
    "hair": {"Dark brown": 42, "Brown": 35, "Black": 13, "Light brown": 10},
}

C["serbian"] = {
    "first": """Nemanja Stefan Nikola Marko Milos Lazar Uros Aleksandar Dusan Filip Vladimir Bojan Petar Mihailo Ognjen Strahinja Veljko Djordje
Luka Andrija Vuk Igor Milan Dragan Zoran Srdjan Dejan Vukasin Jovan Mladen""".split(),
    "last": """Jovanovic Petrovic Nikolic Markovic Djordjevic Stojanovic Ilic Stankovic Pavlovic Milosevic Popovic Zivkovic Todorovic Kostic
Lazic Ristic Milenkovic Radovanovic Mitic Jankovic Tasic Obradovic Simic Vasic Djuric Krstic Lukic Vukovic Milovanovic Gajic Jevtic
Pantic Rakic Spasic Trajkovic Urosevic Veljkovic Zdravkovic""".split(),
    "skin": [50, 42, 5, 1, 1, 1],
    "hair": {"Dark brown": 45, "Brown": 32, "Black": 18, "Light brown": 5},
}

C["danish"] = {
    "first": """Mads Rasmus Frederik Mikkel Kasper Jonas Andreas Christian Mathias Emil Oliver Lucas Magnus Nikolaj Simon Thomas Jesper Anders
Jeppe Laurits Malthe Mikael Morten Nicklas Rune Soren Troels Viktor Asger Bjarke""".split(),
    "last": """Jensen Nielsen Hansen Pedersen Andersen Christensen Larsen Sorensen Rasmussen Jorgensen Petersen Madsen Kristensen Olsen
Thomsen Christiansen Poulsen Johansen Moller Mortensen Knudsen Jakobsen Mikkelsen Frederiksen Laursen Holm Schmidt Bach Dahl Lund
Kjaer Vestergaard Norgaard Bech Damgaard Overgaard""".split(),
    "skin": [66, 27, 3, 2, 1, 1],
    "hair": {"Blond": 40, "Light brown": 32, "Brown": 22, "Ginger": 6},
}

C["swedish"] = {
    "first": """Erik Lars Anders Johan Karl Oscar Viktor Gustav Axel Hugo Elias Filip Isak Ludvig Albin Linus Simon Jesper Marcus Joakim
Emil Alexander Sebastian Robin Mattias Pontus Rasmus Niklas Fredrik Henrik""".split(),
    "last": """Andersson Johansson Karlsson Nilsson Eriksson Larsson Olsson Persson Svensson Gustafsson Pettersson Jonsson Jansson Hansson
Bengtsson Lindberg Lindqvist Lindgren Berg Axelsson Lundgren Lundberg Mattsson Berglund Fredriksson Sandberg Henriksson Forsberg
Sjoberg Wallin Engstrom Danielsson Hakansson Lindholm Nystrom Holmberg Bjork Ekstrom""".split(),
    "skin": [64, 28, 4, 2, 1, 1],
    "hair": {"Blond": 42, "Light brown": 32, "Brown": 20, "Ginger": 6},
}

C["norwegian"] = {
    "first": """Ole Lars Kristian Martin Jonas Henrik Sander Andreas Magnus Even Sindre Eirik Fredrik Havard Jorgen Kristoffer Markus Mathias
Petter Stian Thomas Tobias Vegard Aksel Brage Eskil Halvard Mats Torbjorn Vetle""".split(),
    "last": """Hansen Johansen Olsen Larsen Andersen Pedersen Nilsen Kristiansen Jensen Karlsen Johnsen Pettersen Eriksen Berg Haugen Hagen
Johannessen Andreassen Jacobsen Dahl Jorgensen Halvorsen Henriksen Lund Solberg Moen Bakken Strand Aasen Brekke Eide Fjeld Haugland
Myhre Rustad Sandvik Skogen Stromsnes Tangen Vik""".split(),
    "skin": [66, 27, 3, 2, 1, 1],
    "hair": {"Blond": 44, "Light brown": 30, "Brown": 20, "Ginger": 6},
}

C["portuguese_home"] = dict(C["portuguese"])
C["portuguese_home"]["first"] = C["portuguese"]["first"] + """Afonso Martim Henrique Lourenco Salvador Rodrigo Guilherme Daniel Leonardo Simao
Vasco Filipe Joaquim Manuel Paulo Luis Jorge Carlos Marco Helder Nelson Ivo Renato Telmo""".split()
C["portuguese_home"]["last"] = C["portuguese"]["last"] + """Ribeiro Rodrigues Martins Fernandes Goncalves Santos Oliveira Silva Alves Barbosa Brito
Cunha Dias Esteves Faria Freitas Guerreiro Leite Lourenco Matos Monteiro Neves Paiva Ramos Reis Sa Simoes Tavares Valente Xavier""".split()
C["dutch_home"] = dict(C["dutch"])
C["dutch_home"]["first"] = C["dutch"]["first"] + """Thomas Lucas Finn Noah Jesse Jens Gijs Teun Stefan Joris Maarten Pieter Wouter Hidde Siem
Jasper Bart Dirk Kevin Robin Marco Dennis Youri Wessel""".split()
C["dutch_home"]["last"] = C["dutch"]["last"] + """de Jong Peters van Leeuwen de Vries Dekker Brouwer de Groot Vermeulen van Dijk Verhoeven
Willems Hoekstra Koster Prins Huisman Peeters Maes Jacobs Claes Goossens Wuyts Mertens Janssens Lambrechts Michiels Verbeke""".split()
C["turkish_home"] = dict(C["turkish"])
C["turkish_home"]["first"] = C["turkish"]["first"] + """Ahmet Mehmet Mustafa Ali Huseyin Murat Ibrahim Omer Halil Ismail Selim Taha Berk Umut Batuhan
Alper Caner Gokhan Ugur Sinan""".split()
C["turkish_home"]["last"] = C["turkish"]["last"] + """Acar Akin Aksoy Altun Bulut Cakir Duman Eren Gunes Keskin Kocak Korkmaz Oral Sari Tekin Tas
Toprak Uysal Yavuz Yuksel Zengin Bozkurt Ergun""".split()
C["polish_home"] = dict(C["polish"])
C["polish_home"]["first"] = C["polish"]["first"] + """Adam Antoni Bartlomiej Grzegorz Hubert Igor Jan Konrad Maciej Oskar Przemyslaw Rafal Sebastian
Wiktor Karol Dominik""".split()
C["polish_home"]["last"] = C["polish"]["last"] + """Nowak Kowalski Wisniewski Wozniak Kaminski Lewandowicz Dabrowski Kozlowski Jankowski Wojciechowski
Kwiatkowski Piotrowski Grabowski Pawlowski Michalak Krol Wieczorek Jakubowski Olszewski Stepien""".split()

HAIR_STYLES = [
    "Short crop", "Buzz cut", "Crew cut", "Side parting", "Quiff", "Curly top", "Twists", "Braids", "Locs", "Afro", "Fade",
    "Long tied back", "Shaved", "Messy fringe", "Man bun", "Slicked back",
]


def culture(key):
    c = dict(C[key])
    if "first" in c:
        c["first"] = sorted(set(c["first"]), key=c["first"].index)
    c["last"] = sorted(set(c["last"]), key=c["last"].index)
    return c
