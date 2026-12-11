---
version: alpha
name: Grammish
description: Visual identity for Grammish, an AI writing assistant that checks your English as you type, in any app.
colors:
  ink: "#1C1C1C"
  ink-soft: "#1F243C"
  muted: "#707070"
  paper: "#FAFAFA"
  surface: "#FFFFFF"
  line: "#D8D8D8"
  primary: "#027E6F"
  primary-hover: "#016A5D"
  on-primary: "#FFFFFF"
  primary-tint: "#EAFAF9"
  spelling: "#EE1437"
  grammar: "#EE1437"
  clarity: "#4A6EDE"
  tone: "#5F47E5"
  headline: "#0E101A"
  attention: "#FFBE46"
  flagged-word: "#FFDAE5"
  clarity-highlight: "#D2E6FE"
typography:
  display:
    fontFamily: DM Sans
    fontSize: 3.5rem
    fontWeight: 700
    lineHeight: 1.05
    letterSpacing: -0.02em
  h2:
    fontFamily: DM Sans
    fontSize: 2.25rem
    fontWeight: 600
    lineHeight: 1.15
    letterSpacing: -0.01em
  h3:
    fontFamily: Inter
    fontSize: 1.125rem
    fontWeight: 600
    lineHeight: 1.4
  body-lg:
    fontFamily: Inter
    fontSize: 1.125rem
    fontWeight: 400
    lineHeight: 1.6
  body-md:
    fontFamily: Inter
    fontSize: 1rem
    fontWeight: 400
    lineHeight: 1.6
  label-caps:
    fontFamily: Inter
    fontSize: 0.6875rem
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: 0.08em
  mono:
    fontFamily: JetBrains Mono
    fontSize: 0.875rem
    fontWeight: 500
    lineHeight: 1.5
rounded:
  sm: 6px
  md: 10px
  lg: 16px
  full: 9999px
spacing:
  xs: 4px
  sm: 8px
  md: 16px
  lg: 24px
  xl: 40px
  section: 112px
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.h3}"
    rounded: "{rounded.md}"
    padding: 14px 22px
  button-primary-hover:
    backgroundColor: "{colors.primary-hover}"
    textColor: "{colors.on-primary}"
  button-secondary:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: 14px 22px
  card:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: 24px
  suggestion-card:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: 12px 14px
  eyebrow-pill:
    backgroundColor: "{colors.primary-tint}"
    textColor: "{colors.primary}"
    typography: "{typography.label-caps}"
    rounded: "{rounded.full}"
    padding: 6px 12px
---

## Overview

**Calm white surfaces, one teal action colour.** Grammish follows the direction of the leading writing assistants: quiet white pages, near-black text, a single deep teal (#027E6F) for the one thing to do on each screen, and category colours that tie an underline to its card. Grammish keeps its own name, mark and copy. The product is the hero: real-looking popovers and text with underlines. What sets it apart is said plainly everywhere: free for good, open source, and the AI is yours to pick (a private local model, Claude or Gemini).

## Colors

- **Headline (#0E101A) / Ink (#1C1C1C):** headings and strong text.
- **Ink soft (#1F243C):** body text. **Muted (#707070):** captions, hints, metadata (4.9:1 on white).
- **Canvas (#FFFFFF):** pages, cards and popovers. **Ground (#FAFAFA):** the app panel and banded sections.
- **Line (#D8D8D8):** card and field outlines. **Selected (#EBEBEB):** hover, segmented tracks.
- **Primary (#027E6F):** the only action colour: the main button, links, focus rings, the On dot. Hover #016A5D. **Primary tint (#EAFAF9):** secondary actions and words a rewrite added.
- **Category colours:** Correctness (spelling and grammar) #EE1437, clarity #4A6EDE, tone #5F47E5. Only for underlines, a card's kind label and the fill behind the flagged word (#FFDAE5, #D2E6FE). #EE1437 is 4.4:1 on white: fine for underlines, icons and bold labels, not for small body text.
- **Attention (#FFBE46):** states only (paused, a missing key), never an action.

## Typography

DM Sans 700 for headlines and big figures. Inter for all UI and body text. JetBrains Mono only for model names and keyboard shortcuts. Headlines are short and sentence case.

## Layout

The site: a 65px white header with a 1px rule, a centred hero (about 900px), content in a 1200px column. Feature cards sit four across with a tinted panel holding a piece of the product. Alternating rows put text beside a product mock. The app panel: white cards on Ground, one idea per card, nothing said twice.

## Elevation & Depth

Flat. White surfaces with a 1px Line border. Only what floats over other apps (popovers, the selection card) gets the soft shadow 0 18px 40px -18px rgba(22, 24, 29, 0.35).

## Shapes

On the site, buttons have 6px corners and cards 10px. In the app, buttons, chips and segmented controls are pills, and cards and popovers 14px. The mark: a 16/64-radius teal square with a white check over a wave.

## Motion & Micro-interaction

Restrained. Buttons darken in 120ms. Sections fade up once as they enter. Respect prefers-reduced-motion by showing the final state.

## Voice & Content Strategy

Plain, confident, short. Talk to the reader as "you". Say "free" without a catch: no plans, no trial, no account. Promise only what the product does today: Windows now, macOS next. No exclamation marks or AI hype. Explain privacy plainly.

## Components

- **Buttons:** one teal primary per section ("Download *it's free*"); outlined secondary beside it.
- **Suggestion popover:** the kind label in its category colour, the original struck through, the fix in teal bold, a teal Accept.
- **Selection card:** Review/Translate tabs and × on top, the result with added words marked in the middle, Replace, Copy and the tone at the foot. Only as tall as its result.
- **Cards:** white, 1px Line, 10px corners on the site.

## Do's and Don'ts

- Do keep one teal action per view; navigation and chrome stay black and grey.
- Do give every suggestion its category colour, matching its underline.
- Don't use teal for decoration or the category colours for anything but suggestions.
- Don't use another product's name, logo or copy.
- Don't claim macOS support, integrations or numbers the product doesn't have.
