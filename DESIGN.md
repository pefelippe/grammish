---
version: alpha
name: Grammish
description: Visual identity for Grammish, an AI writing assistant that checks your English as you type, in any app.
colors:
  ink: "#16181D"
  ink-soft: "#4A4F5A"
  muted: "#6B7280"
  paper: "#FBFAF7"
  surface: "#FFFFFF"
  line: "#E7E4DD"
  primary: "#1D5FD6"
  primary-hover: "#174DB0"
  on-primary: "#FFFFFF"
  primary-tint: "#E8F0FD"
  spelling: "#C42A5E"
  grammar: "#C2510A"
  clarity: "#1D5FD6"
  tone: "#6741D9"
typography:
  display:
    fontFamily: Fraunces
    fontSize: 3.5rem
    fontWeight: 600
    lineHeight: 1.05
    letterSpacing: -0.02em
  h2:
    fontFamily: Fraunces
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

**Editorial clarity.** Grammish is about writing, so the page should feel like good typesetting: a warm paper background, deep ink text, a confident serif for headlines and a quiet sans for everything else. The product itself is the hero: a real-looking text field with wavy underlines and the suggestion panel next to it. One blue accent drives every action; four semantic colors exist only to mean "spelling", "grammar", "clarity" and "tone", exactly as in the desktop app.

## Colors

- **Ink (#16181D):** headlines and body text. Never pure black.
- **Ink soft (#4A4F5A) / Muted (#6B7280):** secondary text, captions, metadata.
- **Paper (#FBFAF7):** page background, warmer than white so white cards lift off it.
- **Surface (#FFFFFF) and Line (#E7E4DD):** cards, panels, hairline borders.
- **Primary (#1D5FD6):** the only interactive color: buttons, links, focus rings.
- **Suggestion colors:** spelling #C42A5E, grammar #C2510A, clarity #1D5FD6, tone #6741D9. Used only for wavy underlines and the dot and label of suggestion cards. Never for decoration.

## Typography

Fraunces (serif) for `display` and `h2` only: it carries the "writing" personality. Inter for all UI and body text. JetBrains Mono only for codes and keys (the device sign-in code, API key fragments). Headlines are short and sentence case.

## Layout

Max content width 1120px with 24px side padding. Sections are separated by 112px of vertical space. The hero is a two-column grid (copy left, product mock right) that stacks on mobile with the mock below the copy. Feature grids use 4 columns on desktop, 2 on tablet, 1 on mobile.

## Elevation & Depth

Mostly flat. Depth comes from white surfaces on paper plus a 1px Line border. The product mock alone gets a soft, wide shadow (0 30px 60px -20px rgba(29, 95, 214, 0.18)) so it reads as a floating window.

## Shapes

Rounded but not bubbly: 10px for buttons and inputs, 16px for cards and the product mock, full pills only for the eyebrow label and small badges.

## Motion & Micro-interaction

Restrained. Buttons darken in 120ms ease-out. In the hero mock, underlines and suggestion cards may fade and rise in sequence (320ms, settle curve), once, and never loop. Respect prefers-reduced-motion by showing the final state.

## Voice & Content Strategy

Plain, confident, short. Talk to the reader as "you". Promise only what the product does today: Windows now, macOS "coming soon". No exclamation marks, no "revolutionary", no AI hype. Explain privacy plainly (password fields are never read, one click pauses).

## Components

- **Buttons:** `button-primary` for the single main action per section (Download for Windows, Get started); `button-secondary` for alternatives.
- **Eyebrow pill:** `eyebrow-pill` above the hero headline.
- **Suggestion card:** `suggestion-card` with a small dot and a `label-caps` kind label in the suggestion color, "original → replacement" and a one-line explanation.
- **Cards:** `card` for features and steps.

## Do's and Don'ts

- Do show the product (text with underlines + suggestion panel) above the fold.
- Do keep one primary button per section.
- Don't use the suggestion colors for anything but suggestions.
- Don't use gradients, glassmorphism or stock illustrations.
- Don't claim macOS support, integrations or numbers the product doesn't have.
