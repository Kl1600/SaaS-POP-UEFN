// Game Jam (#1007) : état public et compte à rebours, partagés par la vitrine (lien du menu) et la page /jam.
import { tr } from './i18n/t'

export type EtatJam = { active: boolean; code?: string; jam_start?: string; code_until?: string; pro_until?: string }

/** Date du serveur (UTC, « AAAA-MM-JJ HH:MM:SS »). */
export const dateJam = (s: string) => new Date(s.replace(' ', 'T') + 'Z')

/** « dans 50 j 14 h » jusqu'au début de la jam ; null une fois commencée. */
export function compteARebours(debut: string, maintenant = new Date()): string | null {
  const ms = dateJam(debut).getTime() - maintenant.getTime()
  if (ms <= 0) return null
  const j = Math.floor(ms / 86_400_000), h = Math.floor(ms / 3_600_000) % 24, m = Math.floor(ms / 60_000) % 60
  return j > 0 ? tr("dans {0} j {1} h", [j, h]) : tr("dans {0} h {1} min", [h, m])
}
