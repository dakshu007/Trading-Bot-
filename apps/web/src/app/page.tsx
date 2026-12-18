import { LandingNav } from "@/components/landing/LandingNav";
import { Hero } from "@/components/landing/Hero";
import { TrustStrip } from "@/components/landing/TrustStrip";
import { Demo } from "@/components/landing/Demo";
import { archivo } from "@/components/landing/fonts";
import { HowItWorks } from "@/components/landing/HowItWorks";
import { ProductBento } from "@/components/landing/ProductBento";
import { Safety } from "@/components/landing/Safety";
import { Engine } from "@/components/landing/Engine";
import { ModelLab } from "@/components/landing/ModelLab";
import { FinalCta } from "@/components/landing/FinalCta";
import { Footer } from "@/components/landing/Footer";
import { RunLocally } from "@/components/landing/RunLocally";
import { STATIC_SITE } from "@/lib/site";

export default function LandingPage() {
  return (
    <div className={`theme-ember ${archivo.variable}`}>
      <a
        href="#main"
        className="sr-only focus:not-sr-only focus:fixed focus:left-3 focus:top-3 focus:z-[100] focus:rounded-md focus:bg-surface-3 focus:px-3 focus:py-2 focus:text-sm"
      >
        Skip to content
      </a>
      <LandingNav />
      <main id="main">
        <Hero />
        <TrustStrip />
        <Demo />
        <HowItWorks />
        <ProductBento />
        <Safety />
        <Engine />
        <ModelLab />
        {STATIC_SITE && <RunLocally />}
        <FinalCta />
      </main>
      <Footer />
    </div>
  );
}
