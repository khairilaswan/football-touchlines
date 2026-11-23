import Modal from "../ui/Modal";
import { GENERAL_KEYS, GO_KEYS, INBOX_KEYS } from "./keys";
import "./shortcuts.css";

/** The list of keyboard shortcuts (the ? key). */
export default function ShortcutsHelp({ onClose, labels }: { onClose: () => void; labels: Record<string, string> }) {
  const screens = GO_KEYS.filter(([, tab]) => labels[tab]);
  return (
    <Modal title="Keyboard shortcuts" onClose={onClose} size="wide">
      <div className="keys-grid">
        <section>
          <h3>Anywhere</h3>
          <dl className="keys-list">
            {GENERAL_KEYS.map(([k, what]) => (
              <div key={k}>
                <dt>
                  <kbd>{k}</kbd>
                </dt>
                <dd>{what}</dd>
              </div>
            ))}
          </dl>
          <h3>In the inbox</h3>
          <dl className="keys-list">
            {INBOX_KEYS.map(([k, what]) => (
              <div key={k}>
                <dt>
                  <kbd>{k}</kbd>
                </dt>
                <dd>{what}</dd>
              </div>
            ))}
          </dl>
        </section>
        <section>
          <h3>Go to a screen: G, then</h3>
          <dl className="keys-list">
            {screens.map(([k, tab]) => (
              <div key={k}>
                <dt>
                  <kbd>G</kbd> <kbd>{k.toUpperCase()}</kbd>
                </dt>
                <dd>{labels[tab]}</dd>
              </div>
            ))}
          </dl>
        </section>
      </div>
      <p className="muted small">Keys are ignored while you type in a text box. Your mouse's back and forward buttons work like Alt+← and Alt+→.</p>
    </Modal>
  );
}
