import { useState } from "react";
import type { CareerHeader } from "../types";
import type { Tab } from "../screens/career/CareerScreen";

interface Stop {
  tab?: Tab;
  title: string;
  text: string;
}

/** The optional first-day tour: your assistant walks you round the screens. */
export default function Tour({ header, onTab, onDone }: { header: CareerHeader; onTab: (t: Tab) => void; onDone: () => void }) {
  const name = header.person_name?.split(/[ ,]/)[0] ?? "boss";
  const stops: Stop[] = [
    { tab: "home", title: `Morning, ${name}. Welcome to ${header.club}.`, text: "I'm your assistant. This is Home: where you are, today's diary, the next match, your inbox, open chats and the board's mood." },
    { tab: "inbox", title: "Your inbox", text: "Messages, decisions and deadlines all land here. Anything that needs your answer is at the top." },
    { tab: "contacts", title: "Contacts", text: "You can talk to anyone: face to face, by phone, through someone else or through the press. How you reach people matters." },
    { tab: "profile", title: "My Profile", text: "This is you: your background, reputation, how key people feel about you, your contract and your money." },
    header.seat.manager
      ? { tab: "squad", title: "Your squad", text: "Your players, their fitness, form and contracts. Tactics and Training are the next group down the menu." }
      : { tab: "club", title: "Club and money", text: "The finances, ticket prices and sponsors. As owner, the money is yours to spend, or to protect." },
    { tab: "board", title: "The board", text: `They expect a top-${header.expected_position} finish. Their objectives for the season are here.` },
    { title: "Moving the day on", text: "Press Continue (or Space) to step through the day: meetings, training, then the match. The menu keeps everyday screens in view and the rest under More in each group; press Ctrl+K to jump to any screen by name, and pin your favourites to the top. Ask me anything with Ctrl+J. Good luck!" },
  ];
  const [i, setI] = useState(0);
  const stop = stops[i];
  const go = (n: number) => {
    const s = stops[n];
    setI(n);
    if (s.tab) onTab(s.tab);
  };
  return (
    <div className="tour-card" role="dialog" aria-label="First-day tour">
      <div className="small muted">
        Tour · {i + 1} of {stops.length}
      </div>
      <h3>{stop.title}</h3>
      <p>{stop.text}</p>
      <div className="row spread">
        <button className="link small" onClick={onDone}>
          End tour
        </button>
        <span className="row tight">
          {i > 0 && (
            <button className="secondary small" onClick={() => go(i - 1)}>
              Back
            </button>
          )}
          {i < stops.length - 1 ? (
            <button className="small" onClick={() => go(i + 1)}>
              Next
            </button>
          ) : (
            <button className="small" onClick={onDone}>
              Finish
            </button>
          )}
        </span>
      </div>
    </div>
  );
}
