<p align="center">
  <img src="apps/desktop/app-icon.png" width="96" alt="Grammish">
</p>

<h1 align="center">Grammish</h1>

<p align="center">
  Spelling and grammar fixes in any app, for English and Brazilian Portuguese.<br>
  The AI runs on your computer. Your text never leaves it.
</p>

<p align="center">
  <a href="https://github.com/pefelippe/grammish/releases/latest/download/Grammish-Setup-x64.exe"><b>Download for Windows</b></a>
  ·
  <a href="https://github.com/pefelippe/grammish/releases">All releases</a>
</p>

<!-- Demo: docs/media/demo.gif, typing in Discord or Notepad, the underline, then Accept.
<p align="center"><img src="docs/media/demo.gif" width="720" alt="Grammish fixing a sentence as you type"></p>
-->

## What it does

- **Works where you type:** Discord, Slack, Notepad, your browser. Mistakes get an underline, and one click fixes them.
- **Private:** the model runs on your computer and works offline. Nothing you type is sent anywhere, unless you choose to use a cloud key.
- **Two languages:** English and Brazilian Portuguese, detected on its own.
- **Review or translate a selection:** select text and pick Review to rewrite it in your tone, or Translate to write it in the other language, as a native would.
- **Write by speaking (Windows):** hold Ctrl+Shift+Space in a text field, speak and let go. The text comes in clean and punctuated, without the "um"s, in your tone, and in English if you ask. It uses the same speech model as meeting notes, on your computer.
- **Stays out of the way:** it lives in the tray. Ctrl+Alt+G pauses it, and you can turn it off for any app.
- **Learns your words:** add a word to your dictionary, or dismiss a fix three times, and it stops coming back.
- **Meeting notes (Windows):** open the Meetings tab in the panel, connect your Obsidian vault and turn it on. Then Grammish listens to your calls in Zoom, Meet, Teams and other apps. It shows live captions and saves bullet-point notes in your Obsidian vault, under `Meeting Notes/<day>/`. It can also suggest an answer when someone asks you something. The audio is transcribed on your computer and never saved.

<!-- Screenshots: docs/media/popover.png (a suggestion open) and docs/media/panel.png (the main panel).
<p align="center">
  <img src="docs/media/popover.png" width="420" alt="A suggestion with Accept and Why?">
  <img src="docs/media/panel.png" width="320" alt="The Grammish panel">
</p>
-->

## Install

1. Download [Grammish-Setup-x64.exe](https://github.com/pefelippe/grammish/releases/latest/download/Grammish-Setup-x64.exe) and run it.
2. Windows may say it protected your PC, because the installer isn't signed yet. Click **More info**, then **Run anyway**.
3. On first run, Grammish downloads its model once (1.3 to 2.5 GB, depending on your RAM).

Then just type. Grammish updates itself.

Prefer a cloud model? Paste your own Claude, OpenAI or Gemini key in settings.

## Good to know

- Some apps hide their text from Windows. If nothing gets underlined in Chrome or Edge, turn on `chrome://accessibility`.
- Computers with less than 12 GB of RAM get a smaller model, which misses more in Portuguese.
- macOS isn't ready yet.

## For developers

How it works, building from source, tests and the eval: [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

Open source under the [MIT](LICENSE) license. llama.cpp (MIT), the Qwen3 models (Apache-2.0) and the dictionaries keep their own licenses.
