import { cn } from "@/lib/cn";

export interface SectionHeaderProps {
  eyebrow?: string;
  title: React.ReactNode;
  description?: React.ReactNode;
  align?: "left" | "center";
  actions?: React.ReactNode;
  as?: "h1" | "h2" | "h3";
  className?: string;
  id?: string;
}

export function SectionHeader({
  eyebrow,
  title,
  description,
  align = "left",
  actions,
  as: Heading = "h2",
  className,
  id,
}: SectionHeaderProps) {
  const centered = align === "center";
  return (
    <div
      className={cn(
        "flex gap-4",
        centered ? "flex-col items-center text-center" : "flex-col sm:flex-row sm:items-end sm:justify-between",
        className,
      )}
    >
      <div className={cn("max-w-2xl", centered && "mx-auto")}>
        {eyebrow && (
          <p className="mb-3 font-mono text-[11px] font-medium uppercase tracking-[0.18em] text-accent">{eyebrow}</p>
        )}
        <Heading id={id} className="section-title text-balance text-2xl font-semibold tracking-tight text-fg sm:text-3xl">
          {title}
        </Heading>
        {description && <p className="mt-3 text-pretty text-[15px] leading-relaxed text-fg-muted">{description}</p>}
      </div>
      {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
    </div>
  );
}
