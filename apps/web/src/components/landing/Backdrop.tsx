/** Decorative hero backdrop: masked grid, soft gradient mesh, a slow light sweep and film grain. */
export function Backdrop() {
  return (
    <div aria-hidden="true" className="pointer-events-none absolute inset-0 overflow-hidden">
      <div className="absolute inset-0 bg-grid [mask-image:radial-gradient(ellipse_70%_60%_at_50%_0%,#000_30%,transparent_75%)]" />
      <div className="absolute left-1/2 top-[-280px] h-[640px] w-[1100px] -translate-x-1/2 rounded-full bg-[radial-gradient(closest-side,rgb(124_220_255/0.16),transparent)] blur-2xl" />
      <div className="absolute left-[8%] top-[120px] h-[380px] w-[520px] rounded-full bg-[radial-gradient(closest-side,rgb(63_120_242/0.12),transparent)] blur-3xl" />
      <div className="absolute right-[6%] top-[60px] h-[360px] w-[460px] rounded-full bg-[radial-gradient(closest-side,rgb(62_207_190/0.08),transparent)] blur-3xl" />
      <div className="absolute inset-y-0 left-0 w-[40%] animate-sweep bg-[linear-gradient(90deg,transparent,rgb(255_255_255/0.035),transparent)]" />
      <div className="absolute inset-0 opacity-[0.22] mix-blend-overlay [background-image:url('data:image/svg+xml;utf8,<svg xmlns=%22http://www.w3.org/2000/svg%22 width=%22160%22 height=%22160%22><filter id=%22n%22><feTurbulence type=%22fractalNoise%22 baseFrequency=%220.9%22 numOctaves=%222%22 stitchTiles=%22stitch%22/></filter><rect width=%22100%25%22 height=%22100%25%22 filter=%22url(%23n)%22 opacity=%220.5%22/></svg>')]" />
      <div className="absolute inset-x-0 bottom-0 h-40 bg-gradient-to-b from-transparent to-bg" />
    </div>
  );
}
