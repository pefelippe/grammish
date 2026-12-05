import { SiteHeader } from "@/components/landing/SiteHeader";
import { AppsStrip } from "@/components/landing/sections/AppsStrip";
import { ChooseAi } from "@/components/landing/sections/ChooseAi";
import { Faq } from "@/components/landing/sections/Faq";
import { FinalCta } from "@/components/landing/sections/FinalCta";
import { Footer } from "@/components/landing/sections/Footer";
import { Hero } from "@/components/landing/sections/Hero";
import { HowItWorks } from "@/components/landing/sections/HowItWorks";
import { OpenSource } from "@/components/landing/sections/OpenSource";
import { Privacy } from "@/components/landing/sections/Privacy";
import { Tones } from "@/components/landing/sections/Tones";
import { WhatItCatches } from "@/components/landing/sections/WhatItCatches";

// Server Component: the sections are static HTML. Only the header, the
// download button and the demos are client components.
export default function Landing() {
  return (
    <div className="min-h-screen overflow-x-clip bg-canvas">
      <SiteHeader />
      <Hero />
      <AppsStrip />
      <WhatItCatches />
      <HowItWorks />
      <Tones />
      <ChooseAi />
      <Privacy />
      <OpenSource />
      <Faq />
      <FinalCta />
      <Footer />
    </div>
  );
}
