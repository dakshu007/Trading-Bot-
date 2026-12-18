import { SectionHeader } from "@/components/ui/SectionHeader";
import { HeroTerminal } from "./HeroTerminal";
import { Reveal } from "./Reveal";

export function Demo() {
  return (
    <section id="demo" aria-labelledby="demo-title" className="relative mx-auto max-w-[1200px] px-5 py-24 sm:px-8 sm:py-32">
      <Reveal>
        <SectionHeader
          id="demo-title"
          eyebrow="Watch it work"
          title="One idea, from sentence to session."
          description="A scripted replay on synthetic data: the prompt becomes rules, each event is evaluated, the risk engine reserves or blocks, and every fill pays fees and delay."
        />
      </Reveal>
      <Reveal className="mt-12">
        <HeroTerminal />
      </Reveal>
    </section>
  );
}
