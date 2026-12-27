# Desktop design

The desktop's design contract. Guideline references are to Apple's Human Interface Guidelines, as
pinned in the `apple-design-review` skill of `devsolux/skills` at revision `1ebe370`, cited as
`page.md › Heading`. Anything without a citation is a judgment. The rules shape macOS first; the
same layout runs on Windows and Linux without their window treatment.

## Contract

| | |
|---|---|
| **User and job** | One person keeping a private knowledge space: inspecting relations, asking, and deciding what connects to it |
| **First read** | The current area and its object. Relation Space shows relations, not a JSON document |
| **Primary action** | At most one filled button per area: Initialize Profile until set up (Restore Access when a credential is lost or refused), then Explore Relations, Ask Huda or Run Operation. A list of clients has none, because no client comes first; its sheet has one |
| **Density** | Balanced: macOS 13 pt body and 28 pt controls (`typography.md`, `accessibility.md`) |
| **Interaction model** | Sidebar and detail (`sidebars.md`), grouped rows, sheets for one short task (`sheets.md › Desktop`) |
| **Narrow windows** | Below 760 pt the sidebar keeps only its icons, as `sidebars.md › Desktop` suggests. In a wider window a person collapses it with its button or Control-Command-S |
| **Signature** | The amber crossbar of the icon joins the parties of a relation, and marks where you are |
| **Forbidden defaults** | Imitation glass, gradients, card grids, emoji icons, an appearance switch |

The sidebar and grouped forms are deliberately familiar: `branding.md` keeps navigation and
controls standard and puts identity in color, content and a few defining moments. The crossbar is
that moment. It carries meaning, so a negated relation has a broken bar and every relation states
its modality, publication status and staleness in words. A planned relation can never pass for a
fact.

## Layout

- **Header.** The title and one line about the area stand at the leading edge, and the area's own
  actions at the trailing edge with the primary one last. They stay in place while the content scrolls
  under them. When a title and its actions do not fit side by side, the actions go below.
- **Content** scrolls as one page, is never wider than 1040 pt, and follows the keyboard: a control
  that Tab reaches outside the window is scrolled into sight.
- **Result bar.** What the answer holds is at the leading edge; List, Graph and JSON are one segmented
  control beside Copy JSON at the trailing edge.
- **Nothing there yet.** An empty area shows its icon, says what will appear and, where one step leads
  there, names it. A profile that is not set up shows that step instead, in the middle of Relation
  Space.
- **Running an operation.** Editor, Sources and Integrations each keep their own operation, input and
  authorization; Sources and Integrations offer only the operations of their area. The row says whether
  the chosen one only reads or can change something. One that can change something needs an explicit
  authorization, which is used up by the next request from any area.
- **Asking.** The question, its language, the expansion and the button are one field. Command-Return
  asks, and an empty question cannot be sent.

## About window

About Huda is a window of its own and the only place that shows the version and its notes. It opens from
the application menu on macOS, also while the main window is hidden, and from the end of the sidebar on
Windows and Linux, which have no menu bar. Asking again brings the open window to the front as it is.

- **Product.** The app icon, the name, the version once, the release date as the changelog writes it, the
  description and the license.
- **What's New** is a surface exactly 450 pt high, with its padding and edge, whatever is in it. It alone
  scrolls. The heading and Close stay outside it, and the window never grows with the notes. Long addresses
  and code wrap. Only when the screen is too low for the whole window does the surface get lower, and it
  is 450 pt again on a higher one.
- **Notes** are those of the version that runs and of no other. They were bundled when the app was built
  (see [architecture](architecture.md)), so the window reads no file and contacts nothing. Without notes it
  says "No release notes available for this version." Links are plain words. The notes stay English in every
  language and run from left to right.

## Controls

`desktop/widgets.rs` draws them. A button is a capsule and shows rest, hover, press, focus and disabled
as five different looks. A press lasts until it is let go, so a slow press is still a press. The focus
ring follows the shape of what it surrounds. A pop-up button ends in two
chevrons and never grows with its longest entry; a switch widens its knob under a press.

Corners are concentric: 6 pt for an entry in a menu, 8 pt for a field or a party, 12 pt for a section
and 18 pt for a sheet.

## Tokens

`desktop/theme.rs` holds one semantic palette for each appearance, and nothing draws with a literal
color. Blue comes from the icon's field and amber from its crossbar. A test computes every text
pair, so a change that breaks contrast fails the build:

| Pair | Light | Dark | Needs |
|---|---|---|---|
| Body text on window | 15.59 | 15.63 | 4.5 |
| Secondary text on a control, its quietest surface | 6.05 | 5.49 | 4.5 |
| Tertiary text on the sidebar and on a section | 4.70 | 5.32 | 4.5 |
| Text on a pressed button | 10.98 | 6.80 | 4.5 |
| Text on a chosen segment | 16.83 | 5.48 | 4.5 |
| Primary button | 6.00 | 4.63 | 4.5 |
| Destructive button | 5.66 | 5.66 | 4.5 |
| Crossbar on surface | 3.97 | 8.13 | 3.0 |
| Crossbar on the selected area | 3.05 | 5.89 | 3.0 |

Type is the system face with the macOS styles: Large Title 26 for an area, Title 2 17 for a sheet or
an empty area, Headline and Body 13, and Subheadline 11.
SF is read at launch from the system with its text optical size, because its default is the
display cut. Windows uses Segoe UI. Linux keeps the bundled faces, because finding the system's
font needs a dependency this app does not otherwise have. Arabic is set in SF Arabic on macOS, in
Segoe UI on Windows and in the bundled Noto Sans Arabic on Linux.

Status is a glyph and a word as well as a color (`accessibility.md`). Only an observed tool call
earns a client the good tone.

## Graph

A relation answer can be read as a **List**, a **Graph** or **JSON**, and the choice stays for the
answers that follow. The graph is a second view of the same relations, never the only one: the
list holds them exactly, and **Show in List** goes to the selected relation there.

- **A relation is a node.** A relation joins any number of parties under named roles, so it is
  drawn as a small pill with the crossbar, joined to each party by a line. An entity appears once;
  a literal belongs to the one relation that holds it, so a shared value never looks like a link.
- **Meaning is in shape and word, not only color.** A negation has a broken crossbar, dashed lines
  and "Not" first in its label. A relation that is not plainly asserted has a dashed outline and
  says "Planned"; a proposed one says "Proposed" and is edged in the attention color; a stale one
  fades and says "Stale".
- **The same graph gets the same picture.** Nodes start where a hash of their ID puts them, never
  where a random draw does. Forces act on the gap between the edges of two nodes, so a line shows
  about the same length whatever the names at its ends. Most of a new graph is arranged before it
  is first drawn.
- **A graph grows in place.** Double-click an entity, or select it and choose **Expand**, to add
  its relations, read at the snapshot already shown. Only the new nodes and their neighbours move;
  everything already seen stays where it was. A dragged node stays where it is put until
  **Rearrange**.
- **Focus and context.** Selecting a node brings its relations and their parties forward, steps
  the rest back, and names the roles on its lines where a name has room and covers nothing.
  Fit and Rearrange stand in the corner of the canvas they act on.
  The inspector beside the canvas shows the selection, or under it in a window narrower than
  760 pt.
- **Bounds.** Up to 300 nodes are drawn; the rest is counted and stays in the list. **Fit** shows
  the whole graph, never above 100%, and the canvas zooms from 25% to 200%.

Every node is a control: Tab reaches each one in the order of the model, arrow keys move focus to
the nearest node in that direction, Return selects, and Escape clears the selection. A reader
hears an entity as "Project A, Project, 2 relations in this graph" and a relation with every party
and its role, negation first. The box a reader is given is the one on screen, whatever the pan and
zoom, and so is the focus ring.

## Languages

The interface speaks English, German, Turkish, Spanish of Spain, French and Modern Standard Arabic.

- **Which one.** A choice in Settings always wins. Automatic takes the first of the system's preferred
  languages that Huda has, whatever its region, and English when there is none. What was detected is
  shown ("Active now: …") but never saved as a choice.
- **Voice.** English is the source and the fallback. German says du, Turkish sen, Spanish tú and
  French vous. A test refuses the other form of address.
- **Messages.** `desktop/i18n/messages.rs` holds every sentence in English, and each JSON file beside
  it one language. A message is a whole sentence with named placeholders, and a counted one has every
  plural form its language needs. Numbers use the digits and separators of the person's region. A
  message that a file lacks reads in English, and nothing else changes. To add one, write it in
  `messages.rs` first; the tests then name the files that lack it.
- **What stays.** Names, identifiers, operation names, JSON and a person's own words are never
  translated. An error keeps its code; one without a translation gets a translated sentence for its
  kind, followed by the Core's English words. The relation types and roles that Huda defines are
  translated, and those of others are not.
- **Right to left.** In Arabic the sidebar, rows, menus, sheets and their buttons are mirrored, and
  each node of a graph starts from its right. The arrangement of a graph, the logo, JSON and paths are
  not mirrored. Each inserted value keeps its own direction, so a path cannot reorder the sentence
  around it, and a text field follows the first letter typed into it.
- **Changing it** changes the words and the direction of what is on screen, including an open sheet
  and the last answer, and keeps the area, everything entered and the focus.

## Keyboard

Command with 1 to 8 selects an area in sidebar order, Command-Comma opens Settings,
Control-Command-S collapses the sidebar, Command-Return asks the question in Ask Huda, and Escape
closes a sheet. Tab moves through every control in reading order, Space or Return activates the
one in focus, and one ring shows where focus is. A sheet keeps Tab inside it and opens with focus on Cancel, so a stray keypress never
makes a change a person has not read. A list of choices opens on the current one, the arrow keys move
through it, and the focus returns to its button after a choice.

The About window opens with the focus on its notes. The arrow keys, Page Up, Page Down, Home and End
scroll them, Tab goes on to Close, and Escape closes the window.

## Screen readers

eframe's AccessKit bridge is on: NSAccessibility on macOS, UI Automation on Windows and AT-SPI on
Linux. It stays idle until assistive technology asks, and it talks only to the local system.

What a reader receives is designed, not left to defaults:

- **Order.** A row is read as it is seen, text and then controls. Rows are built that way, which
  is why `row_with_trailing` measures its controls instead of building from the trailing edge.
- **Names.** Every control has one, and a list never repeats one: "Connect Cursor", "More for
  Cursor". Inputs are named, not left to their placeholder.
- **Structure.** Each area has one level 1 heading and titled sections below it. The sidebar is a
  navigation landmark that says where you are, and it keeps its names when it shrinks to icons.
- **Sheets** are modal dialogs named after their task, so nothing behind them is reached.
- **Release notes** are a region named What's New, with their headings, and are marked as English.
- **Language.** The window says which language and direction it has, so a reader picks the right voice.
- **Results announce themselves.** A problem interrupts and anything else waits its turn, because
  that line may be the only sign that something happened.
- **Meaning before detail.** A negated relation is read as "Not, Depends on" before its parties,
  because the broken crossbar that shows this at a glance cannot be heard.

`desktop/accessibility_tests.rs` reads the tree of the real app without a window, so losing any of
this fails the build. That proves what a reader is given, not how it sounds.

## Deliberate gaps

Each of these departs from a guideline, and is recorded rather than hidden.

| Gap | Guideline | Why, and what closes it |
|---|---|---|
| **Not yet heard with a real screen reader** | `accessibility.md` | The tree is tested, but VoiceOver, Narrator and Orca have not been run. Each needs a person listening: on macOS, Command-F5 starts VoiceOver |
| No Edit or Help menu | `designing-for-macos.md › Best practices`, every command in the menu bar | The menu bar has the application menu (About, Settings…, Hide, Quit), View (the eight areas, the sidebar and full screen) and Window (Minimize, Zoom, Close). An Edit menu needs testing with real key handling, because its commands could take keys from text fields |
| A collapsed sidebar is not remembered | Judgment | It lasts for the session, like Keep Running After Close. Remembering it needs a place for settings of the window |
| Settings is a sidebar area, not a Settings window | `settings.md › Desktop` | Moved off every screen first. A window needs the App menu above |
| No vibrancy | `materials.md` | The sidebar is opaque. A real material needs AppKit, and the guidelines prefer none to an imitation |
| The system accent color is not followed | `sidebars.md › Best practices` | eframe does not expose it. Huda's blue is used instead |
| Reduce Motion and Increase Contrast are not read | `accessibility.md` | eframe does not expose them. Motion is limited to 0.1 s, and surfaces are opaque |
| Graph lines may cross | Judgment | The force layout does not minimise crossings. Selecting a node brings its own lines forward; a layered layout for hierarchies such as "depends on" would be a second arrangement |
| Graph keyboard moves by position | `accessibility.md` | Arrow keys follow egui's spatial focus, not the lines of the graph. Each node's name says what it joins, and the list reads in order |
| Scroll bars stay at the right in Arabic | Judgment | egui draws them there only. The content keeps clear of them |
| A label with right-to-left text cannot be selected | Judgment | egui selects from left to right only. An Arabic answer is shown in a read-only field, where it can be selected and copied |
| Translations not yet read by native speakers | Judgment | Tests check that they are complete and keep one form of address, not how they read |
| Role order is alphabetical | Judgment | Roles are unordered in the data, so "Dependency, Dependent" can read backwards. Each role is labelled, so it is never wrong. A reading order would belong in the relation type registry |

## Verification

This layout was looked at in pictures, by rasterizing the app's own tessellated output without a
window on macOS arm64: every area, light and dark, the smallest window, a collapsed sidebar, an open
menu, a sheet, a pressed and a focused button, a running request, and Arabic, German and French. The
pictures use sample data that goes through the real view types, never a live Core answer. The two
pictures of the README are made the same way.

The tests drive the real interface without a window. They click nodes and controls through the tree a
reader is given, so a box in the wrong place fails them; they reach the last control of a low window
with Tab alone, hold a press for five seconds, and collapse the sidebar. No screen reader has been run,
and the graph has not been driven against a live Core or with a trackpad.

The languages were looked at in the same way, most of them before this layout. In Arabic these were
Relation Space as a list and a graph, Ask, Editor, Sources, MCP Clients and Settings, with a menu, a
sheet, mixed text and the narrow window; in each other language one or two areas. With this layout,
Arabic was looked at again in Relation Space, Settings and the narrow Editor, and German and French in
one area each. `desktop/language_tests.rs` reads every area in all six,
in the default and the smallest window. The tests ran on macOS and Linux, both arm64. The code for
Windows was only type-checked. Nobody has yet looked at Arabic in Segoe UI or at the native menus in
another language.

The About window was opened as a real window on macOS arm64, in a debug build outside the source tree
with an empty profile, once with the network and the source folder blocked: in German and dark, in Arabic and light, asked for twice, closed and opened again,
opened while the main window was hidden, and with the interface enlarged until the screen was too low. A
temporary hook opened it and pressed its keys, so its menu entry was not clicked and no physical key was
pressed. `desktop/about_tests.rs` drives the same window without a screen, with keys and a wheel. Nobody
has looked at it on Windows or Linux.
