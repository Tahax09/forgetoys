// SPDX-License-Identifier: MIT
// SettingsCard, SettingsGroup and Card layouts matching the upstream Settings page anatomy:
// 68px minimum card height, 2px card spacing, 32px group spacing, 1000px content width.
import type { ReactNode } from "react";
import { Icon } from "./controls";
import type { IconName } from "./icon-paths";

export function SettingsCard({
  id, icon, header, description, children, headerId,
}: {
  id?: string;
  icon?: IconName;
  header: ReactNode;
  description?: ReactNode;
  children?: ReactNode;
  headerId?: string;
}) {
  return (
    <div className="card" id={id} tabIndex={id ? -1 : undefined}>
      {icon && <Icon name={icon} className="icon card-icon" />}
      <div className="card-text">
        <p className="card-header" id={headerId}>{header}</p>
        {description && <p className="card-description">{description}</p>}
      </div>
      {children && <div className="card-action">{children}</div>}
    </div>
  );
}

export function SettingsGroup({ header, action, children }: { header?: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="group" aria-label={header}>
      {header && (action
        ? <div className="group-header-row"><h2 className="group-header">{header}</h2>{action}</div>
        : <h2 className="group-header">{header}</h2>)}
      <div className="group-cards">{children}</div>
    </section>
  );
}

export function Panel({ title, action, children }: { title: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="panel" aria-label={title}>
      <div className="panel-head"><h2>{title}</h2>{action}</div>
      {children}
    </section>
  );
}
