import { SiteHeader } from "@/components/landing/SiteHeader";
import { AiChoice } from "@/components/landing/sections/AiChoice";
import { Faq } from "@/components/landing/sections/Faq";
import { Features } from "@/components/landing/sections/Features";
import { FinalCta } from "@/components/landing/sections/FinalCta";
import { Footer } from "@/components/landing/sections/Footer";
import { FreePlan } from "@/components/landing/sections/FreePlan";
import { Hero } from "@/components/landing/sections/Hero";
import { Privacy } from "@/components/landing/sections/Privacy";
import { Showcase } from "@/components/landing/sections/Showcase";

// Server Component: the sections are static HTML. Only the header, the
// download button and the tone demo are client components.
export default function Landing() {
  return (
    <div className="min-h-screen overflow-x-clip bg-canvas">
      <SiteHeader />
      <main>
        <Hero />
        <Features />
        <Showcase />
        <AiChoice />
        <FreePlan />
        <Privacy />
        <Faq />
        <FinalCta />
      </main>
      <Footer />
    </div>
  );
}
