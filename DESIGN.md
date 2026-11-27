# ResitRapih Design System

## Design Read
Desktop utility for everyday finance and receipt organization, in a Warm Paper & Ink Ledger visual language, dial ENERGY 2 / RHYTHM 2 / MOTION 1.

## Visual Philosophy
ResitRapih handles sensitive financial paperwork (receipts, invoices, utility bills, tax slips). The interface should feel like a well-organized accounting desk: calm, crisp, high-contrast, scannable at a glance, and immediately trustworthy. Every pixel serves decision-making: verifying extracted dates, vendor names, and totals before committing a batch rename.

### Craft & Anti-Slop Guardrails
- No em dashes anywhere in UI strings, labels, tooltips, or placeholders. Use colons, commas, periods, or hyphens.
- No decorative emojis in headers, buttons, badges, or table cells. Use crisp geometric vector icons rendered with `egui::Painter` or clean typographic labels.
- No neon glows, purple-blue gradients, fake counters, or non-functional buttons. Every control performs a real action.
- Both Light ("Kertas Struk") and Dark ("Meja Malam") themes maintain WCAG AA contrast (>= 4.5:1 for normal text and badges).

## Color Palette & Contrast Rationale

### Light Theme: "Kertas Struk" (Default)
| Token | Hex | Usage | Contrast vs Surface |
| --- | --- | --- | --- |
| Window Canvas | `#F6F4EF` | Warm receipt-paper backdrop | Base |
| Surface / Card | `#FFFFFF` | Queue table, inspector panel, modals | Base |
| Subtle Surface | `#EFECE4` | Toolbar strips, dropzone fill, row hover | Subtle tint |
| Hairline Border | `#DDD7CA` | Table dividers, input frames, panel strokes | Clear separation |
| Primary Ink | `#1C1B18` | Headings, filenames, totals | 16.5:1 on `#FFFFFF`, 15.1:1 on `#F6F4EF` |
| Muted Ink | `#57534A` | Metadata, secondary labels, shortcuts | 7.4:1 on `#FFFFFF`, 6.8:1 on `#F6F4EF` |
| Primary Accent | `#166534` | Primary CTA (Forest Jade), active tabs | 7.2:1 with `#FFFFFF` text |
| Accent Hover | `#14532D` | Primary CTA hover state | 9.1:1 with `#FFFFFF` text |
| Badge Ready | `#166534` on `#DCFCE7` | File ready for rename | 6.6:1 |
| Badge Review | `#9A3412` on `#FFEDD5` | Missing/uncertain field or fallback date | 6.1:1 |
| Badge Done | `#1E40AF` on `#DBEAFE` | Renamed or already matching | 7.1:1 |
| Badge Error | `#991B1B` on `#FEE2E2` | Locked file, parse failure, or I/O error | 6.8:1 |

### Dark Theme: "Meja Malam"
| Token | Hex | Usage | Contrast vs Surface |
| --- | --- | --- | --- |
| Window Canvas | `#141615` | Deep slate-charcoal desk | Base |
| Surface / Card | `#1D201F` | Queue table, inspector panel, modals | Base |
| Subtle Surface | `#252928` | Toolbar strips, dropzone fill, row hover | Subtle elevation |
| Hairline Border | `#313735` | Table dividers, input frames, panel strokes | Crisp edge |
| Primary Ink | `#F2F0EA` | Headings, filenames, totals | 14.8:1 on `#1D201F` |
| Muted Ink | `#A8A49A` | Metadata, secondary labels, shortcuts | 6.4:1 on `#1D201F` |
| Primary Accent | `#22C55E` | Primary CTA (Emerald) | 9.2:1 with `#091E11` text |
| Accent Hover | `#4ADE80` | Primary CTA hover state | 11.4:1 with `#091E11` text |
| Badge Ready | `#86EFAC` on `#143322` | File ready for rename | 9.5:1 |
| Badge Review | `#FDBA74` on `#3B2110` | Needs manual check | 8.6:1 |
| Badge Done | `#93C5FD` on `#172747` | Renamed or already matching | 8.1:1 |
| Badge Error | `#FCA5A5` on `#3F1517` | Error state | 8.0:1 |

## Layout & Information Hierarchy
1. **Top Command Bar**: Brand mark (`ResitRapih`) + folder pill, primary folder/file pickers, rescan, Auto-Watch toggle (+ instant rename option), OCR/AI settings trigger, and Light/Dark theme switch.
2. **Template & Filter Strip**: Live filename template editor, one-click token chips (`+ {date}`, `+ {vendor}`, `+ {amount}`, `+ {category}`, `+ {invoice}`), preset selector, live example output, search filter, and status tabs (`Semua`, `Siap`, `Perlu Cek`, `Selesai`).
3. **Split Master-Detail Workspace**:
   - **Left Queue Table**: Structured ledger rows with selection checkbox, original filename, extracted date, vendor, formatted amount, live target filename preview, and semantic status badge.
   - **Right Inspector Drawer**: Preserved-aspect receipt thumbnail, direct inline editors for `Tanggal`, `Vendor`, `Total`, `No. Resit`, and `Kategori` (recomputing preview immediately), collapsible extracted text log with extraction source label, and single-file actions (`Rename File Ini`, `Buka Lokasi File`).
4. **Bottom Action Bar**: Honest batch counts, `Undo Terakhir (Ctrl+Z)` button showing last batch size, and primary CTA `Rename Terpilih (N File)`.
5. **Empty, Loading, and Error States**:
   - Empty state: Centered dashed ledger dropzone listing supported formats (`PDF, JPG, PNG`), quick action buttons, and real keyboard shortcuts.
   - Loading state: Non-blocking background scan with determinate progress bar and active filename readout.
   - Error state: Dismissible inline alert banner with exact error reason (e.g. file locked by another app or invalid API key).
