# ResitRapih Design System (v1.5.0 - Neutral Ink & Frosted Glass Edition)

## Design Read
Desktop utility for everyday finance, utility bill, and student-fee (`Yuran Siswa`) receipt organization with 2-way **Mali Accounting (`mali.makeapp.biz.id`)** synchronization, combining a **Warm Paper & Ink Ledger** visual language with **Frosted Glass / Transparent Blur materials** (`Kaca Es` & `Kaca Malam`), **`tasteskill 2.5.1`** single-accent discipline and flat 2-level hierarchy, **Lucian UX/UI (`lucianlabs.dev/uxui-prompt`)** interactive primitives, **Emil Kowalski's Design Engineering** motion discipline, and **Apple Fluid Interface** spatial hierarchy.

## Typography & Iconography
- **Primary UI Sans**: Embedded `Inter-Regular.otf` (`Proportional`) paired with `Inter-SemiBold.otf` (`FontFamily::Name("semibold")`) for headings, active tabs, table headers, and primary CTAs.
- **Tabular Monospace**: Embedded `JetBrainsMono-Medium.ttf` (`Monospace`) for ISO dates, totals, currency summaries, invoice numbers, WhatsApp JIDs, Mali Fiş badges, and two-deck target filename previews so digits align cleanly across rows.
- **Geometric Vector Icons**: 27 custom anti-aliased `1.6px` stroke icons (`UxIcon` rendered via `egui::Painter`, including `Clipboard`, `Download`, `Shield`, `History`, `CloudSync`, and `FrostGlass`), zero decorative emojis.
- **Anti-Slop, Zero-Violet & Accessibility Guardrails**:
  - Zero em dashes anywhere in UI strings, tooltips, placeholders, or documentation.
  - Zero violet or pink hues in avatar palettes (`AVATAR_COLORS`: Forest Jade `#156F3D`, Cobalt `#1D4ED8`, Warm Ochre `#B45309`, Deep Teal `#0F766E`, Terracotta `#9A3412`, Slate Ink `#334155`) or file-type tags (`PDF` `#BE123C`, `JPG` `#1D4ED8`, `PNG` `#0F766E`, `DOC` `#475569`), with every badge verified at `>= 4.5:1` contrast against white labels.
  - **Strict Accent Budget**: Active checkboxes, switches, radios, and routine `Siap` status pills render in crisp neutral ink (`t.ink` / `t.surface_2`) instead of repeating green accents across every row; Forest Jade / Emerald (`t.accent`) stays focused on the Brand Mark, the single active inspected row (`3px` bar + target filename), live connection dots (`Mali` / `WAHA`), and primary CTAs.
  - **Radius & Nesting Hierarchy**: Outer cards use `14px`, inner summary tiles use `10px`, and input controls / search box use `7px`. Settings modal sections sit directly on the modal surface separated by `1px` hairlines (`paint_hairline`) so containers stay within 2 levels.
  - Real Unicode ellipsis (`…`) for placeholders, `middle_truncate` filenames, countdowns, and in-progress labels.
  - `reduced_motion` toggle (`Kurangi animasi & transparansi kaca (Reduced Motion)`) collapses transitions to `0ms` and renders glass themes as solid high-contrast surfaces for visual comfort.
  - WCAG AA/AAA contrast (`ink >= 7.0:1`, `ink_2`/`ink_3`/badges `>= 4.5:1`) verified by automated tests across Light, Dark, `LightBlur`, and `DarkBlur` composited over both pure black and pure white wallpapers across `72%..94%` opacity.

## Lucian `--ux-*` Token Mapping (`UxTokens`)

### Light Theme: "Kertas Struk" (Default)
| Token | Value | Usage |
| --- | --- | --- |
| `--ux-page` | `#F4F2EE` | Warm stone-paper application canvas |
| `--ux-surface` | `#FFFFFF` | Cards, ledger table, inspector drawer, frameless modals |
| `--ux-surface-2` | `#F5F3EF` | Segmented tab rails, KV tiles, neutral `Siap` chips, live currency summary pill, subtle buttons |
| `--ux-surface-3` | `#EAE7E1` | Inactive switch tracks, secondary chips |
| `--ux-ink` / `--ux-ink-2` / `--ux-ink-3` | `#16151B` / `#524E5A` / `#6E6A78` | Primary text, checked ink controls, secondary and tertiary text |
| `--ux-line` / `--ux-line-2` | `#E2DFD8` / `#CEC9BF` | Card hairlines and interactive field borders |
| `--ux-accent` / `--ux-accent-ink` | `#156F3D` / `#FFFFFF` | Primary Forest Jade CTA & active inspected row (`> 6.1:1`) |
| Semantic Badges | Neutral `#F5F3EF`/`#524E5A`, Mint `#DCFCE7`/`#14532D`, Warn `#FEF3C7`/`#92400E`, Info `#DBEAFE`/`#1E40AF`, Danger `#FFE4E6`/`#9F1239` | `Siap` (neutral), `Terkirim WA`, `Fiş Mali`, `Duplikat`, `Perlu Cek`, `Tertunda`, `Selesai`, `Draft Mali`, `Gagal` |

### Dark Theme: "Meja Malam"
| Token | Value | Usage |
| --- | --- | --- |
| `--ux-page` | `#0C0E13` | Deep night-slate canvas |
| `--ux-surface` | `#151821` | Primary surface cards, ledger table, inspector, modals |
| `--ux-surface-2` / `--ux-surface-3` | `#1D212D` / `#272C3B` | Segmented tab tracks, KV summary tiles, neutral `Siap` chips, inputs |
| `--ux-ink` / `--ux-ink-2` / `--ux-ink-3` | `#F4F0E8` / `#B8B4AC` / `#8E8A84` | High-contrast night typography & checked ink controls |
| `--ux-line` / `--ux-line-2` | `#262B38` / `#363D4E` | Crisp dark hairlines and control borders |
| `--ux-accent` / `--ux-accent-ink` | `#34D399` / `#062016` | Emerald CTA & active inspected row (`> 10:1`) |

### Frosted Glass Themes: "Kaca Es (Terang Blur)" & "Kaca Malam (Gelap Blur)"
- **Native Windows 10/11 Backdrop (`src/platform.rs`)**: Uses `DwmSetWindowAttribute` (`DWMWA_USE_IMMERSIVE_DARK_MODE`, `DWMWA_SYSTEMBACKDROP_TYPE` trying Windows 11 Acrylic `DWMSBT_TRANSIENTWINDOW` then Mica `DWMSBT_MAINWINDOW`) and dynamically resolves `SetWindowCompositionAttribute` (`ACCENT_ENABLE_ACRYLICBLURBEHIND` with non-zero alpha guard `0x18..=0x90`) on Windows 10. Zero extra DLL dependencies beyond Windows system libraries.
- **Safe Fallback & Ambient Depth**: When native DWM blur is unavailable (Linux, headless tests, or legacy systems), `eframe::App::clear_color` stays opaque (`a = 1.0`) and ResitRapih renders a subtle multi-layered ambient depth wash behind translucent frosted cards (`t.page` `34%..56%`, `t.surface` `72%..94%` controlled by `glass_opacity_pct`).
- **Specular Glass Rim**: Every floating glass card and frameless modal paints a crisp `1.0px` top inner specular edge (`paint_glass_specular_edge`) catching light (`rgba(255, 255, 255, 135)` on `Kaca Es`, `rgba(255, 255, 255, 38)` on `Kaca Malam`).
- **Premultiplied Alpha Hygiene**: `lerp_color`, `composite_over`, and disabled control states operate on `to_srgba_unmultiplied()` channels so translucent tokens never darken from double premultiplication.

| Token | Kaca Es (`LightBlur`) | Kaca Malam (`DarkBlur`) |
| --- | --- | --- |
| `--ux-page` | `rgba(236, 233, 226, 34%..56%)` | `rgba(8, 12, 20, 34%..56%)` |
| `--ux-surface` | `rgba(250, 249, 246, 72%..94%)` | `rgba(14, 18, 26, 72%..94%)` |
| `--ux-surface-2` / `--ux-surface-3` | `rgba(241, 239, 234)` / `rgba(229, 226, 219)` | `rgba(24, 30, 42)` / `rgba(36, 44, 60)` |
| `--ux-ink` / `--ux-ink-2` / `--ux-ink-3` | `#111217` / `#2C2A35` / `#403E4A` | `#F8FAFC` / `#E2E8F0` / `#CBD5E1` |
| `--ux-line` / `--ux-line-2` | `rgba(196, 191, 182, 165)` / `rgba(172, 166, 156, 195)` | `rgba(148, 163, 184, 52)` / `rgba(148, 163, 184, 84)` |
| `--ux-glass-highlight` | `rgba(255, 255, 255, 135)` | `rgba(255, 255, 255, 38)` |
| `--ux-accent` / `--ux-accent-ink` | `#156F3D` / `#FFFFFF` | `#34D399` / `#062016` |

## Ported Lucian UX/UI Elements (`src/lucian_ui.rs`)
1. **`#416` Tabs** (`https://lucianlabs.dev/uxui-prompt/#416`): Sliding pill segmented control with animated thumb and count badges, used in the status filter bar and the 5-tab Settings modal (`Folder & Ekspor`, `OCR & AI`, `WAHA & Guru`, `Riwayat WAHA`, `Integrasi Mali`).
2. **`#447` Day-night dark mode toggle** (`https://lucianlabs.dev/uxui-prompt/#447`): Painted sky switch in the top command bar morphing sun + clouds into cratered moon + stars while preserving the active Solid vs Frosted Glass mode.
3. **`#433` Checkbox, radio and switch** (`https://lucianlabs.dev/uxui-prompt/#433`): Rounded bounce checkboxes, springing radios (including the 4-theme selector), and stretchy pill switches across the queue table, Auto-Watch, `Kelompokkan Folder` grouping bar, 7-Layer Anti-Ban toggles, Mali rules, Inspector, and Settings.
4. **`#432` File upload** (`https://lucianlabs.dev/uxui-prompt/#432`): Dashed dropzone card with `Tempel Clipboard` action, folded-corner `PDF`/`JPG`/`PNG` document illustrations, table file-type pills, and circular scan progress ring.
5. **`#273` Detail side panel from a list row** (`https://lucianlabs.dev/uxui-prompt/#273`): `3px` left accent bar on the active table row plus Inspector drawer with `<` / `>` (`J`/`K`) navigation, `N dari M` counter, `SUMBER` / `STATUS` KV tiles, Mali sync status banner, `Kirim ke Mali` action, duplicate alert banner, and two-line `Preview Tujuan:` card.
6. **`#430` Searchable assignee select** (`https://lucianlabs.dev/uxui-prompt/#430`): Colored initials avatars and searchable Guru picker popup inside the WAHA Send modal and Daftar Guru list.
7. **`#435` Toast notifications** (`https://lucianlabs.dev/uxui-prompt/#435`): Floating toast card above the bottom bar with semantic icon, inline `Undo` pill button on rename batches, and thin bottom accent bar.
8. **`#438` Loading to done button** (`https://lucianlabs.dev/uxui-prompt/#438`): Tactile buttons with `0.97` press squish, top inner highlight on primary CTAs, live status dots (`Mali` and `WAHA & Guru`), and animated spinner for async WAHA & Mali operations.

## Workspace Controls & v1.5.0 Workflow Architecture
- **Top Command Bar**: Brand emblem, clickable active folder pill, `Folder`, `File`, **`Tempel`** (`Ctrl+V` clipboard image/file paste), `Pindai`, `Watch`, **`Mali`** status pill button, `WAHA`, `Pengaturan`, **Mode Kaca Transparan Blur (`UxIcon::FrostGlass`)** toggle button, and Day/Night switch.
- **Collapsible Workspace Control Card**:
  - **Row 1 (`Baris Aturan Arsip`)**: Always-visible 1-line strip with `Kelompokkan Folder` ink switch, inline `Utama: Folder Sumber` / custom root picker, middle-truncated live monospace `Contoh:` path preview, and right-aligned **`Sesuaikan Pola`** (`UxIcon::Sliders`) toggle button.
  - **Expandable Pattern Editor Drawer (`template_editor_open`)**: Opens below a `1px` hairline with wrapped token chips (`horizontal_wrapped`) for `Nama File:` and `Pola Subfolder:` so no token chip ever clips at `960px` or `1480px`.
  - **Filter, Live Totals & Search Row (Active Queue Only)**: Omitted in the empty dropzone state for an uncluttered landing screen. When items exist, displays `#416` status filter segmented tabs (`Semua`, `Siap`, `Perlu Cek`, `Selesai`), clickable `N duplikat` warning chip when duplicates exist, neutral `Total:` currency summary pill (`ink_3` label + `ink` monospace sums), and a `7px`-radius search box (`Cari vendor, siswa, nominal…`) sized cleanly inside the right edge.
- **Two-Deck Queue Table & Inspector**:
  - `44px` rows with `middle_truncate` on `Nama Asli` and a two-deck `Tujuan / Nama Baru` cell (new filename on line 1 in `t.ink`, switching to `t.accent` only on the active inspected row; subfolder on line 2 in `t.ink_3`).
  - Compact `320px` Inspector drawer with `88px` max-height receipt preview, `7px` radius inputs, and `VisibleWhenNeeded` scrolling with bottom padding so `Data Terdeteksi` fields stay whole without bottom-edge slicing.
- **Bottom Action Bar**: Selection summary, shortcut legend (`Ctrl+V Tempel · Ctrl+R Rename · Ctrl+Z Undo`), **`Kirim RM ke Mali`** (when Mali integration is active), **`Ekspor Excel / CSV`** button, `Undo Terakhir`, and primary `Rename Terpilih` CTA.
- **5-Tab Settings Modal (`760px` frameless, max 2-level nesting)**:
  1. `Folder & Ekspor`: **Tema & Efek Kaca Transparan Blur** (4 theme modes + `72%..94%` opacity slider & `Bening 74%` / `Seimbang 82%` / `Pekat 90%` presets), subfolder grouping, Folder Utama, `Rekap_ResitRapih.xlsx`/`.csv` auto-recap toggle, and Windows Explorer right-click menu registration (`HKCU\Software\Classes`).
  2. `OCR & AI`: Offline/Hybrid/AI modes, Gemini/OpenAI config, custom vendor aliases, and Reduced Motion & Transparency toggle.
  3. `WAHA & Guru`: Server config, connection test, flat 7-Layer Anti-Ban section, Daftar Guru, **Pemetaan Wali / Pemilik Rekening ke Siswa**, and message template.
  4. `Riwayat WAHA`: Anti-Ban health KV tiles (`1 JAM TERAKHIR`, `HARI INI`, `STATUS PROTEKSI`), 1-click `Kirim Ulang Tertunda / Gagal`, `Bersihkan Riwayat Terkirim`, and persistent delivery/outbox log (`waha_ledger.json`).
  5. `Integrasi Mali`: Flat modal layout separated by hairlines for Server URL (`https://mali.makeapp.biz.id`), masked scoped API token (`mali_rr_...`), `Tes Koneksi`, `Sinkron Data dari Mali`, RM-only Fiş / Draft Fiş rules, default cash account selector, Google Drive backup toggle, and mutual WhatsApp anti-double-send coordination.
