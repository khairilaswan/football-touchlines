import Modal from "../ui/Modal";
import type { Report } from "./types";

/** What happened at a meeting the player was not at. */
export function MeetingReport({ report }: { report: Report }) {
  return (
    <div className="meeting-report">
      <dl className="report-facts">
        {report.held && (
          <>
            <dt>Chaired by</dt>
            <dd>
              {report.chair} <span className="muted">· {report.chair_role}</span>
            </dd>
          </>
        )}
        {report.present.length > 0 && (
          <>
            <dt>{report.held ? "Present" : "Turned up"}</dt>
            <dd>{report.present.length <= 8 ? report.present.join(", ") : `${report.present.slice(0, 8).join(", ")} and ${report.present.length - 8} more`}</dd>
          </>
        )}
        {report.topic && (
          <>
            <dt>On the agenda</dt>
            <dd>{report.topic}</dd>
          </>
        )}
      </dl>
      {report.points.length > 0 && (
        <>
          <h4>What was gone through</h4>
          <ul className="report-points">
            {report.points.map((p, i) => (
              <li key={i}>{p}</li>
            ))}
          </ul>
        </>
      )}
      {report.outcome && (
        <>
          <h4>Outcome</h4>
          <p>{report.outcome}</p>
        </>
      )}
      {report.effects.length > 0 && (
        <p className="report-effects small">
          {report.effects.map((e, i) => (
            <span key={i} className={`report-effect ${/[+]/.test(e) ? "up" : /-\d/.test(e) || /less/.test(e) ? "down" : ""}`}>
              {e}
            </span>
          ))}
        </p>
      )}
      {report.follow_up.length > 0 && (
        <div className="notice small">
          {report.follow_up.map((f, i) => (
            <p key={i}>{f}</p>
          ))}
        </div>
      )}
    </div>
  );
}

export function ReportDialog({ title, report, onClose }: { title: string; report: Report; onClose: () => void }) {
  return (
    <Modal title={title} onClose={onClose} footer={<button onClick={onClose}>OK</button>}>
      <MeetingReport report={report} />
      <p className="small muted">A copy is in your inbox. Past reports are under Home &gt; Your day &gt; Meetings.</p>
    </Modal>
  );
}
