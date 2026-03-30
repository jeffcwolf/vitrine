# REFACTOR-EVIDENCE.md — Session 16

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-types/src/lib.rs` (MetadataSection,
MetadataEntry structs, SetMetadata and SetMetadataVisible command variants,
MetadataPanelToggled event variant), `assets/bridge.js` (setMetadata,
setMetadataVisible, setupMetadataToggle, setIntrinsicMetadata,
renderMetadataPanel, resizeViewerForPanels, clearMetadata,
populateImageIntrinsicMetadata, populateManifestIntrinsicMetadata,
populatePdfIntrinsicMetadata, formatSourceType), `assets/viewer.html`
(metadata panel layout), `assets/viewer.css` (metadata panel styles),
`crates/vitrine/examples/basic_viewer.rs` (SendTestMetadata, ToggleMetadata).

**Design Process Checklist (Part III):**

- **What complexity does the metadata panel hide?** The bridge.js metadata
  subsystem hides DOM rendering of sections and entries, intrinsic metadata
  auto-population from three different content types (image, IIIF manifest,
  PDF), panel visibility toggling with OSD resize coordination, and the
  separation between intrinsic and app-provided metadata. Callers on the
  Rust side send one SetMetadata command and get a rendered panel.

- **Were at least two alternative designs considered?** (1) Metadata as
  an OSD overlay on the image — rejected because text readability would
  suffer during zoom/pan. (2) Metadata as a right sidebar (chosen) —
  coexists with existing thumbnail strip, provides stable reading surface.
  (3) Metadata in a tooltip on hover — rejected as too ephemeral for
  scholars examining content.

- **Does every function do one thing?** Yes. `setMetadata` stores sections.
  `renderMetadataPanel` renders DOM. `setMetadataVisible` toggles visibility.
  `populateImageIntrinsicMetadata` sets image-specific intrinsic data.
  Each function has a single responsibility.

- **Are there pass-through methods?** No. `setMetadataVisible` does three
  things (update state, update DOM, emit event) which are correctly bundled
  as a single semantic operation.

**Red Flags checked:**

- RF1 (Shallow Module): MetadataSection/MetadataEntry are data types in the
  vocabulary crate — shallow by design, same as ImageSetEntry (justified per
  ADR-001).
- RF2 (Information Leakage): No internal DOM structure leaks through the
  IPC boundary. Rust sees only sections and entries.
- RF3 (Temporal Decomposition): Not applicable — metadata operations are
  independent commands, not sequential stages.
- RF4 (Overexposure): MetadataSection and MetadataEntry fields are all
  necessary — heading, entries, key, value. No unnecessary public surface.
- RF5–RF13: Not applicable to data types and DOM manipulation code.

## Pass 2 — ARC names (surface)

**Names reviewed:** MetadataSection, MetadataEntry, SetMetadata,
SetMetadataVisible, MetadataPanelToggled, heading, entries, key, value,
visible, sections, setMetadata, setMetadataVisible, setupMetadataToggle,
setIntrinsicMetadata, renderMetadataPanel, resizeViewerForPanels,
clearMetadata, populateImageIntrinsicMetadata,
populateManifestIntrinsicMetadata, populatePdfIntrinsicMetadata,
formatSourceType, _metadataSections, _intrinsicMetadataSections,
_metadataPanelVisible, SendTestMetadata, ToggleMetadata.

**Misunderstanding test:** All names pass. "MetadataSection" unambiguously
means a section of metadata. "intrinsic" vs app-provided metadata is clear
from usage context. "populate" prefix indicates auto-generation of data.

**Banned words:** None found. No "Manager", "Handler", "Helper", etc.

**Scope-proportionality:** Public types have precise noun phrases.
JS module variables use underscore prefix per existing convention.

## Pass 3 — ARC expression (surface)

**Comments:** No restating comments added. Decision comments present:
- bridge.js: "Delay to let the flex layout settle before telling OSD to
  resize" explains the setTimeout(50ms).
- TRAPS field in commit message records the same rationale for persistence.

**Guard clauses:** renderMetadataPanel returns early if content element
not found. populateImageIntrinsicMetadata checks for valid image set entry.

**One function, one thing:** Each metadata function has a single responsibility.
No function needs an "and" in its description.
