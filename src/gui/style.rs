//! Compile-time validated CSS stylesheet and dark theme tokens for the `zgui` desktop monitor.

use zgui::css;
use zgui_ui_tokens::Theme;

/// Returns the custom dark `zgui-ui` design token theme tailored for `toptop`.
pub(crate) fn toptop_theme() -> Theme {
    Theme::dark().with_css(
        "--zui-color-background: #0b0e14;
         --zui-color-foreground: #e6edf7;
         --zui-color-card: #121722;
         --zui-color-card-foreground: #e6edf7;
         --zui-color-popover: #141a26;
         --zui-color-popover-foreground: #e6edf7;
         --zui-color-primary: #38bdf8;
         --zui-color-primary-foreground: #07111c;
         --zui-color-secondary: #1b2333;
         --zui-color-secondary-foreground: #dce6f5;
         --zui-color-muted: #161d2b;
         --zui-color-muted-foreground: #8a99b3;
         --zui-color-accent: #1e293b;
         --zui-color-accent-foreground: #f1f5f9;
         --zui-color-destructive: #ef4444;
         --zui-color-destructive-foreground: #fff5f5;
         --zui-color-border: #232d40;
         --zui-color-input: #232d40;
         --zui-color-ring: #38bdf8;
         --zui-radius-base: 8px;",
    )
}

/// Global CSS stylesheet for the `toptop` desktop GUI.
pub(crate) const SHEET: &str = css!(
    "*, *::before, *::after {
        box-sizing: border-box;
    }

    :root {
        background-color: #0b0e14;
        color: #e6edf7;
        font-family: sans-serif;
        font-size: 13px;
    }

    .app-shell {
        width: 100%;
        height: 100%;
        background-color: #0b0e14;
        position: relative;
    }

    /* Top navigation bar */
    .topbar {
        background-color: #101520;
        border-bottom: 1px solid #1f293b;
        padding: 10px 18px;
        gap: 14px;
        align-items: center;
        flex-shrink: 0;
    }

    .brand {
        gap: 8px;
        align-items: center;
        padding-right: 10px;
        border-right: 1px solid #1f293b;
    }

    .brand__title {
        font-size: 16px;
        font-weight: 700;
        color: #38bdf8;
        letter-spacing: 0.4px;
    }

    .brand__version {
        font-size: 11px;
        color: #64748b;
        font-family: monospace;
    }

    .nav-tabs {
        gap: 4px;
        align-items: center;
    }

    .nav-tab {
        padding: 6px 12px;
        border-radius: 7px;
        background-color: transparent;
        color: #94a3b8;
        font-weight: 500;
        gap: 6px;
        align-items: center;
        cursor: pointer;
    }

    .nav-tab:hover {
        background-color: #182030;
        color: #e2e8f0;
    }

    .nav-tab.active {
        background-color: #1d2b42;
        color: #38bdf8;
        font-weight: 600;
    }

    .nav-tab__key {
        font-size: 10px;
        font-family: monospace;
        color: #64748b;
        background-color: #141b29;
        border: 1px solid #243045;
        border-radius: 4px;
        padding: 1px 5px;
    }

    .nav-tab.active .nav-tab__key {
        color: #7dd3fc;
        border-color: #2b4c73;
    }

    .time-controls {
        gap: 6px;
        align-items: center;
    }

    .status-pill {
        padding: 4px 10px;
        border-radius: 999px;
        font-size: 11px;
        font-weight: 600;
        font-family: monospace;
        background-color: #12261e;
        color: #34d399;
        border: 1px solid #1c4534;
        white-space: nowrap;
        flex-shrink: 0;
    }

    .status-pill.paused {
        background-color: #2c1f10;
        color: #fbbf24;
        border-color: #543a18;
    }

    .icon-btn {
        padding: 5px 10px;
        border-radius: 6px;
        background-color: #171e2c;
        border: 1px solid #263247;
        color: #cbd5e1;
        font-size: 12px;
        font-weight: 600;
        cursor: pointer;
    }

    .icon-btn:hover {
        background-color: #222d42;
        color: #f8fafc;
    }

    .icon-btn--primary {
        background-color: #18344c;
        border-color: #285b84;
        color: #7dd3fc;
    }

    .icon-btn--primary:hover {
        background-color: #1f4463;
        color: #e0f2fe;
    }

    .icon-btn--danger {
        background-color: #36171b;
        border-color: #6b242c;
        color: #fca5a5;
    }

    .icon-btn--danger:hover {
        background-color: #4c1d23;
        color: #fee2e2;
    }

    .icon-btn--warn {
        background-color: #342511;
        border-color: #69481b;
        color: #fcd34d;
    }

    .icon-btn--warn:hover {
        background-color: #4a3517;
        color: #fef3c7;
    }

    /* Main scrolling content area */
    .main-scroll {
        flex: 1;
        width: 100%;
        min-height: 0;
    }

    .page {
        padding: 18px 20px 26px 20px;
        gap: 16px;
        width: 100%;
    }

    /* Cards & grids */
    .grid-2 {
        display: grid;
        grid-template-columns: 1fr 1fr;
        gap: 14px;
        width: 100%;
    }

    .grid-3 {
        display: grid;
        grid-template-columns: 1fr 1fr 1fr;
        gap: 14px;
        width: 100%;
    }

    .grid-4 {
        display: grid;
        grid-template-columns: 1fr 1fr 1fr 1fr;
        gap: 12px;
        width: 100%;
    }

    .grid-5 {
        display: grid;
        grid-template-columns: 1fr 1fr 1fr 1fr 1fr;
        gap: 12px;
        width: 100%;
    }

    .panel {
        background-color: #121722;
        border: 1px solid #1f293b;
        border-radius: 10px;
        padding: 14px 16px;
        gap: 10px;
    }

    .panel__header {
        align-items: center;
        justify-content: space-between;
        gap: 10px;
    }

    .panel__title {
        font-size: 13px;
        font-weight: 700;
        color: #cbd5e1;
        letter-spacing: 0.2px;
    }

    .panel__subtitle {
        font-size: 11px;
        color: #7c8da6;
        font-family: monospace;
    }

    .kpi-value {
        font-size: 24px;
        font-weight: 700;
        font-family: monospace;
        color: #f8fafc;
    }

    .kpi-meta {
        font-size: 11px;
        color: #8a99b3;
        font-family: monospace;
    }

    .kv-list {
        gap: 6px;
    }

    .kv-row {
        justify-content: space-between;
        align-items: center;
        gap: 12px;
        padding: 4px 0px;
        border-bottom: 1px solid #192130;
    }

    .kv-key {
        color: #7c8da6;
        font-size: 12px;
    }

    .kv-val {
        color: #e2e8f0;
        font-size: 12px;
        font-family: monospace;
    }

    /* Charts & bars */
    .chart-canvas {
        width: 100%;
        height: 150px;
    }

    .chart-canvas--sm {
        width: 100%;
        height: 76px;
    }

    .chart-canvas--lg {
        width: 100%;
        height: 190px;
    }

    .usage-bar {
        width: 100%;
        height: 8px;
    }

    .usage-bar--sm {
        width: 100%;
        height: 6px;
    }

    .legend-row {
        gap: 14px;
        align-items: center;
    }

    .legend-item {
        gap: 6px;
        align-items: center;
        font-size: 11px;
        font-family: monospace;
        color: #94a3b8;
    }

    .legend-dot {
        width: 8px;
        height: 8px;
        border-radius: 999px;
    }

    .dot-cyan { background-color: #38bdf8; }
    .dot-emerald { background-color: #34d399; }
    .dot-amber { background-color: #fbbf24; }
    .dot-violet { background-color: #a78bfa; }
    .dot-rose { background-color: #fb7185; }

    /* Per-core CPU grid */
    .cores-grid {
        display: grid;
        grid-template-columns: 1fr 1fr 1fr 1fr;
        gap: 8px;
        width: 100%;
    }

    .core-cell {
        background-color: #0e131d;
        border: 1px solid #1c2434;
        border-radius: 7px;
        padding: 7px 9px;
        gap: 5px;
    }

    .core-cell__top {
        justify-content: space-between;
        align-items: center;
    }

    .core-cell__id {
        font-size: 11px;
        font-family: monospace;
        color: #7c8da6;
    }

    .core-cell__pct {
        font-size: 11px;
        font-weight: 700;
        font-family: monospace;
        color: #e2e8f0;
    }

    /* Processes tab */
    .proc-view {
        flex: 1;
        width: 100%;
        min-height: 0;
        padding: 14px 20px 14px 20px;
        gap: 10px;
    }

    .proc-toolbar {
        gap: 10px;
        align-items: center;
        flex-shrink: 0;
    }

    .proc-search {
        min-width: 240px;
        max-width: 440px;
        flex: 1;
    }

    .segmented {
        background-color: #101520;
        border: 1px solid #232d40;
        border-radius: 8px;
        padding: 2px;
        gap: 2px;
        align-items: center;
        flex-shrink: 0;
    }

    .seg-btn {
        padding: 4px 10px;
        border-radius: 6px;
        font-size: 12px;
        font-weight: 500;
        color: #8a99b3;
        cursor: pointer;
        white-space: nowrap;
    }

    .seg-btn:hover {
        color: #e2e8f0;
    }

    .seg-btn.active {
        background-color: #1d2b42;
        color: #38bdf8;
        font-weight: 600;
    }

    .stat-chip {
        padding: 4px 10px;
        border-radius: 7px;
        background-color: #121722;
        border: 1px solid #1f293b;
        font-size: 11px;
        font-family: monospace;
        color: #94a3b8;
        white-space: nowrap;
        flex-shrink: 0;
    }

    .proc-table-card {
        flex: 1;
        min-height: 0;
        width: 100%;
        background-color: #101520;
        border: 1px solid #1f293b;
        border-radius: 10px;
        overflow: hidden;
    }

    .proc-head {
        background-color: #151c2b;
        border-bottom: 1px solid #243045;
        padding: 0px 14px;
        height: 34px;
        min-height: 34px;
        gap: 10px;
        align-items: center;
        flex-shrink: 0;
    }

    .proc-scroll {
        flex: 1;
        min-height: 0;
        width: 100%;
        overflow-y: auto;
        overflow-x: hidden;
    }

    .proc-row {
        height: 32px;
        min-height: 32px;
        max-height: 32px;
        padding: 0px 14px;
        gap: 10px;
        align-items: center;
        border-bottom: 1px solid #161e2e;
        border-left: 2px solid transparent;
        cursor: pointer;
        width: 100%;
    }

    .proc-row.even {
        background-color: #101520;
    }

    .proc-row.odd {
        background-color: #131926;
    }

    .proc-row.group-header {
        background-color: #151e2f;
    }

    .proc-row:hover {
        background-color: #1a2438;
    }

    .proc-row.selected {
        background-color: #192d47;
        border-left-color: #38bdf8;
    }

    .pcol-pid {
        width: 66px;
        flex-shrink: 0;
        font-family: monospace;
        font-size: 12px;
        color: #7c8da6;
        text-align: right;
        white-space: nowrap;
    }

    .pcol-user {
        width: 82px;
        flex-shrink: 0;
        font-family: monospace;
        font-size: 12px;
        color: #8a99b3;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }

    .pcol-name {
        flex: 1;
        min-width: 0;
        gap: 6px;
        align-items: center;
        overflow: hidden;
    }

    .proc-prefix {
        font-family: monospace;
        font-size: 12px;
        color: #4b5c77;
        flex-shrink: 0;
        white-space: nowrap;
    }

    .proc-chevron {
        font-family: monospace;
        font-size: 12px;
        color: #38bdf8;
        flex-shrink: 0;
        width: 14px;
        text-align: center;
    }

    .proc-title {
        font-size: 12.5px;
        font-weight: 600;
        color: #f1f5f9;
        white-space: nowrap;
        flex-shrink: 0;
    }

    .proc-count-badge {
        font-size: 10px;
        font-family: monospace;
        font-weight: 600;
        color: #7dd3fc;
        background-color: #192d47;
        border: 1px solid #284b70;
        border-radius: 999px;
        padding: 1px 7px;
        flex-shrink: 0;
        white-space: nowrap;
    }

    .proc-args {
        font-size: 11.5px;
        font-family: monospace;
        color: #64748b;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
        flex: 1;
        min-width: 0;
    }

    .pcol-state {
        width: 34px;
        flex-shrink: 0;
        font-family: monospace;
        font-size: 11px;
        color: #7c8da6;
        text-align: center;
        white-space: nowrap;
    }

    .pcol-thr {
        width: 44px;
        flex-shrink: 0;
        font-family: monospace;
        font-size: 12px;
        color: #7c8da6;
        text-align: right;
        white-space: nowrap;
    }

    .pcol-cpu {
        width: 66px;
        flex-shrink: 0;
        font-family: monospace;
        font-size: 12px;
        font-weight: 600;
        text-align: right;
        white-space: nowrap;
    }

    .pcol-mem {
        width: 82px;
        flex-shrink: 0;
        font-family: monospace;
        font-size: 12px;
        font-weight: 600;
        text-align: right;
        white-space: nowrap;
    }

    .pcol-gpu {
        width: 62px;
        flex-shrink: 0;
        font-family: monospace;
        font-size: 12px;
        font-weight: 600;
        text-align: right;
        white-space: nowrap;
    }

    .pcol-vram {
        width: 78px;
        flex-shrink: 0;
        font-family: monospace;
        font-size: 12px;
        font-weight: 600;
        text-align: right;
        white-space: nowrap;
    }

    .pcol-io {
        width: 116px;
        flex-shrink: 0;
        font-family: monospace;
        font-size: 11.5px;
        text-align: right;
        white-space: nowrap;
    }

    .pcol-net {
        width: 116px;
        flex-shrink: 0;
        font-family: monospace;
        font-size: 11.5px;
        text-align: right;
        white-space: nowrap;
    }

    .proc-footer {
        min-height: 44px;
        flex-shrink: 0;
        background-color: #121824;
        border: 1px solid #1f293b;
        border-radius: 10px;
        padding: 8px 14px;
        gap: 12px;
        align-items: center;
    }

    .proc-footer__summary {
        flex: 1;
        min-width: 0;
        gap: 8px;
        align-items: center;
        overflow: hidden;
    }

    .proc-footer__hint {
        color: #64748b;
        font-size: 12px;
    }

    .table-wrap {
        background-color: #121722;
        border: 1px solid #1f293b;
        border-radius: 10px;
        overflow: hidden;
        width: 100%;
    }

    .table-head {
        background-color: #161e2e;
        border-bottom: 1px solid #243045;
        padding: 8px 12px;
        gap: 8px;
        align-items: center;
    }

    .th-btn {
        font-size: 11px;
        font-weight: 700;
        color: #8a99b3;
        cursor: pointer;
        padding: 3px 4px;
        border-radius: 4px;
        white-space: nowrap;
    }

    .th-btn:hover {
        color: #f8fafc;
        background-color: #202b40;
    }

    .th-btn.sorted {
        color: #38bdf8;
    }

    .table-body {
        width: 100%;
    }

    .table-row {
        padding: 7px 12px;
        gap: 8px;
        align-items: center;
        border-bottom: 1px solid #182030;
        cursor: pointer;
    }

    .table-row:hover {
        background-color: #172030;
    }

    .col-user { width: 88px; font-family: monospace; color: #94a3b8; font-size: 12px; }
    .col-name { flex: 1; min-width: 180px; font-size: 12px; color: #e6edf7; }
    .col-state { width: 52px; font-family: monospace; color: #8a99b3; font-size: 11px; }
    .col-io { width: 92px; font-family: monospace; font-size: 12px; color: #94a3b8; }

    .detail-panel {
        background-color: #101624;
        border: 1px solid #29456b;
        border-radius: 10px;
        padding: 12px 16px;
        gap: 10px;
        flex-shrink: 0;
        max-height: 260px;
        overflow-y: auto;
    }

    .mono-box {
        background-color: #0a0e17;
        border: 1px solid #1e283b;
        border-radius: 6px;
        padding: 8px 10px;
        font-family: monospace;
        font-size: 11px;
        color: #cbd5e1;
        word-break: break-all;
    }

    /* Network & Disks tables */
    .badge-up {
        padding: 2px 8px;
        border-radius: 999px;
        font-size: 10px;
        font-weight: 700;
        font-family: monospace;
        background-color: #112920;
        color: #34d399;
        border: 1px solid #1d4b39;
    }

    .badge-down {
        padding: 2px 8px;
        border-radius: 999px;
        font-size: 10px;
        font-weight: 700;
        font-family: monospace;
        background-color: #281b1e;
        color: #f87171;
        border: 1px solid #4c262b;
    }

    .subtabs {
        gap: 6px;
        flex-wrap: wrap;
        align-items: center;
    }

    .subtab {
        padding: 5px 11px;
        border-radius: 6px;
        background-color: #161d2b;
        border: 1px solid #243045;
        color: #94a3b8;
        font-size: 12px;
        font-weight: 500;
        cursor: pointer;
    }

    .subtab:hover {
        background-color: #1e293d;
        color: #e2e8f0;
    }

    .subtab.active {
        background-color: #1b314d;
        border-color: #38bdf8;
        color: #7dd3fc;
        font-weight: 600;
    }

    .tree-row {
        padding: 6px 12px;
        gap: 10px;
        align-items: center;
        border-bottom: 1px solid #182030;
        cursor: pointer;
    }

    .tree-row:hover {
        background-color: #172030;
    }

    .tree-size {
        width: 90px;
        font-family: monospace;
        font-weight: 700;
        color: #38bdf8;
        font-size: 12px;
    }

    .tree-name {
        flex: 1;
        font-family: monospace;
        font-size: 12px;
        color: #e2e8f0;
    }

    .tree-detail {
        font-size: 11px;
        color: #7c8da6;
        font-family: monospace;
    }

    /* Modal overlay */
    .modal-backdrop {
        position: absolute;
        inset: 0;
        background-color: rgba(5, 8, 14, 0.72);
        align-items: center;
        justify-content: center;
        z-index: 100;
    }

    .modal-card {
        width: 460px;
        background-color: #131926;
        border: 1px solid #2b3952;
        border-radius: 12px;
        padding: 18px 20px;
        gap: 12px;
    }

    .modal-title {
        font-size: 15px;
        font-weight: 700;
        color: #f8fafc;
    }

    .modal-body {
        font-size: 13px;
        color: #cbd5e1;
        gap: 6px;
    }

    .modal-footer {
        justify-content: flex-end;
        gap: 8px;
        padding-top: 6px;
    }

    .hidden {
        display: none;
    }

    [data-heat="na"] { color: #334155; }
    [data-heat="idle"] { color: #475569; }
    [data-heat="low"] { color: #4ade80; }
    [data-heat="med"] { color: #a3e635; }
    [data-heat="warm"] { color: #facc15; }
    [data-heat="high"] { color: #fb923c; }
    [data-heat="crit"] { color: #f87171; }
    [data-heat="violet"] { color: #c084fc; }

    .empty-state {
        padding: 24px 16px;
        color: #7c8da6;
        font-size: 12px;
        align-items: center;
    }"
);
