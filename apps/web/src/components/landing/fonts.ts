import { Archivo } from "next/font/google";

/**
 * Landing typography: Archivo (SIL Open Font License), self-hosted by next/font at build time.
 * The variable width axis gives the condensed display headings; body text uses normal width.
 */
export const archivo = Archivo({
  subsets: ["latin"],
  axes: ["wdth"],
  variable: "--font-archivo",
  display: "swap",
});
