// OpenStreetMap tiles (allowed in the CSP) with clustered pins. Pins are
// plain HTML markers styled by tokens: score sets the fill, HR contact the ring.
import { useEffect, useRef } from "react";
import type { Map as LMap, LayerGroup } from "leaflet";
import "leaflet/dist/leaflet.css";
import "leaflet.markercluster/dist/MarkerCluster.css";
import type { Pin } from "../backend";
import { t } from "../i18n";

export interface MapArea {
  lat: number;
  lon: number;
  zoom: number;
}

export function MapView({ pins, center, onOpen, onBounds }: { pins: Pin[]; center: MapArea; onOpen(id: number): void; onBounds?(b: [number, number, number, number]): void }) {
  const box = useRef<HTMLDivElement>(null);
  const map = useRef<LMap | null>(null);
  const layer = useRef<LayerGroup | null>(null);
  const handlers = useRef({ onOpen, onBounds });
  handlers.current = { onOpen, onBounds };

  useEffect(() => {
    let disposed = false;
    void (async () => {
      const L = (await import("leaflet")).default;
      (window as unknown as { L: typeof L }).L = L;
      await import("leaflet.markercluster");
      if (disposed || !box.current) return;
      const m = L.map(box.current, { zoomControl: true, attributionControl: true, preferCanvas: true }).setView([center.lat, center.lon], center.zoom);
      L.tileLayer("https://tile.openstreetmap.org/{z}/{x}/{y}.png", { maxZoom: 19, attribution: "© OpenStreetMap" }).addTo(m);
      const cluster = (L as unknown as { markerClusterGroup(o: object): LayerGroup }).markerClusterGroup({
        showCoverageOnHover: false,
        maxClusterRadius: 48,
        iconCreateFunction: (c: { getChildCount(): number }) => L.divIcon({ html: `<span>${c.getChildCount()}</span>`, className: "map-cluster", iconSize: [34, 34] }),
      });
      m.addLayer(cluster);
      m.on("moveend", () => {
        const b = m.getBounds();
        handlers.current.onBounds?.([b.getSouth(), b.getWest(), b.getNorth(), b.getEast()]);
      });
      map.current = m;
      layer.current = cluster;
      draw(L);
    })();
    return () => {
      disposed = true;
      map.current?.remove();
      map.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const draw = (L: typeof import("leaflet")) => {
    const cluster = layer.current;
    if (!cluster) return;
    cluster.clearLayers();
    for (const p of pins) {
      const tier = p.score >= 70 ? "high" : p.score >= 40 ? "mid" : "low";
      const icon = L.divIcon({ className: `map-pin pin-${tier} ${p.hr ? "pin-hr" : ""} pin-${p.status}`, iconSize: [16, 16] });
      const mk = L.marker([p.lat, p.lon], { icon, title: p.name, keyboard: true, alt: p.name });
      mk.bindTooltip(`${escapeHtml(p.name)} · ${p.score}`, { direction: "top", offset: [0, -8] });
      mk.on("click", () => handlers.current.onOpen(p.id));
      cluster.addLayer(mk);
    }
  };

  useEffect(() => {
    if (!layer.current) return;
    void import("leaflet").then((m) => draw(m.default));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pins]);

  useEffect(() => {
    map.current?.setView([center.lat, center.lon], center.zoom);
  }, [center.lat, center.lon, center.zoom]);

  return (
    <div className="map-wrap">
      <div ref={box} className="map" role="application" aria-label={t("Map of companies. Click a pin to open the company.")} />
      <ul className="map-legend small" aria-label={t("Map legend")}>
        <li><i className="map-pin pin-high" /> {t("Strong match")}</li>
        <li><i className="map-pin pin-mid" /> {t("Possible")}</li>
        <li><i className="map-pin pin-low" /> {t("Weak")}</li>
        <li><i className="map-pin pin-low pin-hr" /> {t("HR contact known")}</li>
      </ul>
    </div>
  );
}

function escapeHtml(s: string) {
  return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}
