"""Materials that every ground can use. A ground adds or changes its own."""

SEATED = {"map": "seat_card", "rough": 0.48, "tile": 1.0}

COMMON = {
    "LED_Perimeter": {"map": "board", "rough": 0.25, "glow": "#101c30"},
    "Scoreboard_Screen": {"map": "board", "rough": 0.2, "glow": "#101c30"},
    "Aisle_Step": {"map": "aisle_steps", "rough": 0.85, "colour": "#f4efe2", "tile": 1.0},
    "Concrete_Step": {"map": "concrete", "rough": 0.9, "colour": "#a7a49d", "tile": 6.0},
    "Concrete_Light": {"map": "concrete", "rough": 0.85, "colour": "#d3d2cd", "tile": 6.0},
    "Concrete_Dark": {"map": "concrete", "rough": 0.9, "colour": "#6d6d70", "tile": 6.0},
    "Void": {"rough": 1.0, "colour": "#16171a"},
    "Steel_Grey": {"rough": 0.45, "metal": 0.35, "colour": "#8d959d"},
    "Steel_White": {"rough": 0.4, "metal": 0.1, "colour": "#e6e9ec"},
    "Steel_Dark": {"rough": 0.5, "metal": 0.4, "colour": "#3a3e44"},
    "Floodlight_Emissive": {"rough": 0.15, "colour": "#fffaf0", "glow": "#fffaf0"},
    "Glass_Exec_Box": {"map": "box_fronts", "rough": 0.14, "metal": 0.1, "glow": "#ffffff", "glow_map": "box_lights", "tile": (12.0, 2.6)},
    "Asphalt": {"map": "tarmac", "rough": 0.95, "colour": "#4b4c4f", "tile": 14.0},
    "Paving": {"map": "paving", "rough": 0.9, "colour": "#b9b2a6", "tile": 9.0},
    "Verge": {"map": "grass", "rough": 0.95, "colour": "#30652f", "tile": 9.0},
    "Grass_Park": {"map": "grass", "rough": 0.95, "colour": "#5c7a3c", "tile": 22.0},
    "Tree_Trunk": {"rough": 0.95, "colour": "#5a4735"},
    "Tree_Canopy": {"rough": 0.95, "colour": "#4c6a35"},
}
