# QletManage — Design Reference

> **Boundary Notice:** MangoDisk (`https://mangodisk.app/`, `https://github.com/harry0703/MangoDisk`) is referenced **strictly** for visual language, layout hierarchy, interaction polish, and desktop usability. QletManage is an independent Rust-native (`egui`/`eframe`) application for GitHub repository management, folder/ZIP publishing, Git workflows, project analysis, and security scanning. No MangoDisk code, crates, artwork, or features are reused.

## Visual Personality & Surface Hierarchy

From the MangoDisk reference guidelines and public product materials:

1. **Warm Charcoal/Brown Dark Palette**
   - Avoids sterile pure black (`#000000`); uses layered warm charcoal/brown surfaces:
     - App background: `#211F1D`
     - Sidebar background: `#1D1B19`
     - Primary card/panel surface: `#282522`
     - Elevated surface: `#302C28`
     - Hover surface: `#38322C`
     - Subtle border: `#3C3731`
2. **Typography & Contrast**
   - Primary text: `#F0ECE6`
   - Secondary text: `#B8B0A6`
   - Muted text: `#8E877E`
   - Tabular numerals (`monospace` or tabular figures) for file sizes, counts, timestamps, and progress percentages.
   - Compact desktop density with clear hierarchy between page title, section headers, and table rows.
3. **Accents & Semantic Status**
   - Primary accent: `#E98A18` (hover `#F39A2B`) used for active sidebar selection tint, primary CTAs, and focus/progress highlights.
   - Semantic colors (always paired with text labels or icons, never color alone):
     - Success / Clean: `#55C58A`
     - Warning / Suspicious: `#E9B45C`
     - Danger / Malicious / Destructive: `#E47783`
     - Info / Scanning / Metadata: `#75A9D8`
4. **Layout & Navigation**
   - Persistent left sidebar with grouped labels and clean vector/line icons.
   - Top header bar per view with page title, contextual primary/secondary actions, GitHub account switcher, connection status pill, notification bell, and quick search.
   - Thin 1px borders (`#3C3731`), restrained corner radii (6–8px for cards, 4–6px for buttons/chips), minimal/no heavy drop shadows.
5. **Interaction & Motion**
   - Every interactive control supports default, hover, pressed, keyboard focus, disabled, loading, and error states.
   - Subtle, short transitions (120–180 ms for hover/selection, 160–220 ms for dialogs) with reduced-motion support.
   - Explicit confirmation dialogs for destructive or external actions (repository deletion, force-like operations, VirusTotal file submission).
   - Safety-first previews: visible exclusion lists, file trees, diffs, and preflight checks before any upload or commit.
