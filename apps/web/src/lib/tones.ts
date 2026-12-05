export type Tone = "neutral" | "formal" | "casual";

export const TONES: { id: Tone; label: string; hint: string; example: string }[] = [
  { id: "neutral", label: "Neutral", hint: "Clear and plain. Tone is flagged only when something reads as rude.", example: "Can you send the invoice today?" },
  { id: "formal", label: "Formal", hint: "Professional and courteous, for clients and managers.", example: "Could you please send the invoice today?" },
  { id: "casual", label: "Casual", hint: "Friendly and relaxed, for teammates and chats.", example: "Hey, could you send the invoice today?" },
];
