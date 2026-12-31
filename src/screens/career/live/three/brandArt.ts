import { studioApi } from "../../../../studio/api";
import { crestSvg } from "../../../../studio/art";
import type { Target } from "../../../../studio/types";
import type { MatchBrand, MatchLogo, MatchVisuals, TeamSheet } from "../../../../types";
import type { Mark, Picture, TeamBrand } from "./brand";

type Sheet = Pick<TeamSheet, "club_id" | "kit">;
interface Branded {
  home: Sheet;
  away: Sheet;
  visuals?: Pick<MatchVisuals, "brands"> | null;
}

/** A match never waits longer than this for a crest or a logo. */
const PATIENCE = 4000;

async function decode(source: string): Promise<Picture> {
  const image = new Image();
  image.src = source;
  await image.decode();
  return image;
}

/** The studio's picture of a crest or a logo, without its background, or undefined when there is none. */
async function studioPicture(target: Target, slot: string) {
  const url = await studioApi.logo(target, slot);
  return url ? decode(url) : undefined;
}

/**
 * What both clubs show on their shirts and boards. Pictures come from the
 * image studio, so a match shows the same crest and logos as the flat screens.
 * A club without a studio crest gets its drawn one, and a company without a
 * logo its name. Undefined for matches recorded before brands were kept.
 */
export async function loadBrands(match: Branded, signal: AbortSignal): Promise<[TeamBrand, TeamBrand] | undefined> {
  const brands = match.visuals?.brands;
  if (!brands) return undefined;
  const pictures = new Map<string, Promise<Picture | undefined>>();
  const late = new Promise<undefined>((resolve) => {
    const timer = setTimeout(resolve, PATIENCE);
    signal.addEventListener("abort", () => (clearTimeout(timer), resolve(undefined)), { once: true });
  });
  function picture(key: string, load: () => Promise<Picture | undefined>) {
    let p = pictures.get(key);
    if (!p) {
      p = Promise.race([load().catch(() => undefined), late]);
      pictures.set(key, p);
    }
    return p;
  }
  const logo = async (company: MatchLogo | undefined): Promise<Mark | undefined> =>
    company && {
      name: company.name,
      colours: company.colours,
      picture: await picture("sponsor-" + company.id, () => studioPicture({ kind: "sponsor", id: company.id }, "logo")),
    };
  async function club(sheet: Sheet, brand: MatchBrand): Promise<TeamBrand> {
    const crest = picture("club-" + sheet.club_id, async () => {
      const own = await studioPicture({ kind: "club", id: sheet.club_id }, "crest").catch(() => undefined);
      return own ?? (sheet.kit && decode(crestSvg({ crest: sheet.kit.crest, code: brand.code, home: brand })));
    });
    const [maker, shirt, sleeve, training, naming, partner] = await Promise.all(
      [brand.maker, brand.shirt, brand.sleeve, brand.training, brand.naming, brand.partner].map(logo),
    );
    return { crest: await crest, maker, shirt, sleeve, training, naming, partner };
  }
  return Promise.all([club(match.home, brands[0]), club(match.away, brands[1])]);
}
