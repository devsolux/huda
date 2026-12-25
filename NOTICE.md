# Attribution and source provenance

The optional `code-adapter` contains Tree-sitter parser code and embedded parser tests adapted from `src/parser/` of [code-graph-mcp](https://github.com/sdsrss/code-graph-mcp) (the supplied code-index input) into `src/acquisition/code/parser/`, plus syntax constants extracted from its `src/domain.rs` into adapter-local `semantics.rs`. Import paths changed; parser results are not trusted universal relations. Explicit parser size/time limits replace the old code-index environment variables. The adapter conservatively publishes syntactic definition membership only. Retaining these technical parsers is intentional, in accordance with the supplied plan; no resolver, index or application runtime from that input is shipped.

code-graph-mcp is released under the MIT License. Its notice and terms apply to the adapted code:

```text
MIT License

Copyright (c) 2026 sdsrss

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

The application icon artwork, `assets/icons/source.png`, was generated with Higgsfield (GPT Image 2.5). `assets/icons/manifest.json` records the job and prompt.

The Linux desktop contains the font Noto Sans Arabic 2.012, `assets/fonts/NotoSansArabic.ttf`, unchanged, with SHA-256 `63111b5b2e074dd48cc67692e0a2726d86ee94c1c37fe8598257b7b4e87e869e`. It is under the SIL Open Font License 1.1, in `assets/fonts/NotoSansArabic-OFL.txt`, which the AppImage carries as `usr/share/doc/huda/NotoSansArabic-OFL.txt`. On macOS and Windows the desktop uses the system's Arabic font.

Third-party dependencies are pinned by the committed `Cargo.lock`. This notice is not a completed dependency-license audit or generated SBOM.
