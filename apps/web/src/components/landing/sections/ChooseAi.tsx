import { ProviderPicker } from "../ProviderPicker";
import { Eyebrow, Heading, Lead, Section } from "../Section";

export function ChooseAi() {
  return (
    <Section id="ai" className="flex flex-wrap-reverse items-center gap-16 pt-[120px]">
      <ProviderPicker />
      <div className="min-w-0 flex-1 basis-[380px]">
        <Eyebrow>Choose your AI</Eyebrow>
        <Heading>Your AI, your call.</Heading>
        <Lead>
          Pick Claude, OpenAI or Gemini and the model you like. It runs on us at no cost, or you can bring your own API
          key if you prefer.
        </Lead>
      </div>
    </Section>
  );
}
