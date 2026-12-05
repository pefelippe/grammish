import type { ReactNode } from "react";

export type BadgeTone = "brand" | "neutral" | "grammar" | "spelling";

/** A full-panel message: icon, title, body and an optional action. */
export function Centered({ icon, tone, title, body, action }: {
  icon: ReactNode;
  tone: BadgeTone;
  title: string;
  body: string;
  action?: ReactNode;
}) {
  return (
    <div className="screen">
      <div className="body center-col">
        <span className={`badge-icon ${tone}`}>{icon}</span>
        <h1 className="display">{title}</h1>
        <p className="lead">{body}</p>
        {action}
      </div>
    </div>
  );
}
