/** The catalogue names an icon by a plain word; this draws it. */
const ICONS: Record<string, string> = {
  speech: "💬", spark: "✨", sofa: "🛋️", noise: "📣", leaf: "🍃", knees: "🦵", down: "📉", brain: "🧠",
  bolt: "⚡", zap: "⚡", wind: "🌬️", whistle: "🔔", weight: "🏋️", wave: "🌊", trophy: "🏆", target: "🎯",
  sunset: "🌅", sun: "☀️", storm: "⛈️", split: "💔", snow: "❄️", smile: "😊", skull: "💀", shield: "🛡️",
  shake: "🤝", seed: "🌱", ring: "💍", plane: "✈️", pin: "📍", pen: "✍️", palm: "🌴", note: "📝",
  moon: "🌙", medal: "🏅", link: "🔗", kettle: "🫖", house: "🏠", home: "🏟️", heart: "❤️", hands: "🙌",
  ghost: "👻", gauge: "⏱️", fog: "🌫️", flag: "🚩", fist: "✊", fire: "🔥", finger: "☝️", empty: "🫥",
  door: "🚪", dog: "🐕", cup: "🥤", crown: "👑", crack: "🫨", cloud: "☁️", cliff: "⛰️", castle: "🏰",
  card: "🟨", camera: "📸", boo: "👎", battery: "🪫", bandage: "🩹", ball: "⚽", baby: "👶", arrow: "🏹",
  armband: "©️", angry: "😠",
};

export function iconOf(word: string): string {
  return ICONS[word] ?? "•";
}
