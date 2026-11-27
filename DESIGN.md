# ResitRapih Design System (v2 - Lucian UX/UI Edition)

## Design Read
Desktop utility for everyday finance, utility bill, and student-fee (`Yuran Siswa`) receipt organization, combining a **Warm Paper & Ink Ledger** visual language with **Lucian UX/UI (`lucianlabs.dev/uxui-prompt`)** interactive primitives, **Emil Kowalski's Design Engineering** motion discipline, and **Apple Fluid Interface** spatial hierarchy.

## Typography & Iconography
- **Primary UI Sans**: Embedded `Inter-Regular.otf` (`Proportional`) paired with `Inter-SemiBold.otf` (`FontFamily::Name("semibold")`) for headings, active tabs, table headers, and primary CTAs.
- **Tabular Monospace**: Embedded `JetBrainsMono-Medium.ttf` (`Monospace`) for ISO dates, totals, invoice numbers, WhatsApp JIDs, and target filename previews so digits align cleanly across rows.
- **Geometric Vector Icons**: 21 custom anti-aliased `1.6px` stroke icons (`UxIcon` rendered via `egui::Painter`), zero decorative emojis.
- **Anti-Slop & Accessibility Guardrails**:
  - Zero em dashes anywhere in UI strings, tooltips, placeholders, or documentation.
  - Real Unicode ellipsis (`…`) for placeholders and in-progress labels.
  - `reduced_motion` toggle (`Kurangi animasi (Reduced Motion)`) collapses transitions to `0ms` while preserving clear state changes.
  - WCAG AA contrast (`>= 4.5:1`) verified by automated tests across both Light and Dark themes.

## Lucian `--ux-*` Token Mapping (`UxTokens`)

### Light Theme: "Kertas Struk" (Default)
| Token | Value | Usage |
| --- | --- | --- |
| `--ux-page` | `#F4F2EE` | Warm stone-paper application canvas |
| `--ux-surface` | `#FFFFFF` | Cards, ledger table, inspector drawer, frameless modals |
| `--ux-surface-2` | `#F5F3EF` | Segmented tab rails, KV tiles, subtle buttons |
| `--ux-surface-3` | `#EAE7E1` | Inactive switch tracks, secondary chips |
| `--ux-ink` / `--ux-ink-2` / `--ux-ink-3` | `#16151B` / `#524E5A` / `#6E6A78` | Primary, secondary, and tertiary text |
| `--ux-line` / `--ux-line-2` | `#E2DFD8` / `#CEC9BF` | Card hairlines and interactive field borders |
| `--ux-accent` / `--ux-accent-ink` | `#156F3D` / `#FFFFFF` | Primary Forest Jade CTA & active indicators (`> 6.1:1`) |
| Semantic Badges | Mint `#DCFCE7`/`#14532D`, Warn `#FEF3C7`/`#92400E`, Info `#DBEAFE`/`#1E40AF`, Danger `#FFE4E6`/`#9F1239` | `Siap`, `Terkirim WA`, `Perlu Cek`, `Selesai`, `Gagal` |

### Dark Theme: "Meja Malam"
| Token | Value | Usage |
| --- | --- | --- |
| `--ux-page` | `#0C0E13` | Deep night-slate canvas |
| `--ux-surface` | `#151821` | Elevated cards, ledger table, inspector, modals |
| `--ux-surface-2` / `--ux-surface-3` | `#1D212D` / `#272C3B` | Segmented tab tracks, KV summary tiles, inputs |
| `--ux-ink` / `--ux-ink-2` / `--ux-ink-3` | `#F4F0E8` / `#B8B4AC` / `#8E8A84` | High-contrast night typography |
| `--ux-line` / `--ux-line-2` | `#262B38` / `#363D4E` | Crisp dark hairlines and control borders |
| `--ux-accent` / `--ux-accent-ink` | `#34D399` / `#062016` | Vibrant Emerald CTA & active indicators (`> 10:1`) |

## Ported Lucian UX/UI Elements (`src/lucian_ui.rs`)
1. **`#416` Tabs** (`https://lucianlabs.dev/uxui-prompt/#416`): Sliding pill segmented control with animated thumb and count badges, used in the status filter bar and the 3-tab Settings modal (`Folder & Arsip`, `OCR & AI Vision`, `WAHA & Daftar Guru`).
2. **`#447` Day-night dark mode toggle** (`https://lucianlabs.dev/uxui-prompt/#447`): Painted sky switch in the top command bar morphing sun + clouds into cratered moon + stars.
3. **`#433` Checkbox, radio and switch** (`https://lucianlabs.dev/uxui-prompt/#433`): Rounded bounce checkboxes, springing radios, and stretchy pill switches across the queue table, Auto-Watch, `Kelompokkan Folder` grouping bar, Inspector, and Settings.
4. **`#432` File upload** (`https://lucianlabs.dev/uxui-prompt/#432`): Dashed dropzone card, folded-corner `PDF`/`JPG`/`PNG` document illustrations, table file-type pills, and circular scan progress ring.
5. **`#273` Detail side panel from a list row** (`https://lucianlabs.dev/uxui-prompt/#273`): `3px` left accent bar on the active table row plus Inspector drawer with `<` / `>` (`J`/`K`) navigation, `N dari M` counter, `SUMBER` / `STATUS` KV tiles, and two-line `Preview Tujuan:` card showing subfolder path above the emerald target filename.
6. **`#430` Searchable assignee select** (`https://lucianlabs.dev/uxui-prompt/#430`): Colored initials avatars and searchable Guru picker popup inside the WAHA Send modal and Daftar Guru list.
7. **`#435` Toast notifications** (`https://lucianlabs.dev/uxui-prompt/#435`): Floating toast card above the bottom bar with semantic icon, inline `Undo` pill button on rename batches, and thin bottom accent bar.
8. **`#438` Loading to done button** (`https://lucianlabs.dev/uxui-prompt/#438`): Tactile buttons with `0.97` press squish, top inner highlight on primary CTAs, live status dot (used on `WAHA & Guru` and custom `Utama:` Folder Utama selector), and animated spinner for async WAHA operations.

## Workspace Controls & Folder Grouping Architecture
- **3-Row Workspace Control Card**:
  - **Row 1 (`Nama File`)**: Monospace template input, preset selector, quick token chips, and right-aligned live relative path preview (`Contoh: Belanja/2026-11/2026-11-27_Indomaret_Rp125000.pdf` with muted subfolder prefix and accent filename).
  - **Row 2 (`Kelompokkan Folder`)**: `#433` switch enabled by default, inline **Folder Utama Tujuan** picker (`Utama: Folder Sumber` or custom root with mint indicator + 1-click reset button), monospace subfolder pattern input (`{category}/{year}-{month}`), preset dropdown, and quick token chips inserting `/` automatically.
  - **Row 3 (`Filter & Pencarian`)**: `#416` status filter segmented tabs (`Semua`, `Siap`, `Perlu Cek`, `Selesai`) and rounded search input matching filenames, vendors, students, categories, and target subfolders.
- **Queue Table (`Tujuan / Nama Baru`)**: Displays muted monospace subfolder prefix directly before the accent target filename with full destination path on hover, keeping rows scannable without extra horizontal clutter.
