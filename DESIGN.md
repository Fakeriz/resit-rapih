# ResitRapih Design System (v1.4.0 - Frosted Glass & Lucian UX/UI Edition)

## Design Read
Desktop utility for everyday finance, utility bill, and student-fee (`Yuran Siswa`) receipt organization with 2-way **Mali Accounting (`mali.makeapp.biz.id`)** synchronization, combining a **Warm Paper & Ink Ledger** visual language with **Frosted Glass / Transparent Blur materials** (`Kaca Es` & `Kaca Malam`), **Lucian UX/UI (`lucianlabs.dev/uxui-prompt`)** interactive primitives, **Emil Kowalski's Design Engineering** motion discipline, and **Apple Fluid Interface** spatial hierarchy.

## Typography & Iconography
- **Primary UI Sans**: Embedded `Inter-Regular.otf` (`Proportional`) paired with `Inter-SemiBold.otf` (`FontFamily::Name("semibold")`) for headings, active tabs, table headers, and primary CTAs.
- **Tabular Monospace**: Embedded `JetBrainsMono-Medium.ttf` (`Monospace`) for ISO dates, totals, currency summaries, invoice numbers, WhatsApp JIDs, Mali Fiş badges, and target filename previews so digits align cleanly across rows.
- **Geometric Vector Icons**: 27 custom anti-aliased `1.6px` stroke icons (`UxIcon` rendered via `egui::Painter`, including `Clipboard`, `Download`, `Shield`, `History`, `CloudSync`, and `FrostGlass`), zero decorative emojis.
- **Anti-Slop & Accessibility Guardrails**:
  - Zero em dashes anywhere in UI strings, tooltips, placeholders, or documentation.
  - Real Unicode ellipsis (`…`) for placeholders, countdowns, and in-progress labels.
  - `reduced_motion` toggle (`Kurangi animasi & transparansi kaca (Reduced Motion)`) collapses transitions to `0ms` and renders glass themes as solid high-contrast surfaces for visual comfort.
  - WCAG AA/AAA contrast (`ink >= 7.0:1`, `ink_2`/`ink_3`/badges `>= 4.5:1`) verified by automated tests across Light, Dark, `LightBlur`, and `DarkBlur` composited over both pure black and pure white wallpapers across `72%..94%` opacity.

## Lucian `--ux-*` Token Mapping (`UxTokens`)

### Light Theme: "Kertas Struk" (Default)
| Token | Value | Usage |
| --- | --- | --- |
| `--ux-page` | `#F4F2EE` | Warm stone-paper application canvas |
| `--ux-surface` | `#FFFFFF` | Cards, ledger table, inspector drawer, frameless modals |
| `--ux-surface-2` | `#F5F3EF` | Segmented tab rails, KV tiles, live currency summary pill, subtle buttons |
| `--ux-surface-3` | `#EAE7E1` | Inactive switch tracks, secondary chips |
| `--ux-ink` / `--ux-ink-2` / `--ux-ink-3` | `#16151B` / `#524E5A` / `#6E6A78` | Primary, secondary, and tertiary text |
| `--ux-line` / `--ux-line-2` | `#E2DFD8` / `#CEC9BF` | Card hairlines and interactive field borders |
| `--ux-accent` / `--ux-accent-ink` | `#156F3D` / `#FFFFFF` | Primary Forest Jade CTA & active indicators (`> 6.1:1`) |
| Semantic Badges | Mint `#DCFCE7`/`#14532D`, Warn `#FEF3C7`/`#92400E`, Info `#DBEAFE`/`#1E40AF`, Danger `#FFE4E6`/`#9F1239` | `Siap`, `Terkirim WA`, `Proteksi Anti-Ban`, `Duplikat`, `Perlu Cek`, `Tertunda`, `Selesai`, `Gagal` |

### Dark Theme: "Meja Malam"
| Token | Value | Usage |
| --- | --- | --- |
| `--ux-page` | `#0C0E13` | Deep night-slate canvas |
| `--ux-surface` | `#151821` | Elevated cards, ledger table, inspector, modals |
| `--ux-surface-2` / `--ux-surface-3` | `#1D212D` / `#272C3B` | Segmented tab tracks, KV summary tiles, inputs |
| `--ux-ink` / `--ux-ink-2` / `--ux-ink-3` | `#F4F0E8` / `#B8B4AC` / `#8E8A84` | High-contrast night typography |
| `--ux-line` / `--ux-line-2` | `#262B38` / `#363D4E` | Crisp dark hairlines and control borders |
| `--ux-accent` / `--ux-accent-ink` | `#34D399` / `#062016` | Vibrant Emerald CTA & active indicators (`> 10:1`) |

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

## Workspace Controls & v1.4.0 Workflow Architecture
- **Top Command Bar**: Brand emblem, clickable active folder pill, `Folder`, `File`, **`Tempel`** (`Ctrl+V` clipboard image/file paste), `Pindai`, `Auto-Watch`, **`Mali`** status pill button, `WAHA & Guru`, `Pengaturan`, **Mode Kaca Transparan Blur (`UxIcon::FrostGlass`)** toggle button, and Day/Night switch.
- **3-Row Workspace Control Card**:
  - **Row 1 (`Nama File`)**: Monospace template input, preset selector, quick token chips, and right-aligned live relative path preview.
  - **Row 2 (`Kelompokkan Folder`)**: `#433` switch enabled by default, inline **Folder Utama Tujuan** picker, monospace subfolder pattern input (`{category}/{year}-{month}`), preset dropdown, and quick token chips.
  - **Row 3 (`Filter, Total Live & Pencarian`)**: `#416` status filter segmented tabs (`Semua`, `Siap`, `Perlu Cek`, `Selesai`), clickable `N duplikat` warning chip when duplicates exist, live currency totals pill (`Total: Rp 2.255.000 · RM 150` with **Yuran Siswa** vs **Tagihan & Belanja** breakdown on hover), and search input.
- **Bottom Action Bar**: Selection summary, shortcut legend (`Ctrl+V Tempel · Ctrl+R Rename · Ctrl+Z Undo`), **`Kirim RM ke Mali`** (when Mali integration is active), **`Ekspor Excel / CSV`** button, `Undo Terakhir`, and primary `Rename Terpilih` CTA.
- **5-Tab Settings Modal (`760px` frameless)**:
  1. `Folder & Ekspor`: **Tema & Efek Kaca Transparan Blur** (4 theme modes + `72%..94%` opacity slider & `Bening 74%` / `Seimbang 82%` / `Pekat 90%` presets), subfolder grouping, Folder Utama, `Rekap_ResitRapih.xlsx`/`.csv` auto-recap toggle, and Windows Explorer right-click menu registration (`HKCU\Software\Classes`).
  2. `OCR & AI`: Offline/Hybrid/AI modes, Gemini/OpenAI config, custom vendor aliases, and Reduced Motion & Transparency toggle.
  3. `WAHA & Guru`: Server config, connection test, 7-Layer Anti-Ban preset & toggles, Daftar Guru, **Pemetaan Wali / Pemilik Rekening ke Siswa**, and message template.
  4. `Riwayat WAHA`: Anti-Ban health KV tiles (`1 JAM TERAKHIR`, `HARI INI`, `STATUS PROTEKSI`), 1-click `Kirim Ulang Tertunda / Gagal`, `Bersihkan Riwayat Terkirim`, and persistent delivery/outbox log (`waha_ledger.json`).
  5. `Integrasi Mali`: Server URL (`https://mali.makeapp.biz.id`), masked scoped API token (`mali_rr_...`), `Tes Koneksi`, `Sinkron Data dari Mali` (students, teachers, guardian aliases, leaf cash/bank accounts), RM-only Fiş / Draft Fiş rules, default cash account selector, Google Drive backup toggle, and mutual WhatsApp anti-double-send coordination.
