import Link from "next/link";
import { forwardRef } from "react";
import { cn } from "@/lib/cn";

export type ButtonVariant = "primary" | "secondary" | "ghost" | "danger";
export type ButtonSize = "sm" | "md" | "lg";

const base =
  "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-lg font-medium transition-[background-color,box-shadow,color,transform] duration-150 select-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:pointer-events-none disabled:opacity-45 active:translate-y-px";

const variants: Record<ButtonVariant, string> = {
  primary:
    "bg-accent text-accent-fg shadow-[0_0_0_1px_color-mix(in_srgb,var(--color-accent)_50%,transparent),0_8px_24px_-8px_color-mix(in_srgb,var(--color-accent-strong)_55%,transparent)] hover:brightness-110",
  secondary: "bg-surface-2 text-fg shadow-[inset_0_0_0_1px_var(--color-line-strong)] hover:bg-surface-3",
  ghost: "text-fg-muted hover:text-fg hover:bg-white/[0.05]",
  danger:
    "bg-negative/90 text-white shadow-[0_0_0_1px_rgb(242_85_90/0.6)] hover:bg-negative focus-visible:outline-negative",
};

const sizes: Record<ButtonSize, string> = {
  sm: "h-8 px-3 text-[13px]",
  md: "h-10 px-4 text-sm",
  lg: "h-12 px-6 text-[15px]",
};

export function buttonClasses(variant: ButtonVariant = "primary", size: ButtonSize = "md", className?: string) {
  return cn(base, variants[variant], sizes[size], className);
}

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = "primary", size = "md", className, type = "button", ...props },
  ref,
) {
  return <button ref={ref} type={type} className={buttonClasses(variant, size, className)} {...props} />;
});

export interface ButtonLinkProps extends Omit<React.AnchorHTMLAttributes<HTMLAnchorElement>, "href"> {
  href: string;
  variant?: ButtonVariant;
  size?: ButtonSize;
}

/** A link styled as a button (uses next/link for internal routes). */
export function ButtonLink({ href, variant = "primary", size = "md", className, ...props }: ButtonLinkProps) {
  const classes = buttonClasses(variant, size, className);
  if (href.startsWith("#") || href.startsWith("http")) {
    return <a href={href} className={classes} {...props} />;
  }
  return <Link href={href} className={classes} {...props} />;
}
