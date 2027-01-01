# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2027-01-01

Huda is a private knowledge space on your own computer. It keeps what you know as facts that are
linked with each other, and it works offline.

Huda has not been qualified for security. Try it first with data that you can do without.

### Added

- **Linked facts.** A relation joins any number of parties, each in its role. It can be negated,
  planned, conditional or limited to a time, and it can name its evidence. Nothing is silently
  overwritten: when a source is withdrawn, what others stated stays, and so does the history.
- **You decide what counts.** What a source states waits for your review, unless you let that source
  publish without it. Until then the names that only this source gives stay hidden as well.
- **Explore and ask.** See your knowledge as a list, as a graph or as exact JSON. Ask a question, and the
  answer also says what is not known. Without a language model Huda understands simple questions in
  English.
- **Private by default.** Everything is in one folder on your computer. Huda scans no files and
  contacts no service until you set it up and allow it. Reading from Wikipedia and Wikidata and using
  a language model on your own computer are optional, and Huda downloads no model.
- **A limit for what is stored.** What is captured from sources may take 1 GiB for each user or program
  with access, unless you set another limit. Content that is captured again unchanged is stored once.
- **A native desktop app** with light and dark appearances, keyboard and screen-reader support, a tray
  menu and, if you want it, launch at login. It speaks English, German, Turkish, Spanish, French and
  Arabic. About Huda shows the version that runs and what is new in it, also offline.
- **For AI clients and scripts.** Huda is an MCP server for the AI clients on your computer, shows the
  real state of each one and connects it on macOS when you agree. The command line program `huda` is in
  every package, and a local REST interface can be switched on. Huda speaks MCP `2026-07-28` and, with
  clients that still open a connection the older way, also `2025-11-25`, `2025-06-18` and `2024-11-05`.
- **macOS 13 or newer, Windows and Linux** with glibc 2.39 or newer, each for Intel or AMD and for ARM.

### If you already have an older Huda

The version numbers start again at 1.0.0. An older Huda is not updated to this release, also when its
number is higher, for example 1.4.0. Remove it once, then install this one:

1. Quit Huda and the AI clients that use it. Then wait five minutes, until its background program has
   ended as well.
2. **macOS**: move `Huda.app` to the Trash. **Windows**: uninstall Huda in Settings, Apps, or delete the
   folder of the portable version. **Linux**: run `sudo apt remove huda`.
3. Install 1.0.0. On Windows and Linux, turn on launch at login again if you used it. On Linux, and
   after the portable version, connect your AI clients again as well.
4. Open Huda and choose Upgrade Profile, or run `huda upgrade`. It keeps a backup beside your data first.

Your knowledge stays. It is in a folder of its own, `.devsolux/huda` in your home folder or the one that
an older version created, and steps 1 to 3 do not touch it. An older Huda cannot open it after step 4; the
backup is for that.
