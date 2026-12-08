// Mode travail automatique des agents (#1064) : état partagé entre le pilote (Forge.tsx), son bouton (« Ma map »,
// Agents) et la carte de fin de tâche de la page Agents (#591), qui ne s'affiche plus quand le mode auto enchaîne.
// L'état vit tant que Forge est ouvert (pas de stockage) ; la limite d'agents est gardée sur ce PC.
import { useEffect, useState } from 'react'

export type StatutAuto = { code: 'arret' | 'travail' | 'uefn' | 'aucune_ia' | 'fini' | 'erreur'; texte?: string }

const actifs = new Set<number>()
const statuts = new Map<number, StatutAuto>()
const abonnes = new Set<() => void>()
const prevenir = () => abonnes.forEach(f => f())

const CLE_LIMITE = 'pop.forge.auto.limite'
export const LIMITE_MIN = 1, LIMITE_MAX = 5
export function lireLimite(): number {
  try { const n = Number(localStorage.getItem(CLE_LIMITE)); return n >= LIMITE_MIN && n <= LIMITE_MAX ? n : 2 } catch { return 2 }
}
function garderLimite(n: number) { try { localStorage.setItem(CLE_LIMITE, String(n)) } catch { /* stockage indisponible */ } }

export const modeAutoActif = (mapId: number | null | undefined) => !!mapId && actifs.has(mapId)
export const statutAuto = (mapId: number): StatutAuto => statuts.get(mapId) ?? { code: 'arret' }
export function activerModeAuto(mapId: number, v: boolean) {
  if (v) actifs.add(mapId); else actifs.delete(mapId)
  statuts.set(mapId, v ? { code: 'travail' } : { code: 'arret' })
  prevenir()
}
export function changerStatutAuto(mapId: number, s: StatutAuto) {
  const a = statuts.get(mapId)
  if (a?.code === s.code && a?.texte === s.texte) return
  statuts.set(mapId, s); prevenir()
}
export function changerLimite(n: number) { garderLimite(Math.max(LIMITE_MIN, Math.min(LIMITE_MAX, n))); prevenir() }

/** Relit l'état du mode auto à chaque changement. */
export function useModeAuto(mapId: number) {
  const [, maj] = useState(0)
  useEffect(() => { const f = () => maj(n => n + 1); abonnes.add(f); return () => { abonnes.delete(f) } }, [])
  return { actif: modeAutoActif(mapId), statut: statutAuto(mapId), limite: lireLimite() }
}
