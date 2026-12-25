// One chart form for now: bars over time, one series. design-system/components/data-visualization.md
// explains the rules (one axis, thin marks, hover on every bar, a table view, color from --chart-*).

import { useEffect, useRef, useState } from "react";
import { t } from "../i18n";

export interface BarDatum {
  /** Short label under the bar ("Mar"). */
  label: string;
  /** Long label for the tooltip and the table ("March 2026"). */
  full: string;
  value: number;
}

const H = 168;
const PAD = { top: 20, right: 8, bottom: 24, left: 48 };
const R = 4;

/** A round number above the max, so the top gridline has a readable value. */
function niceMax(v: number): number {
  if (v <= 0) return 1;
  const p = 10 ** Math.floor(Math.log10(v));
  const n = v / p;
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 2.5 ? 2.5 : n <= 5 ? 5 : 10) * p;
}

/** Bar with 4px rounded top, square on the baseline. */
function barPath(x: number, y: number, w: number, h: number): string {
  if (h <= 0) return "";
  const r = Math.min(R, w / 2, h);
  return `M${x},${y + h}V${y + r}Q${x},${y} ${x + r},${y}H${x + w - r}Q${x + w},${y} ${x + w},${y + r}V${y + h}Z`;
}

export function BarChart({ data, format, title, series = 1 }: { data: BarDatum[]; format(v: number): string; title: string; series?: 1 | 2 | 3 | 4 }) {
  const wrap = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(560);
  const [hover, setHover] = useState<number | null>(null);
  const [table, setTable] = useState(false);

  useEffect(() => {
    const el = wrap.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => setWidth(Math.max(240, Math.round(e.contentRect.width))));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const max = niceMax(Math.max(0, ...data.map((d) => d.value)));
  const plotW = width - PAD.left - PAD.right;
  const plotH = H - PAD.top - PAD.bottom;
  const step = plotW / Math.max(1, data.length);
  const barW = Math.min(40, Math.max(8, step * 0.56));
  const y = (v: number) => PAD.top + plotH - (v / max) * plotH;
  const ticks = [0, max / 2, max];
  const last = data.length - 1;
  const peak = data.reduce((best, d, i) => (d.value > data[best].value ? i : best), 0);
  // Direct labels only where they help: this month, and the best month.
  const labelled = new Set([last, peak].filter((i) => data[i]?.value > 0));

  return (
    <figure className="chart-figure">
      <figcaption className="chart-head">
        <span className="section-h">{title}</span>
        <button className="btn btn-ghost btn-small" aria-pressed={table} onClick={() => setTable(!table)}>
          {table ? t("Show chart") : t("Show table")}
        </button>
      </figcaption>
      {table ? (
        <table className="table table-compact">
          <thead>
            <tr>
              <th scope="col">{t("Month")}</th>
              <th scope="col" className="n">
                {title}
              </th>
            </tr>
          </thead>
          <tbody>
            {data.map((d) => (
              <tr key={d.full}>
                <td>{d.full}</td>
                <td className="n">{format(d.value)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <div ref={wrap} className="chart-wrap" onMouseLeave={() => setHover(null)}>
          <svg className="chart" width={width} height={H} role="img" aria-label={`${title}: ${data.map((d) => `${d.full} ${format(d.value)}`).join(", ")}`}>
            <g className="grid">
              {ticks.map((v) => (
                <g key={v}>
                  <line x1={PAD.left} x2={width - PAD.right} y1={y(v)} y2={y(v)} />
                  <text x={PAD.left - 8} y={y(v)} dy="0.32em" textAnchor="end">
                    {format(v)}
                  </text>
                </g>
              ))}
            </g>
            {data.map((d, i) => {
              const cx = PAD.left + step * i + step / 2;
              const top = y(d.value);
              return (
                <g key={d.full}>
                  <path className={`bar bar-${series} ${hover !== null && hover !== i ? "dim" : ""}`} d={barPath(cx - barW / 2, top, barW, PAD.top + plotH - top)} />
                  {labelled.has(i) && (
                    <text className="chart-value" x={cx} y={top - 6} textAnchor="middle">
                      {format(d.value)}
                    </text>
                  )}
                  <text x={cx} y={H - 6} textAnchor="middle">
                    {d.label}
                  </text>
                  {/* Hit target: the whole column, bigger than the bar. */}
                  <rect className="hit" x={cx - step / 2} y={PAD.top} width={step} height={plotH} onMouseEnter={() => setHover(i)} />
                </g>
              );
            })}
          </svg>
          {hover !== null && data[hover] && (
            <div
              className="chart-tip"
              role="status"
              style={{
                left: Math.min(width - 150, Math.max(0, PAD.left + step * hover + step / 2 - 70)),
                top: Math.max(0, y(data[hover].value) - 52),
              }}
            >
              <span className="caption">{data[hover].full}</span>
              <strong className="num">{format(data[hover].value)}</strong>
            </div>
          )}
        </div>
      )}
    </figure>
  );
}
