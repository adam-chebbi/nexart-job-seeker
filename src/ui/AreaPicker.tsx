import { useEffect, useState } from "react";
import { api, type Country, type GeoAreas } from "../backend";
import { Skeleton } from "../design/kit";
import { t } from "../i18n";

/**
 * Governorates (Tunisia) or départements grouped by région (France), then
 * optionally delegations / communes of one of them, loaded once and kept.
 */
export function AreaPicker({ country, regions, delegations, onChange }: { country: Country; regions: string[]; delegations: string[]; onChange(regions: string[], delegations: string[]): void }) {
  const [geo, setGeo] = useState<GeoAreas | null>(null);
  const [places, setPlaces] = useState<string[] | null>(null);
  const [placesError, setPlacesError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  useEffect(() => {
    void api.geoAreas(country).then(setGeo);
  }, [country]);
  useEffect(() => {
    setPlaces(null);
    setPlacesError(null);
    if (regions.length === 1)
      api
        .geoPlaces(country, regions[0])
        .then(setPlaces)
        .catch((e: Error) => setPlacesError(e.message));
  }, [country, regions]);
  if (!geo) return <Skeleton rows={3} />;
  const toggle = (code: string) => onChange(regions.includes(code) ? regions.filter((x) => x !== code) : [...regions, code], []);
  const f = filter.trim().toLowerCase();
  const areas = geo.areas.filter((a) => !f || a.name.toLowerCase().includes(f) || a.code.toLowerCase().includes(f));
  const groups = country === "FR" ? geo.regions.map((r) => ({ name: r.name, areas: areas.filter((a) => a.parent === r.code) })).filter((g) => g.areas.length) : [{ name: "", areas }];
  return (
    <div className="area-picker">
      {country === "FR" && <input type="search" placeholder={t("Find a département (name or number)")} value={filter} onChange={(e) => setFilter(e.target.value)} aria-label={t("Find a département")} />}
      {groups.map((g) => (
        <fieldset key={g.name || "all"} className="chip-group">
          {g.name && <legend className="field-label">{g.name}</legend>}
          <div className="chips">
            {g.areas.map((a) => (
              <button key={a.code} type="button" className="chip" aria-pressed={regions.includes(a.code)} onClick={() => toggle(a.code)}>
                {country === "FR" ? `${a.code} · ${a.name}` : a.name}
              </button>
            ))}
          </div>
        </fieldset>
      ))}
      {regions.length === 1 && (
        <fieldset className="chip-group">
          <legend className="field-label">{country === "TN" ? t("Delegations (optional)") : t("Communes (optional)")}</legend>
          {placesError ? (
            <p className="muted small">{t("Could not load the list ({error}). You can continue; the whole area is used.", { error: placesError })}</p>
          ) : !places ? (
            <p className="muted small">{t("Loading the list from open data…")}</p>
          ) : (
            <div className="chips chips-scroll">
              {places.map((p) => (
                <button key={p} type="button" className="chip" aria-pressed={delegations.includes(p)} onClick={() => onChange(regions, delegations.includes(p) ? delegations.filter((x) => x !== p) : [...delegations, p])}>
                  {p}
                </button>
              ))}
            </div>
          )}
        </fieldset>
      )}
      {regions.length > 1 && <p className="caption">{t("Choose a single area to narrow down to delegations or communes.")}</p>}
    </div>
  );
}
