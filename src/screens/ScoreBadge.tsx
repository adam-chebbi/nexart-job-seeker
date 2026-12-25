import { t } from "../i18n";

/** Match score 0–100: a number with a short bar, never colour alone. */
export function ScoreBadge({ score }: { score: number }) {
  const tier = score >= 70 ? "high" : score >= 40 ? "mid" : "low";
  return (
    <span className={`score score-${tier}`} title={t("Match with your profile: {n}/100", { n: score })}>
      <span className="score-n">{score}</span>
      <span className="score-bar" style={{ ["--w" as string]: `${score}%` }} aria-hidden />
    </span>
  );
}
